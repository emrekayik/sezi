//! Local preferences, routines and notes are saved only on explicit user edits.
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
            CREATE TABLE IF NOT EXISTS library (category TEXT NOT NULL, name TEXT NOT NULL, value TEXT NOT NULL, PRIMARY KEY(category,name));
            CREATE TABLE IF NOT EXISTS preferences (name TEXT PRIMARY KEY, value TEXT NOT NULL);",
        )
        .map_err(failure)?;
        Ok(db)
    }

    pub fn records(&self, category: &str) -> Result<Entries, String> {
        if !self.0.try_exists().map_err(failure)? {
            return Ok(Entries::new());
        }
        let db = self.connect()?;
        let mut q = db
            .prepare("SELECT name,value FROM library WHERE category=?1")
            .map_err(failure)?;
        q.query_map([category], |r| Ok((r.get(0)?, r.get(1)?)))
            .map_err(failure)?
            .collect::<rusqlite::Result<Entries>>()
            .map_err(failure)
    }

    pub fn edit_record(
        &self,
        category: &str,
        name: &str,
        value: Option<&str>,
    ) -> Result<(), String> {
        let name = name.trim().to_lowercase();
        if name.is_empty()
            || name.len() > 80
            || name.chars().any(char::is_control)
            || name.ends_with(['.', '!', '?'])
        {
            return Err("Use a name of 1–80 bytes without final punctuation.".into());
        }
        match value {
            Some(text) => {
                let text = text.trim();
                if text.is_empty() || text.len() > 2048 || text.chars().any(char::is_control) {
                    return Err("Use a single line of 1–2048 bytes.".into());
                }
                self.connect()?.execute("INSERT INTO library VALUES (?1,?2,?3) ON CONFLICT(category,name) DO UPDATE SET value=excluded.value",[category,&name,text]).map_err(failure)?;
            }
            None => {
                self.connect()?
                    .execute(
                        "DELETE FROM library WHERE category=?1 AND name=?2",
                        [category, &name],
                    )
                    .map_err(failure)?;
            }
        }
        Ok(())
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

use std::time::{Duration, Instant};

#[derive(Default, serde::Serialize)]
pub struct Context {
    app: Option<String>,
    volume: Option<u8>,
    #[serde(skip)]
    app_updated: Option<Instant>,
    #[serde(skip)]
    volume_updated: Option<Instant>,
}

impl Context {
    pub fn completed(&mut self, actions: &[Action]) {
        self.current();
        let now = Instant::now();
        for action in actions {
            match action {
                Action::OpenApplication { name } | Action::QuitApplication { name } => {
                    self.app = Some(name.clone());
                    self.app_updated = Some(now);
                }
                Action::SetVolume { percent } => {
                    self.volume = Some(*percent);
                    self.volume_updated = Some(now);
                }
                _ => {}
            }
        }
    }

    pub fn current(&mut self) -> &Self {
        let expired =
            |last: Option<Instant>| last.is_some_and(|at| at.elapsed() >= Duration::from_secs(600));
        if expired(self.app_updated) {
            self.app = None;
            self.app_updated = None;
        }
        if expired(self.volume_updated) {
            self.volume = None;
            self.volume_updated = None;
        }
        self
    }

    pub fn resolve(&mut self, prompt: &str) -> Result<Option<Reference>, String> {
        let text = prompt
            .trim()
            .trim_end_matches(['.', '!', '?'])
            .to_ascii_lowercase();
        let text = text.strip_prefix("please ").unwrap_or(&text);
        let context = self.current();
        match text {
            "close it" | "quit it" | "open it" | "reopen it" | "open it again" => {
                let app = context
                    .app
                    .clone()
                    .ok_or("No recent app. Name the application first.")?;
                return Ok(Some(if matches!(text, "close it" | "quit it") {
                    Reference::Close(app)
                } else {
                    Reference::Open(app)
                }));
            }
            "repeat that" | "do it again" => {
                return Err(
                    "Specify an app or volume change. Other actions cannot be repeated implicitly."
                        .into(),
                );
            }
            _ => {}
        }
        for (prefix, direction) in [
            ("set it to ", 0),
            ("turn it up by ", 1),
            ("turn it down by ", -1),
        ] {
            if let Some(value) = text.strip_prefix(prefix) {
                let base = context
                    .volume
                    .ok_or("No recent volume. Set an explicit volume first.")?;
                let amount = value
                    .strip_suffix(" percent")
                    .or_else(|| value.strip_suffix('%'))
                    .unwrap_or(value)
                    .trim()
                    .parse::<u8>()
                    .ok()
                    .filter(|v| *v <= 100)
                    .ok_or("Expected a percentage from 0 to 100.")?;
                let volume = if direction == 0 {
                    amount as i16
                } else {
                    base as i16 + direction * amount as i16
                };
                if !(0..=100).contains(&volume) {
                    return Err("The requested volume would be outside 0 to 100.".into());
                }
                return Ok(Some(Reference::Volume(volume as u8)));
            }
        }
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

    #[test]
    fn independent_context_expiry_across_separate_commands() {
        let mut context = Context::default();
        context.completed(&[Action::OpenApplication {
            name: "Safari".into(),
        }]);
        context.completed(&[Action::SetVolume { percent: 40 }]);
        assert_eq!(
            context.resolve("Close it").unwrap().unwrap().prompt(),
            "Close Safari"
        );
        context.app_updated = Some(Instant::now() - Duration::from_secs(601));
        context.completed(&[Action::ListApplications {}]);
        assert!(context.resolve("Close it").is_err());
        assert_eq!(
            context
                .resolve("Turn it down by 10%")
                .unwrap()
                .unwrap()
                .prompt(),
            "Set the volume to 30 percent"
        );
        context.volume_updated = Some(Instant::now() - Duration::from_secs(601));
        context.completed(&[Action::OpenApplication {
            name: "Finder".into(),
        }]);
        assert!(context.resolve("Turn it down by 10%").is_err());
    }

    #[test]
    fn context_tracks_only_successful_app_and_volume_targets() {
        let mut context = Context::default();
        assert!(context.resolve("Close it").is_err());
        context.completed(&[
            Action::OpenApplication {
                name: "Safari".into(),
            },
            Action::SetVolume { percent: 35 },
        ]);
        assert_eq!(
            context.resolve("Close it.").unwrap().unwrap().prompt(),
            "Close Safari"
        );
        assert_eq!(
            context
                .resolve("Turn it up by 10%")
                .unwrap()
                .unwrap()
                .prompt(),
            "Set the volume to 45 percent"
        );
        assert!(context.resolve("Turn it down by 80%").is_err());
        assert!(context.resolve("Type close it").unwrap().is_none());
        context.app_updated = Some(Instant::now() - Duration::from_secs(601));
        context.volume_updated = context.app_updated;
        assert!(context.resolve("Open it again").is_err());
        context.completed(&[Action::TypeText {
            text: "private".into(),
        }]);
        assert!(!serde_json::to_string(&context).unwrap().contains("private"));
        assert!(context.resolve("Set it to 40").is_err());
    }
}

#[cfg(test)]
mod library_tests {
    use super::*;
    #[test]
    fn routine_survives_reopening_and_can_be_removed() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("memory.db");
        Store(path.clone())
            .edit_record(
                "routines",
                "Start work",
                Some("Open Safari then scroll down"),
            )
            .unwrap();
        let store = Store(path);
        assert_eq!(
            store.records("routines").unwrap()["start work"],
            "Open Safari then scroll down"
        );
        assert!(store.list().unwrap().is_empty());
        store.edit_record("routines", "Start work", None).unwrap();
        store
            .edit_record("notes", "Start work", Some("Click the Save button"))
            .unwrap();
        assert!(store.records("routines").unwrap().is_empty());
        assert_eq!(
            store.records("notes").unwrap()["start work"],
            "Click the Save button"
        );
    }
}
