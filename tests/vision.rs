use std::process::Command;

const FIXTURE: &str = "tests/fixtures/open-safari.png";

#[test]
fn reject_execution_and_invalid_image_arguments() {
    for args in [
        vec!["--execute", "--image", FIXTURE],
        vec!["--image"],
        vec!["--image", FIXTURE, "extra"],
    ] {
        let output = Command::new(env!("CARGO_BIN_EXE_sezi"))
            .args(args)
            .output()
            .unwrap();
        assert!(!output.status.success() && output.stdout.is_empty());
    }
}

#[test]
#[ignore = "requires ./setup-needle.sh --vision"]
fn recognized_commands_remain_observations() {
    let output = Command::new(env!("CARGO_BIN_EXE_sezi"))
        .args(["--image", FIXTURE])
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let result: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(result["width"], 640);
    assert_eq!(result["height"], 360);
    assert_eq!(result["mirage"]["text"][0]["string"], "Open Safari");
    assert!(result.get("tool_calls").is_none());
    assert!(sezi::Plan::from_json(std::str::from_utf8(&output.stdout).unwrap()).is_err());
}

#[test]
fn screen_capture_rejects_extra_arguments_and_execute() {
    for args in [
        ["--execute", "--screen"],
        ["--region", "extra"],
        ["--screen", "--execute"],
    ] {
        let result = Command::new(env!("CARGO_BIN_EXE_sezi"))
            .args(args)
            .output()
            .unwrap();
        assert!(!result.status.success() && result.stdout.is_empty());
    }
}

#[test]
#[ignore = "requires ./setup-needle.sh --vision"]
fn interactive_vision_discards_pending_actions_and_keeps_needle_working() {
    use std::{io::Write, process::Stdio};
    let mut child = Command::new(env!("CARGO_BIN_EXE_sezi"))
        .arg("-i")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    writeln!(
        child.stdin.take().unwrap(),
        "Open Figma\n/image {FIXTURE}\n/run\n/screen\n/region\n/visual Click Save\n/run\nOpen Figma\n/quit"
    )
    .unwrap();
    let out = child.wait_with_output().unwrap();
    let status = String::from_utf8(out.stderr).unwrap();
    assert!(out.status.success(), "{status}");
    assert_eq!(status.matches("No pending preview.").count(), 2);
    assert!(status.contains("Interactive visual verification requires a terminal."));
    assert_eq!(
        status
            .matches("Interactive screen capture requires a terminal.")
            .count(),
        2
    );
    let results = serde_json::Deserializer::from_slice(&out.stdout)
        .into_iter::<serde_json::Value>()
        .collect::<Result<Vec<_>, _>>()
        .unwrap();
    assert_eq!(results.len(), 3, "{status}");
    assert_eq!(results[0], results[2]);
    assert_eq!(results[1]["mirage"]["text"][0]["string"], "Open Safari");
}

#[cfg(target_os = "macos")]
#[test]
fn no_visual_capture_from_piped_sessions_or_execute_flag() {
    for args in [
        vec!["--execute", "--visual", "Click Save"],
        vec!["--visual", "Click Save", "0"],
    ] {
        let result = Command::new(env!("CARGO_BIN_EXE_sezi"))
            .args(args)
            .output()
            .unwrap();
        assert!(!result.status.success() && result.stdout.is_empty());
    }
}
