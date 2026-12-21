use sha2::{Digest, Sha256};
use std::{fs, path::Path};

#[derive(serde::Deserialize)]
struct Model {
    name: String,
    bytes: u64,
    sha256: String,
}

pub(super) fn read(name: &str, directory: &Path) -> Result<Vec<u8>, String> {
    let models: Vec<Model> =
        serde_json::from_str(include_str!("../../macos/models.json")).map_err(|e| e.to_string())?;
    let model = models
        .iter()
        .find(|m| m.name == name)
        .ok_or("Unknown model.")?;
    let path = directory.join(format!("{}.cact", name.to_lowercase()));
    let missing = format!("Install {name} in Settings → Models.");
    let invalid = format!("Reinstall {name} in Settings → Models. The file failed verification.");
    let info = fs::symlink_metadata(&path).map_err(|_| missing.clone())?;
    if !info.is_file() || info.len() != model.bytes {
        return Err(invalid);
    }
    let data = fs::read(path).map_err(|_| missing)?;
    if format!("{:x}", Sha256::digest(&data)) != model.sha256 {
        return Err(invalid);
    }
    Ok(data)
}

#[test]
fn reject_missing_truncated_and_modified_models() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("whistle.cact");
    assert!(read("Whistle", dir.path()).unwrap_err().contains("Install"));
    fs::write(&path, b"partial").unwrap();
    assert!(
        read("Whistle", dir.path())
            .unwrap_err()
            .contains("verification")
    );
    fs::File::create(path).unwrap().set_len(16919407).unwrap();
    assert!(
        read("Whistle", dir.path())
            .unwrap_err()
            .contains("verification")
    );
}
