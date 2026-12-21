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

#[test]
#[ignore = "requires ./setup-needle.sh"]
fn interaction_requires_a_live_snapshot_and_clears_old_previews() {
    use std::{io::Write, process::Stdio};
    let mut child = Command::new(env!("CARGO_BIN_EXE_sezi"))
        .arg("-i")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(b"Open Figma\n/press 1\n/run\n/ax 0\n/focus 1\n/set 1 sample\n/run\n/quit\n")
        .unwrap();
    let output = child.wait_with_output().unwrap();
    assert!(output.status.success());
    let status = String::from_utf8(output.stderr).unwrap();
    assert_eq!(
        status.matches("Inspect with /ax or /menus first.").count(),
        3,
        "{status}"
    );
    assert_eq!(status.matches("No pending preview.").count(), 2, "{status}");
}
