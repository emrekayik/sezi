//! Shared validation for Needle responses and saved plans.
mod apps;
#[cfg(target_os = "macos")]
mod macos;
pub use apps::Apps;
use serde::{Deserialize, Serialize};
use url::Url;

#[derive(Debug, Serialize, Deserialize, PartialEq)]
#[serde(
    tag = "name",
    content = "arguments",
    rename_all = "snake_case",
    deny_unknown_fields
)]
pub enum Action {
    OpenApplication {
        name: String,
    },
    #[serde(alias = "close_application")]
    QuitApplication {
        name: String,
    },
    ListApplications {},
    SetVolume {
        percent: u8,
    },
    MuteVolume {},
    UnmuteVolume {},
    OpenUrl {
        url: String,
    },
    SearchWeb {
        query: String,
    },
    TakeScreenshot {},
    TypeText {
        text: String,
    },
    PressKey {
        key: Key,
    },
    GetActiveWindow {},
    GetClipboard {},
}

#[derive(Debug, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum Key {
    #[serde(rename = "command space")]
    Spotlight,
    #[serde(rename = "command c")]
    Copy,
    #[serde(rename = "command v")]
    Paste,
    #[serde(rename = "command a")]
    SelectAll,
    Escape,
    Tab,
    Space,
    Return,
}

fn check_text(text: &str, limit: usize) -> Result<(), String> {
    if text.trim().is_empty() || text.len() > limit || text.chars().any(char::is_control) {
        return Err(format!("Expected 1 to {limit} bytes of single-line text."));
    }
    Ok(())
}

fn web_url(raw: &str) -> Result<Url, String> {
    check_text(raw, 2048)?;
    if raw.contains(char::is_whitespace) || raw.contains('\\') || raw.starts_with('/') {
        return Err("Invalid website address.".into());
    }
    let url = if raw.contains("://") {
        Url::parse(raw)
    } else {
        Url::parse(&format!("https://{raw}"))
    }
    .map_err(|_| "Invalid website address.")?;
    if !matches!(url.scheme(), "http" | "https")
        || !url.username().is_empty()
        || url.password().is_some()
        || !url
            .host_str()
            .is_some_and(|h| h.contains('.') || h == "localhost" || h.starts_with('['))
    {
        return Err("Use an HTTP or HTTPS website without credentials.".into());
    }
    Ok(url)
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
    pub fn actions(&self) -> &[Action] {
        &self.tool_calls
    }

    pub fn from_json(raw: &str) -> Result<Self, String> {
        let input: Input = serde_json::from_str(raw).map_err(|e| format!("Invalid plan: {e}"))?;
        Self::validate(input.tool_calls)
    }

    pub fn validate(mut tool_calls: Vec<Action>) -> Result<Self, String> {
        if !(1..=8).contains(&tool_calls.len()) {
            return Err("A plan must contain 1 to 8 actions.".into());
        }
        for action in &mut tool_calls {
            match action {
                Action::OpenApplication { name } | Action::QuitApplication { name } => {
                    check_text(name, 200)?;
                    if name.contains(['/', '\\']) {
                        return Err("Expected an application name without a path.".into());
                    }
                }
                Action::SetVolume { percent } if *percent > 100 => {
                    return Err("Volume must be between 0 and 100.".into());
                }
                Action::OpenUrl { url } => *url = web_url(url)?.into(),
                Action::SearchWeb { query } => check_text(query, 512)?,
                Action::TypeText { text } => check_text(text, 2048)?,
                _ => {}
            }
        }
        Ok(Self { tool_calls })
    }

    #[cfg(target_os = "macos")]
    pub fn execute(&self) -> Result<(), String> {
        self.execute_for(None).map(|_| ())
    }

    #[cfg(target_os = "macos")]
    pub fn execute_for(&self, target: Option<i32>) -> Result<Vec<String>, String> {
        let mut results = Vec::new();
        let apps = Apps::discover();
        for action in &self.tool_calls {
            if let Action::OpenApplication { name } | Action::QuitApplication { name } = action {
                apps.resolve(name)?;
            }
        }
        for (index, action) in self.tool_calls.iter().enumerate() {
            let result = macos::execute_one(action, &apps, target)
                .map_err(|error| format!("Action {} failed: {error}", index + 1))?;
            if let Some(value) = result {
                if target.is_none() {
                    eprintln!("Result: {value:?}");
                }
                results.push(value);
            }
        }
        Ok(results)
    }

    #[cfg(not(target_os = "macos"))]
    pub fn execute(&self) -> Result<(), String> {
        Err("Execution requires macOS.".into())
    }
}
