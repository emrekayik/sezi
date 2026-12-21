//! Local command planning and the shared validation boundary for tool calls.
use serde::{Deserialize, Serialize};

#[derive(Debug, Serialize, Deserialize, PartialEq)]
#[serde(
    tag = "name",
    content = "arguments",
    rename_all = "snake_case",
    deny_unknown_fields
)]
pub enum Action {
    OpenApplication(AppArgs),
    SetVolume(VolumeArgs),
}

#[derive(Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct AppArgs {
    pub name: App,
}

#[derive(Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct VolumeArgs {
    percent: u8,
}

#[derive(Debug, Serialize, Deserialize, PartialEq)]
pub enum App {
    Safari,
    Chrome,
    Finder,
    Spotify,
    Notes,
    Music,
    Calculator,
}

impl App {
    pub fn bundle_id(&self) -> &'static str {
        match self {
            Self::Chrome => "com.google.Chrome",
            Self::Safari => "com.apple.Safari",
            Self::Finder => "com.apple.finder",
            Self::Spotify => "com.spotify.client",
            Self::Notes => "com.apple.Notes",
            Self::Music => "com.apple.Music",
            Self::Calculator => "com.apple.calculator",
        }
    }
}

#[derive(Debug, Serialize, PartialEq)]
pub struct Plan {
    tool_calls: Vec<Action>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Input {
    tool_calls: Vec<Action>,
}

impl Plan {
    pub fn from_json(raw: &str) -> Result<Self, String> {
        let input: Input = serde_json::from_str(raw).map_err(|e| format!("Invalid plan: {e}"))?;
        Self::validate(input.tool_calls)
    }

    pub fn validate(tool_calls: Vec<Action>) -> Result<Self, String> {
        if !(1..=8).contains(&tool_calls.len()) {
            return Err("A plan must contain 1 to 8 actions.".into());
        }
        for action in &tool_calls {
            if let Action::SetVolume(args) = action
                && args.percent > 100
            {
                return Err("Volume must be between 0 and 100.".into());
            }
        }
        Ok(Self { tool_calls })
    }

    pub fn execute(&self) -> Result<(), String> {
        for (index, action) in self.tool_calls.iter().enumerate() {
            execute_one(action).map_err(|error| format!("Action {} failed: {error}", index + 1))?;
        }
        Ok(())
    }
}

#[cfg(target_os = "macos")]
fn execute_one(action: &Action) -> Result<(), String> {
    use std::process::Command;
    let output = match action {
        Action::OpenApplication(args) => Command::new("/usr/bin/open")
            .args(["-b", args.name.bundle_id()])
            .output(),
        Action::SetVolume(args) => Command::new("/usr/bin/osascript")
            .arg("-e")
            .arg(format!("set volume output volume {}", args.percent))
            .output(),
    }
    .map_err(|e| e.to_string())?;
    if output.status.success() {
        Ok(())
    } else {
        Err(String::from_utf8_lossy(&output.stderr).trim().to_owned())
    }
}

#[cfg(not(target_os = "macos"))]
fn execute_one(_: &Action) -> Result<(), String> {
    Err("Execution requires macOS.".into())
}
