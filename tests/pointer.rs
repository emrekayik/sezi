#![cfg(target_os = "macos")]
use std::{
    io::Write,
    process::{Command, Stdio},
};

fn preview_json(data: &[u8]) -> std::process::Output {
    let mut child = Command::new(env!("CARGO_BIN_EXE_sezi"))
        .arg("--json")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    child.stdin.take().unwrap().write_all(data).unwrap();
    child.wait_with_output().unwrap()
}

#[test]
fn reject_malformed_pointer_plans() {
    for call in [
        r#"{"name":"search_youtube_and_play_random","arguments":{"query":"  "}}"#,
        r#"{"name":"search_youtube_and_play_random","arguments":{"query":"Rust","url":"https://example.org"}}"#,
        r#"{"name":"search_youtube_and_play_random","arguments":{"query":"a\nb"}}"#,
        r#"{"name":"scroll","arguments":{"direction":"sideways"}}"#,
        r#"{"name":"play_random_video","arguments":{"url":"https://example.org"}}"#,
        r#"{"name":"find_youtube_video","arguments":{"topic":" "}}"#,
        r#"{"name":"scroll","arguments":{"direction":"up"}},{"name":"play_random_video","arguments":{}}"#,
    ] {
        assert!(
            !preview_json(format!(r#"{{"tool_calls":[{call}]}}"#).as_bytes())
                .status
                .success()
        );
    }
}

#[test]
#[ignore = "requires ./setup-needle.sh"]
fn real_pointer_prompts_round_trip_without_execution() {
    for (prompt, name, arg) in [
        (
            "Scroll down until you find the Save button",
            "find_control",
            serde_json::json!({"label":"Save"}),
        ),
        (
            "Go back",
            "browser_navigation",
            serde_json::json!({"action":"back"}),
        ),
        (
            "Open a new tab",
            "browser_navigation",
            serde_json::json!({"action":"new tab"}),
        ),
        (
            "Play the third video",
            "play_visible_video",
            serde_json::json!({"position":3}),
        ),
        (
            "Move the window to the left half",
            "arrange_window",
            serde_json::json!({"layout":"left"}),
        ),
        (
            "Open YouTube, search for Rust tutorials and play a random video",
            "search_youtube_and_play_random",
            serde_json::json!({"query":"Rust tutorials"}),
        ),
        (
            "Search YouTube for jazz and play a random video",
            "search_youtube_and_play_random",
            serde_json::json!({"query":"jazz"}),
        ),
        (
            "Scroll down",
            "scroll",
            serde_json::json!({"direction":"down"}),
        ),
        ("Scroll up", "scroll", serde_json::json!({"direction":"up"})),
        (
            "Scroll down until you find a video about Rust",
            "find_youtube_video",
            serde_json::json!({"topic":"Rust"}),
        ),
        (
            "Play a random video on YouTube",
            "play_random_video",
            serde_json::json!({}),
        ),
        (
            "Play a random YouTube video",
            "play_random_video",
            serde_json::json!({}),
        ),
    ] {
        let out = Command::new(env!("CARGO_BIN_EXE_sezi"))
            .arg(prompt)
            .output()
            .unwrap();
        assert!(
            out.status.success(),
            "{prompt}: {}",
            String::from_utf8_lossy(&out.stderr)
        );
        assert_eq!(
            serde_json::from_slice::<serde_json::Value>(&out.stdout).unwrap(),
            serde_json::json!({"tool_calls":[{"name":name,"arguments":arg}]})
        );
        assert_eq!(preview_json(&out.stdout).stdout, out.stdout);
    }
}
