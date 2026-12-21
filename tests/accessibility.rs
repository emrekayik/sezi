#![cfg(target_os = "macos")]
use std::process::Command;

#[test]
fn permission_check_never_prompts_or_loads_models() {
    let run = Command::new(env!("CARGO_BIN_EXE_sezi"))
        .arg("--ax-status")
        .output()
        .unwrap();
    assert!(run.status.success());
    let status: serde_json::Value = serde_json::from_slice(&run.stdout).unwrap();
    if !status["trusted"].as_bool().unwrap() {
        for flag in ["--ax", "--menus"] {
            let result = Command::new(env!("CARGO_BIN_EXE_sezi"))
                .arg(flag)
                .output()
                .unwrap();
            assert!(!result.status.success() && result.stdout.is_empty());
            assert!(String::from_utf8_lossy(&result.stderr).contains("Privacy & Security"));
        }
    }
}

#[test]
fn reject_invalid_inspection_requests() {
    for args in [
        vec!["--ax", "0"],
        vec!["--menus", "-1"],
        vec!["--ax", "1", "2"],
        vec!["--execute", "--ax"],
        vec!["--menus", "abc"],
    ] {
        let result = Command::new(env!("CARGO_BIN_EXE_sezi"))
            .args(args)
            .output()
            .unwrap();
        assert!(!result.status.success() && result.stdout.is_empty());
    }
}
