use serde_json::Value;
use std::process::Command;

#[test]
#[ignore = "requires ./setup-needle.sh"]
fn cli_preferences_drive_validated_needle_previews() {
    let home = tempfile::tempdir().unwrap();
    let run = |args: &[&str]| {
        Command::new(env!("CARGO_BIN_EXE_sezi"))
            .env("HOME", home.path())
            .args(args)
            .output()
            .unwrap()
    };
    let ok = |args: &[&str]| {
        let result = run(args);
        assert!(
            result.status.success(),
            "{}",
            String::from_utf8_lossy(&result.stderr)
        );
        serde_json::from_slice::<Value>(&result.stdout).unwrap()
    };
    ok(&["--remember", "browser", "Safari"]);
    assert!(
        home.path()
            .join("Library/Application Support/Sezi/memory.sqlite3")
            .is_file()
    );
    ok(&["--remember", "volume", "40"]);
    assert_eq!(
        ok(&["Open my browser"])["tool_calls"][0]["arguments"]["name"],
        "Safari"
    );
    assert_eq!(
        ok(&["Restore my volume"])["tool_calls"][0]["arguments"]["percent"],
        40
    );
    ok(&["--forget", "browser"]);
    assert!(!run(&["Open my browser"]).status.success());
    assert_eq!(ok(&["--forget-all"]), serde_json::json!({}));
}
