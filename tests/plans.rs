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
        r#"{"tool_calls":[{"name":"open_application","arguments":{"name":"../Terminal"}}]}"#,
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
fn accepts_new_app_names() {
    assert!(
        Plan::from_json(
            r#"{"tool_calls":[{"name":"open_application","arguments":{"name":"Figma"}}]}"#
        )
        .is_ok()
    );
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
    for prompt in ["Don't open Safari", "Set volume to 150%"] {
        let output = infer(prompt);
        assert!(
            !output.status.success() && output.stdout.is_empty(),
            "{prompt}"
        );
    }
}

#[test]
fn validate_desktop_inputs() {
    for call in [
        r#"{"name":"type_text","arguments":{"text":"hello\nworld"}}"#,
        r#"{"name":"press_key","arguments":{"key":"command q"}}"#,
        r#"{"name":"get_clipboard","arguments":{"file":"test"}}"#,
        r#"{"name":"open_url","arguments":{"url":"file:///etc/hosts"}}"#,
        r#"{"name":"open_url","arguments":{"url":"javascript:alert(1)"}}"#,
        r#"{"name":"open_url","arguments":{"url":"https://user@example.com"}}"#,
        r#"{"name":"quit_application","arguments":{"name":"../Foo"}}"#,
    ] {
        assert!(
            Plan::from_json(&format!(r#"{{"tool_calls":[{call}]}}"#)).is_err(),
            "{call}"
        );
    }
}

#[test]
#[ignore = "requires ./setup-needle.sh"]
fn desktop_prompts() {
    for (prompt, expected) in [
        ("Open Figma", "open_application"),
        ("Close Spotify", "quit_application"),
        ("What apps are running?", "list_applications"),
        ("Mute my Mac", "mute_volume"),
        ("Unmute my Mac", "unmute_volume"),
        ("Open youtube.com", "open_url"),
        ("Search for Rust tutorials", "search_web"),
        ("Take a screenshot", "take_screenshot"),
        ("Type hello world", "type_text"),
        ("Press command space", "press_key"),
        ("What am I looking at?", "get_active_window"),
        ("What's on my clipboard?", "get_clipboard"),
    ] {
        let output = Command::new(env!("CARGO_BIN_EXE_sezi"))
            .arg(prompt)
            .output()
            .unwrap();
        assert!(
            output.status.success(),
            "{prompt}: {}",
            String::from_utf8_lossy(&output.stderr)
        );
        let plan: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
        let actions = plan["tool_calls"].as_array().unwrap();
        assert_eq!(actions.len(), 1, "{prompt}");
        assert_eq!(actions[0]["name"], expected, "{prompt}");
        if expected == "open_url" {
            assert_eq!(actions[0]["arguments"]["url"], "https://youtube.com/");
        }
    }
}

#[test]
#[ignore = "requires ./setup-needle.sh"]
fn interactive_session_resets_and_never_executes_piped_input() {
    use std::{io::Write, process::Stdio};
    let mut child = Command::new(env!("CARGO_BIN_EXE_sezi"))
        .arg("-i")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    child.stdin.take().unwrap().write_all(b"Open Figma\n/cancel\n/run\nClose Spotify\nDon't open Safari\n/run\nWhat apps are running?\n/run\n/quit\nOpen Safari\n").unwrap();
    let output = child.wait_with_output().unwrap();
    let status = String::from_utf8(output.stderr).unwrap();
    assert!(output.status.success(), "{status}");
    assert_eq!(status.matches("No pending preview.").count(), 2, "{status}");
    assert!(status.contains("Execution requires an interactive terminal."));
    let plans: Vec<_> = serde_json::Deserializer::from_slice(&output.stdout)
        .into_iter::<serde_json::Value>()
        .map(|v| v.unwrap()["tool_calls"][0]["name"].clone())
        .collect();
    assert_eq!(
        plans,
        ["open_application", "quit_application", "list_applications"]
    );
}
