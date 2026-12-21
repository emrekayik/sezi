//! One local engine per CLI process. Cactus keeps process-global model state.
#[cfg(target_os = "macos")]
mod models;
mod vision;

fn optional_weights(name: &str, flag: &str) -> Result<Vec<u8>, String> {
    let path = crate::assets().join(format!("{}.cact", name.to_lowercase()));
    #[cfg(target_os = "macos")]
    if crate::menu::contents().is_some() && !path.exists() {
        let home = std::env::home_dir().ok_or("No home directory.")?;
        return models::read(name, &home.join("Library/Application Support/Sezi/Models"));
    }
    fs::read(path).map_err(|e| format!("Run ./setup-needle.sh {flag} to install {name}. {e}"))
}

#[cfg(test)]
pub static MODEL_TEST: std::sync::Mutex<()> = std::sync::Mutex::new(());
use libloading::Library;
use serde::Deserialize;
use sezi::{Action, Plan};
use std::{
    ffi::{CStr, CString, c_char, c_int},
    fs,
    ptr::null,
};

#[derive(Deserialize, serde::Serialize, Clone)]
#[serde(
    tag = "name",
    content = "arguments",
    rename_all = "snake_case",
    deny_unknown_fields
)]
#[derive(Debug, PartialEq)]
pub enum Control {
    ClickElement { label: String },
    FocusField { label: String },
    SetFieldValue { label: String, value: String },
}

#[derive(Deserialize)]
#[serde(untagged)]
enum Call {
    #[cfg(target_os = "macos")]
    Pointer(crate::ax::pointer::Task),
    Control(Control),
    Desktop(Action),
}

#[derive(Debug, PartialEq)]
pub enum Intent {
    #[cfg(target_os = "macos")]
    Pointer(crate::ax::pointer::PointerPlan),
    Desktop(Plan),
    Control(Control),
}

#[derive(Deserialize)]
struct Response {
    success: bool,
    #[serde(rename = "type")]
    kind: String,
    function_calls: Vec<Call>,
    suppressed_calls: Vec<serde_json::Value>,
    validation: Option<Validation>,
}

#[derive(Deserialize)]
struct Validation {
    ungrounded: Vec<serde_json::Value>,
    negation: bool,
}

fn decode(bytes: &[u8]) -> Result<Intent, String> {
    let response: Response =
        serde_json::from_slice(bytes).map_err(|e| format!("Invalid Needle response: {e}"))?;
    if !response.success || response.kind != "call" || response.function_calls.is_empty() {
        return Err("Needle found no supported action.".into());
    }
    let validation = response
        .validation
        .ok_or("Missing Needle validation data.")?;
    if validation.negation
        || !validation.ungrounded.is_empty()
        || !response.suppressed_calls.is_empty()
    {
        return Err("Needle flagged an uncertain or suppressed action. Please rephrase.".into());
    }
    let mut calls = response.function_calls;
    if calls.len() == 1
        && matches!(calls[0], Call::Control(_))
        && let Some(Call::Control(control)) = calls.pop()
    {
        return Ok(Intent::Control(control));
    }
    #[cfg(target_os = "macos")]
    if calls.len() == 1
        && matches!(calls[0], Call::Pointer(_))
        && let Some(Call::Pointer(task)) = calls.pop()
    {
        let plan = crate::ax::pointer::PointerPlan { tool_calls: [task] };
        plan.validate()?;
        return Ok(Intent::Pointer(plan));
    }
    let actions = calls
        .into_iter()
        .map(|call| match call {
            Call::Desktop(action) => Ok(action),
            _ => Err("Request one interface action at a time."),
        })
        .collect::<Result<Vec<_>, _>>()?;
    Plan::validate(actions).map(Intent::Desktop)
}

#[derive(PartialEq)]
enum Tools {
    Desktop,
    Ui,
    Mouse,
    Youtube,
    Window,
    Browser,
    Discovery,
}

pub struct Engine {
    pub context: crate::memory::Context,
    library: Library,
    _weights: Vec<u8>,
    whistle: Option<Vec<u8>>,
    mirage: Option<Vec<u8>>,
    tools: CString,
    ui_tools: CString,
    mouse_tools: CString,
    youtube_tools: CString,
    window_tools: CString,
    browser_tools: CString,
    discovery_tools: CString,
    active_tools: Tools,
}

impl Engine {
    pub fn load() -> Result<Self, String> {
        // Keep the UI schema first so Needle retains field labels when filling controls.
        let ui_tools = include_str!("ui-tools.json").trim();
        let desktop = include_str!("tools.json").trim();
        let tools = CString::new(format!(
            "{},{}",
            ui_tools.strip_suffix(']').unwrap(),
            desktop.strip_prefix('[').unwrap()
        ))
        .expect("static tool schemas");
        let dir = crate::assets();
        let weights = fs::read(dir.join("needle3.cact"))
            .map_err(|e| format!("Cannot read Needle 3 weights. Run ./setup-needle.sh. {e}"))?;

        // SAFETY: Signatures match the Cactus 4.4.0 C ABI pinned by setup-needle.sh.
        // All input storage and the library outlive completion. No audio or index is supplied.
        // The CLI calls this once, on its main thread, before any action can run.
        unsafe {
            #[cfg(target_os = "macos")]
            let engine = crate::menu::contents()
                .map(|c| c.join("Frameworks/libcactus.dylib"))
                .unwrap_or_else(|| dir.join("engine"));
            #[cfg(not(target_os = "macos"))]
            let engine = dir.join("engine");
            let lib = Library::new(engine)
                .map_err(|e| format!("Cannot load Cactus. Run ./setup-needle.sh. {e}"))?;
            type Load = unsafe extern "C" fn(*const u8, u64) -> c_int;
            type Init = unsafe extern "C" fn(*const c_char, *const c_char, *const c_char) -> c_int;
            let incompatible = |e| format!("Incompatible Cactus engine: {e}");
            let load = lib.get::<Load>(b"cactus_load").map_err(incompatible)?;
            let init = lib.get::<Init>(b"cactus_init").map_err(incompatible)?;
            if load(weights.as_ptr(), weights.len() as u64) < 0 {
                return Err("Cactus could not load Needle 3.".into());
            }
            if init(c"".as_ptr(), tools.as_ptr(), null()) < 0 {
                return Err("Cactus could not initialize the tools.".into());
            }
            Ok(Self {
                context: Default::default(),
                library: lib,
                _weights: weights,
                whistle: None,
                mirage: None,
                tools,
                ui_tools: CString::new(ui_tools).expect("static UI tools"),
                discovery_tools: CString::new(include_str!("discovery-tools.json")).unwrap(),
                browser_tools: CString::new(include_str!("browser-tools.json")).unwrap(),
                window_tools: CString::new(include_str!("window-tools.json")).unwrap(),
                youtube_tools: CString::new(include_str!("youtube-tools.json"))
                    .expect("static YouTube tools"),
                mouse_tools: CString::new(include_str!("mouse-tools.json"))
                    .expect("static pointer tools"),
                active_tools: Tools::Desktop,
            })
        }
    }

    pub fn load_whistle(&mut self) -> Result<(), String> {
        if self.whistle.is_some() {
            return Ok(());
        }
        let weights = optional_weights("Whistle", "--voice")?;
        // SAFETY: Same Cactus model loader as Needle. Keep both weight buffers alive.
        unsafe {
            type Load = unsafe extern "C" fn(*const u8, u64) -> c_int;
            let load = self
                .library
                .get::<Load>(b"cactus_load")
                .map_err(|e| e.to_string())?;
            if load(weights.as_ptr(), weights.len() as u64) < 0 {
                return Err("Cannot load Whistle.".into());
            }
        }
        self.whistle = Some(weights);
        Ok(())
    }

    pub fn speech_plan(&mut self, samples: &[f32]) -> Result<Intent, String> {
        let text = self.transcribe(samples)?;
        self.plan(&text)
    }

    pub fn transcribe(&mut self, samples: &[f32]) -> Result<String, String> {
        self.load_whistle()?;
        let mut buffer = vec![0u8; 262144];
        let count = c_int::try_from(samples.len()).map_err(|_| "Audio too long.")?;
        // SAFETY: Cactus 4.4.0 expects mono 16 kHz f32, sample count, language,
        // optional keywords, timestamp flag and a writable byte buffer with capacity.
        unsafe {
            type Transcribe = unsafe extern "C" fn(
                *const f32,
                c_int,
                *const c_char,
                *const c_char,
                c_int,
                *mut u8,
                c_int,
            ) -> c_int;
            let transcribe = self
                .library
                .get::<Transcribe>(b"cactus_transcribe")
                .map_err(|e| e.to_string())?;
            if transcribe(
                samples.as_ptr(),
                count,
                c"en".as_ptr(),
                null(),
                0,
                buffer.as_mut_ptr(),
                buffer.len() as c_int,
            ) < 0
            {
                return Err("Whistle transcription failed.".into());
            }
        }
        #[derive(Deserialize)]
        struct Transcript {
            text: String,
        }
        let raw = CStr::from_bytes_until_nul(&buffer).map_err(|_| "Truncated Whistle response.")?;
        let transcript: Transcript = serde_json::from_slice(raw.to_bytes())
            .map_err(|e| format!("Invalid Whistle response: {e}"))?;
        let text = transcript.text.trim();
        if text.is_empty() {
            return Err("Whistle detected no speech.".into());
        }
        Ok(text.to_owned())
    }

    pub fn plan(&mut self, prompt: &str) -> Result<Intent, String> {
        self.infer(prompt, false)
    }

    pub fn infer(&mut self, prompt: &str, ui: bool) -> Result<Intent, String> {
        if prompt.trim().is_empty() || prompt.len() > 4096 {
            return Err("Enter an English prompt of 1 to 4096 bytes.".into());
        }
        let reference = if ui {
            None
        } else {
            self.context.resolve(prompt)?
        };
        let expanded = reference.as_ref().map(|r| r.prompt());
        let prompt = expanded.as_deref().unwrap_or(prompt);
        let lower = prompt.to_ascii_lowercase();
        let words = lower.trim().trim_start_matches("please ");
        let tools = if ui {
            Tools::Ui
        } else if [
            "go back",
            "go forward",
            "reload",
            "open a new tab",
            "new tab",
            "next tab",
            "previous tab",
            "switch to the next tab",
            "switch to the previous tab",
        ]
        .iter()
        .any(|v| words.starts_with(v))
            || (words.starts_with("play ") && words.contains("video") && !words.contains("random"))
        {
            Tools::Browser
        } else if words.contains("window")
            && [
                "move ",
                "tile ",
                "maximize ",
                "center ",
                "restore ",
                "snap ",
            ]
            .iter()
            .any(|verb| words.starts_with(verb))
        {
            Tools::Window
        } else if words.contains("youtube") && words.contains("search") && words.contains("random")
        {
            Tools::Youtube
        } else if words.starts_with("scroll down until ")
            && (words.contains("button") || words.contains("link"))
        {
            Tools::Discovery
        } else if words.starts_with("scroll ")
            || words.starts_with("find a video")
            || (["play ", "pick ", "select ", "choose "]
                .iter()
                .any(|v| words.starts_with(v))
                && (words.contains("random video") || words.contains("random youtube video")))
        {
            Tools::Mouse
        } else {
            Tools::Desktop
        };
        let prompt = CString::new(prompt).map_err(|_| "Invalid prompt")?;
        let mut buffer = vec![0u8; 65536];
        // SAFETY: The engine owns the loaded library and initialization data.
        // Exclusive access serializes calls. Reset clears the previous turn.
        unsafe {
            type Complete = unsafe extern "C" fn(
                *const c_char,
                *const f32,
                c_int,
                c_int,
                *mut u8,
                c_int,
            ) -> c_int;
            let reset = self
                .library
                .get::<unsafe extern "C" fn()>(b"cactus_reset")
                .map_err(|e| e.to_string())?;
            let complete = self
                .library
                .get::<Complete>(b"cactus_complete")
                .map_err(|e| e.to_string())?;
            if tools != self.active_tools {
                type Init =
                    unsafe extern "C" fn(*const c_char, *const c_char, *const c_char) -> c_int;
                let init = self
                    .library
                    .get::<Init>(b"cactus_init")
                    .map_err(|e| e.to_string())?;
                let schema = match tools {
                    Tools::Desktop => &self.tools,
                    Tools::Ui => &self.ui_tools,
                    Tools::Discovery => &self.discovery_tools,
                    Tools::Browser => &self.browser_tools,
                    Tools::Window => &self.window_tools,
                    Tools::Youtube => &self.youtube_tools,
                    Tools::Mouse => &self.mouse_tools,
                };
                if init(c"".as_ptr(), schema.as_ptr(), null()) < 0 {
                    return Err("Cannot switch Needle tools.".into());
                }
                self.active_tools = tools;
            }
            reset();
            if complete(
                prompt.as_ptr(),
                null(),
                0,
                512,
                buffer.as_mut_ptr(),
                buffer.len() as c_int,
            ) < 0
            {
                return Err("Needle inference failed.".into());
            }
        }
        let intent = decode(
            CStr::from_bytes_until_nul(&buffer)
                .map_err(|_| "Truncated Cactus response.")?
                .to_bytes(),
        )?;
        #[cfg(target_os = "macos")]
        if matches!(
            self.active_tools,
            Tools::Mouse | Tools::Youtube | Tools::Window | Tools::Browser | Tools::Discovery
        ) {
            use crate::ax::pointer::{Direction, Task};
            let Intent::Pointer(plan) = &intent else {
                return Err("No matching pointer action.".into());
            };
            let grounded = match &plan.tool_calls[0] {
                Task::FindControl { label } => {
                    self.active_tools == Tools::Discovery
                        && words.contains(&label.to_ascii_lowercase())
                }
                Task::BrowserNavigation { action } => {
                    self.active_tools == Tools::Browser && words.contains(action)
                }
                Task::PlayVisibleVideo { position } => {
                    let ordinal = crate::ax::pointer::ORDINALS[usize::from(*position) - 1];
                    self.active_tools == Tools::Browser
                        && words.starts_with("play ")
                        && words
                            .split(|c: char| !c.is_alphanumeric())
                            .any(|w| w == ordinal || w == position.to_string())
                }
                Task::ArrangeWindow { layout } => {
                    self.active_tools == Tools::Window
                        && words
                            .split(|c: char| !c.is_alphanumeric())
                            .any(|w| w == layout)
                }
                Task::SearchYoutubeAndPlayRandom { query } => {
                    self.active_tools == Tools::Youtube
                        && words.contains("play")
                        && words.contains("random video")
                        && words.contains(&query.to_ascii_lowercase())
                }
                _ if self.active_tools == Tools::Youtube => false,
                Task::Scroll { direction } => {
                    !words.contains("until")
                        && !words.contains("random")
                        && words.starts_with(match direction {
                            Direction::Down => "scroll down",
                            Direction::Up => "scroll up",
                        })
                }
                Task::FindYoutubeVideo { topic } => {
                    words.contains("video") && words.contains(&topic.to_ascii_lowercase())
                }
                Task::PlayRandomVideo {} => {
                    (words.contains("random video") || words.contains("random youtube video"))
                        && !words.contains("until")
                }
                _ => false,
            };
            if !grounded {
                return Err(
                    "The pointer action did not match the request. Please rephrase.".into(),
                );
            }
        }
        if ui && !matches!(intent, Intent::Control(_)) {
            return Err("Expected an interface action.".into());
        }
        if let Some(expected) = reference
            && !matches!(&intent,Intent::Desktop(plan) if expected.matches(plan.actions()))
        {
            return Err(
                "Needle returned a different action for the resolved reference. Please rephrase."
                    .into(),
            );
        }
        Ok(intent)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn only_accept_validated_calls() {
        let valid = json!({"success":true,"type":"call","function_calls":[{"name":"set_volume","arguments":{"percent":40}}],
            "validation":{"negation":false,"ungrounded":[]},"suppressed_calls":[]});
        let parse = |value: &serde_json::Value| decode(value.to_string().as_bytes());
        assert_eq!(
            parse(&valid).unwrap(),
            Intent::Desktop(
                Plan::from_json(
                    r#"{"tool_calls":[{"name":"set_volume","arguments":{"percent":40}}]}"#
                )
                .unwrap()
            )
        );
        for (path, value) in [
            ("/validation", json!(null)),
            ("/validation/negation", json!(true)),
            ("/validation/ungrounded", json!(["percent"])),
            ("/suppressed_calls", json!([{}])),
            ("/function_calls/0/arguments/percent", json!(101)),
            ("/function_calls/0/name", json!("shell")),
            ("/success", json!(false)),
            ("/type", json!("answer")),
        ] {
            let mut bad = valid.clone();
            *bad.pointer_mut(path).unwrap() = value;
            assert!(parse(&bad).is_err(), "{path}");
        }
    }
}
