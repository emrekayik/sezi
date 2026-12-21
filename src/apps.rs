//! Resolve names only against application bundles in standard install locations.
use std::{
    collections::BTreeMap,
    fs,
    path::{Path, PathBuf},
};

#[derive(Default)]
pub struct Apps(BTreeMap<String, Vec<PathBuf>>);

impl Apps {
    pub fn discover() -> Self {
        let mut apps = Self::default();
        for root in ["/Applications", "/System/Applications"] {
            apps.scan(Path::new(root), 2);
        }
        if let Some(home) = std::env::home_dir() {
            apps.scan(&home.join("Applications"), 2);
        }
        apps.add(PathBuf::from("/System/Library/CoreServices/Finder.app"));
        apps
    }

    fn scan(&mut self, root: &Path, depth: u8) {
        let Ok(entries) = fs::read_dir(root) else {
            return;
        };
        for entry in entries.flatten() {
            if !entry.file_type().is_ok_and(|t| t.is_dir()) {
                continue;
            }
            let path = entry.path();
            if path.extension().is_some_and(|ext| ext == "app") {
                self.add(path);
            } else if depth > 0 && !entry.file_name().to_string_lossy().starts_with('.') {
                self.scan(&path, depth - 1);
            }
        }
    }

    fn add(&mut self, path: PathBuf) {
        if !path.join("Contents/Info.plist").is_file() {
            return;
        }
        if let Some(name) = path.file_stem().and_then(|s| s.to_str()) {
            self.0.entry(name.to_lowercase()).or_default().push(path);
        }
    }

    pub fn paths(&self) -> impl Iterator<Item = &PathBuf> {
        self.0.values().flatten()
    }

    pub fn resolve(&self, name: &str) -> Result<&Path, String> {
        let key = name.to_lowercase();
        let key = if key == "chrome" {
            "google chrome"
        } else {
            &key
        };
        match self.0.get(key).map(Vec::as_slice) {
            Some([path]) => Ok(path),
            Some(_) => Err(format!("Multiple installations of {name}. Check --apps.")),
            None => Err(format!(
                "Cannot find {name}. Check --apps for installed names."
            )),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn lookup_is_exact_and_rejects_ambiguity() {
        let mut apps = Apps::default();
        apps.0.insert(
            "google chrome".into(),
            vec!["/Applications/Google Chrome.app".into()],
        );
        assert_eq!(
            apps.resolve("CHROME").unwrap(),
            Path::new("/Applications/Google Chrome.app")
        );
        assert!(apps.resolve("../Chrome").is_err());
        apps.0
            .get_mut("google chrome")
            .unwrap()
            .push("other".into());
        assert!(apps.resolve("Chrome").is_err());
    }
}
