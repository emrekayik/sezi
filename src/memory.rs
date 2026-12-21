//! Only explicit preferences go to disk. Model input and output are never logged here.
use rusqlite::Connection;
use sezi::Action;
use std::{collections::BTreeMap, fs, path::PathBuf};

pub type Entries = BTreeMap<String, String>;

pub struct Store(PathBuf);

fn key(name: &str) -> Result<String, String> {
    let name = name.trim().to_ascii_lowercase();
    if name.is_empty()
        || name.len() > 32
        || !name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')
    {
        return Err("Use a single name of 1–32 letters, digits or hyphens.".into());
    }
    Ok(name)
}

fn preference(name: &str, value: &str) -> Result<String, String> {
    let text = value.trim();
    if name == "volume" {
        return text
            .trim_end_matches('%')
            .parse::<u8>()
            .ok()
            .filter(|v| *v <= 100)
            .map(|v| v.to_string())
            .ok_or_else(|| "Volume must be a whole number from 0 to 100.".into());
    }
    if text.is_empty()
        || text.len() > 120
        || text
            .chars()
            .any(|c| c.is_control() || matches!(c, '/' | '\\'))
    {
        return Err("Expected an app name of at most 120 bytes, without a path.".into());
    }
    Ok(text.to_owned())
}

fn failure(e: impl std::fmt::Display) -> String {
    format!("Cannot access local memory: {e}")
}

impl Store {
    pub fn local() -> Result<Self, String> {
        let home = std::env::home_dir().ok_or("No home directory.")?;
        Ok(Self(
            home.join("Library/Application Support/Sezi/memory.sqlite3"),
        ))
    }

    fn connect(&self) -> Result<Connection, String> {
        let dir = self.0.parent().ok_or("Missing memory directory.")?;
        let mut builder = fs::DirBuilder::new();
        let mut file = fs::OpenOptions::new();
        #[cfg(unix)]
        {
            use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt};
            builder.mode(0o700);
            file.mode(0o600);
        }
        builder.recursive(true).create(dir).map_err(failure)?;
        match file.write(true).create_new(true).open(&self.0) {
            Ok(_) => (),
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => (),
            Err(e) => return Err(failure(e)),
        }
        let db = Connection::open(&self.0).map_err(failure)?;
        db.execute_batch(
            "PRAGMA secure_delete=ON;
            CREATE TABLE IF NOT EXISTS preferences (name TEXT PRIMARY KEY, value TEXT NOT NULL);",
        )
        .map_err(failure)?;
        Ok(db)
    }

    pub fn list(&self) -> Result<Entries, String> {
        if !self.0.try_exists().map_err(failure)? {
            return Ok(Entries::new());
        }
        let db = self.connect()?;
        let mut query = db
            .prepare("SELECT name,value FROM preferences")
            .map_err(failure)?;
        let rows = query
            .query_map([], |row| {
                Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
            })
            .map_err(failure)?;
        let mut entries = Entries::new();
        for row in rows {
            let (name, value) = row.map_err(failure)?;
            entries.insert(key(&name)?, preference(&name, &value)?);
        }
        Ok(entries)
    }

    pub fn save(&self, name: &str, value: &str) -> Result<(), String> {
        let name = key(name)?;
        let value = preference(&name, value)?;
        self.connect()?
            .execute(
                "INSERT INTO preferences VALUES (?1,?2)
            ON CONFLICT(name) DO UPDATE SET value=excluded.value",
                [name, value],
            )
            .map_err(failure)?;
        Ok(())
    }

    pub fn forget(&self, name: &str) -> Result<(), String> {
        let name = key(name)?;
        let n = self
            .connect()?
            .execute("DELETE FROM preferences WHERE name=?1", [name])
            .map_err(failure)?;
        if n == 0 {
            return Err("No preference with that name.".into());
        }
        Ok(())
    }

    pub fn command(&self, verb: &str, args: &[&str]) -> Result<Entries, String> {
        match (verb, args) {
            ("memory", []) => {}
            ("remember", [name, value @ ..]) if !value.is_empty() => {
                self.save(name, &value.join(" "))?
            }
            ("forget", [name]) => self.forget(name)?,
            ("forget-all", []) => {
                self.connect()?
                    .execute("DELETE FROM preferences", [])
                    .map_err(failure)?;
            }
            _ => return Err("Use memory, remember NAME VALUE, forget NAME or forget-all.".into()),
        }
        self.list()
    }
}

// A resolved reference constrains the model response to the intended single action.
pub enum Reference {
    Open(String),
    Close(String),
    Volume(u8),
}
impl Reference {
    pub fn prompt(&self) -> String {
        match self {
            Self::Open(app) => format!("Open {app}"),
            Self::Close(app) => format!("Close {app}"),
            Self::Volume(n) => format!("Set the volume to {n} percent"),
        }
    }
    pub fn matches(&self, actions: &[Action]) -> bool {
        match (self, actions) {
            (Self::Open(expected), [Action::OpenApplication { name }])
            | (Self::Close(expected), [Action::QuitApplication { name }]) => {
                expected.eq_ignore_ascii_case(name)
            }
            (Self::Volume(expected), [Action::SetVolume { percent }]) => expected == percent,
            _ => false,
        }
    }
}

pub fn resolve(prompt: &str) -> Result<Option<Reference>, String> {
    let text = prompt
        .trim()
        .trim_end_matches(['.', '!', '?'])
        .to_ascii_lowercase();
    let text = text.strip_prefix("please ").unwrap_or(&text);
    let (alias, op): (&str, fn(String) -> Reference) = if let Some(alias) = text
        .strip_prefix("open my ")
        .or_else(|| text.strip_prefix("launch my "))
    {
        (alias, Reference::Open)
    } else if let Some(alias) = text
        .strip_prefix("close my ")
        .or_else(|| text.strip_prefix("quit my "))
    {
        (alias, Reference::Close)
    } else if matches!(
        text,
        "restore my volume" | "set my usual volume" | "use my usual volume"
    ) {
        let entries = Store::local()?.list()?;
        let volume = entries
            .get("volume")
            .ok_or("Save your volume first with /remember volume 40.")?;
        return Ok(Some(Reference::Volume(volume.parse().map_err(failure)?)));
    } else {
        return Ok(None);
    };
    let name = key(alias)?;
    if name == "volume" {
        return Err("Use Restore my volume.".into());
    }
    let app = Store::local()?
        .list()?
        .remove(&name)
        .ok_or_else(|| format!("No saved app named {name}. Use /remember {name} APP."))?;
    Ok(Some(op(app)))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn preferences_survive_restart_and_can_be_removed() {
        let tmp = tempfile::tempdir().unwrap();
        let store = Store(tmp.path().join("Sezi/memory.sqlite3"));
        assert!(store.list().unwrap().is_empty());
        assert!(!store.0.exists());
        store.save("Browser", "Safari").unwrap();
        store.save("volume", "40%").unwrap();
        let reopened = Store(store.0.clone());
        assert_eq!(reopened.list().unwrap()["browser"], "Safari");
        reopened.save("browser", "Google Chrome").unwrap();
        assert_eq!(store.list().unwrap()["browser"], "Google Chrome");
        store.forget("browser").unwrap();
        assert_eq!(reopened.list().unwrap().len(), 1);
        assert!(store.command("forget-all", &[]).unwrap().is_empty());
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            assert_eq!(
                fs::metadata(&store.0).unwrap().permissions().mode() & 0o777,
                0o600
            );
        }
    }
    #[test]
    fn invalid_preferences_and_extra_actions_fail() {
        assert!(key("a b").is_err());
        assert!(preference("volume", "101").is_err());
        assert!(preference("editor", "/bin/sh").is_err());
        let open = Reference::Open("Safari".into());
        assert!(!open.matches(&[
            Action::OpenApplication {
                name: "Safari".into()
            },
            Action::MuteVolume {}
        ]));
        assert!(!open.matches(&[Action::QuitApplication {
            name: "Safari".into()
        }]));
    }
}
