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
