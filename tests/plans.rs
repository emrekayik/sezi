use sezi::Plan;
use std::process::Command;

#[test]
fn volume_limits() {
    let plan = |n: &str| {
        Plan::from_json(&format!(
            r#"{{"tool_calls":[{{"name":"set_volume","arguments":{{"percent":{n}}}}}]}}"#
        ))
    };
    for n in ["0", "100"] {
        assert!(plan(n).is_ok());
    }
    for n in ["-1", "101", "256", "1.5", r#""50""#] {
        assert!(plan(n).is_err());
    }
}

#[test]
fn reject_invalid_plans() {
    for raw in [
        r#"{"tool_calls":[]}"#,
        r#"{"tool_calls":[{"name":"set_volume","arguments":{"percent":101}}]}"#,
        r#"{"tool_calls":[{"name":"open_application","arguments":{"name":"Terminal"}}]}"#,
        r#"{"tool_calls":[{"name":"open_application","arguments":{"name":"Finder","extra":1}}]}"#,
        r#"{"tool_calls":[{"name":"shell","arguments":{}}]}"#,
    ] {
        assert!(Plan::from_json(raw).is_err(), "{raw}");
    }
    let call = r#"{"name":"set_volume","arguments":{"percent":20}}"#;
    let too_many = format!(r#"{{"tool_calls":[{}]}}"#, [call; 9].join(","));
    assert!(Plan::from_json(&too_many).is_err());
}

#[test]
fn advertised_apps_are_supported() {
    let tools: serde_json::Value = serde_json::from_str(include_str!("../src/tools.json")).unwrap();
    let apps = tools[0]["parameters"]["properties"]["name"]["enum"]
        .as_array()
        .unwrap();
    for name in apps {
        let app: sezi::App = serde_json::from_value(name.clone()).unwrap();
        assert!(!app.bundle_id().is_empty());
    }
    assert_eq!(sezi::App::Chrome.bundle_id(), "com.google.Chrome");
}

#[test]
fn cli_preview_round_trip() {
    let output = Command::new(env!("CARGO_BIN_EXE_sezi"))
        .arg("--json")
        .stdin(std::fs::File::open("examples/plan.json").unwrap())
        .output()
        .unwrap();
    assert!(output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr).contains("Preview"));
    assert_eq!(
        Plan::from_json(std::str::from_utf8(&output.stdout).unwrap()).unwrap(),
        Plan::from_json(include_str!("../examples/plan.json")).unwrap()
    );
}

#[test]
fn needle_requires_review() {
    for args in [
        vec!["--execute", "Open Safari"],
        vec!["--execute", "--needle", "Open Safari"],
    ] {
        let output = Command::new(env!("CARGO_BIN_EXE_sezi"))
            .args(args)
            .output()
            .unwrap();
        assert!(!output.status.success());
        assert!(String::from_utf8_lossy(&output.stderr).contains("Review"));
    }
}

#[test]
#[ignore = "requires ./setup-needle.sh"]
fn chrome_preview_with_and_without_flag() {
    let prompt = "Please launch Chrome and turn the volume down to 40%";
    let expected=Plan::from_json(r#"{"tool_calls":[{"name":"open_application","arguments":{"name":"Chrome"}},{"name":"set_volume","arguments":{"percent":40}}]}"#).unwrap();
    for args in [vec![prompt], vec!["--needle", prompt]] {
        let output = Command::new(env!("CARGO_BIN_EXE_sezi"))
            .args(args)
            .output()
            .unwrap();
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
        assert_eq!(
            Plan::from_json(std::str::from_utf8(&output.stdout).unwrap()).unwrap(),
            expected
        );
    }
}

#[test]
#[ignore = "requires ./setup-needle.sh"]
fn local_needle_inference() {
    let infer = |prompt: &str| {
        Command::new(env!("CARGO_BIN_EXE_sezi"))
            .arg(prompt)
            .output()
            .unwrap()
    };
    let output = infer("Launch Safari and set the volume to 40 percent");
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(
        Plan::from_json(std::str::from_utf8(&output.stdout).unwrap()).unwrap(),
        Plan::from_json(include_str!("../examples/plan.json")).unwrap()
    );
    for prompt in [
        "Don't open Safari",
        "Open Terminal",
        "Set volume to 150%",
        "What is the weather?",
    ] {
        let output = infer(prompt);
        assert!(
            !output.status.success() && output.stdout.is_empty(),
            "{prompt}"
        );
    }
}
