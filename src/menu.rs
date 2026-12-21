//! In-process bridge. Only the worker owns the models and live AX handles.
mod agent;
mod mcp;
use super::{Intent, Pending, ax, needle::Engine, resolve};
use serde::Deserialize;
use serde_json::{Value, json};
use std::{
    ffi::{CStr, CString, c_char},
    path::{Path, PathBuf},
    sync::{OnceLock, mpsc},
};

pub fn contents() -> Option<PathBuf> {
    let exe = std::env::current_exe().ok()?;
    exe.ends_with("Contents/MacOS/Sezi")
        .then(|| exe.parent().unwrap().parent().unwrap().to_owned())
}

#[derive(Deserialize)]
#[serde(tag = "command", rename_all = "lowercase", deny_unknown_fields)]
enum Request {
    Speech {
        samples: Vec<i16>,
    },
    Preview {
        pid: i32,
        voice: bool,
        mirage: bool,
        text: String,
        #[serde(default)]
        tools: Vec<mcp::Preset>,
    },
    Verify {
        pid: i32,
    },
    Execute {
        pid: i32,
        #[serde(default)]
        external_approved: bool,
    },
    Memory,
    Save {
        category: String,
        name: String,
        value: String,
        #[serde(default)]
        tools: Vec<mcp::Preset>,
    },
    Forget {
        category: String,
        name: String,
    },
    Reset,
    Cancel,
}

enum Review {
    Workflow(i32, agent::Workflow),
    AwaitingMirage(i32, ax::Interaction),
    Ready(i32, Pending),
}

struct Session {
    engine: Engine,
    pending: Option<Review>,
}

impl Session {
    fn handle(&mut self, request: Request) -> Result<Value, String> {
        if let Request::Speech { samples } = request {
            if !(1..=240000).contains(&samples.len()) {
                return Err("Invalid microphone buffer.".into());
            }
            let audio = samples
                .iter()
                .map(|v| *v as f32 / 32768.)
                .collect::<Vec<_>>();
            return match self.engine.transcribe(&audio) {
                Ok(text) => Ok(json!({"text":text})),
                Err(e) if e == "Whistle detected no speech." => Ok(json!({"text":""})),
                Err(e) => Err(e),
            };
        }
        let previous = self.pending.take();
        match request {
            Request::Speech { .. } => unreachable!(),
            Request::Cancel => Ok(json!({})),
            Request::Memory | Request::Save { .. } | Request::Forget { .. } | Request::Reset => {
                let store = crate::memory::Store::local()?;
                match request {
                    Request::Save {
                        category,
                        name,
                        value,
                        tools,
                    } => match category.as_str() {
                        "preferences" => store.save(&name, &value)?,
                        "notes" => store.edit_record(&category, &name, Some(&value))?,
                        "routines" => {
                            if name.trim().to_lowercase().starts_with("recall ") {
                                return Err("Recall is reserved for notes.".into());
                            }
                            agent::plan(&mut self.engine, &value, false, &tools)?;
                            store.edit_record(&category, &name, Some(&value))?;
                        }
                        _ => return Err("Unknown memory category.".into()),
                    },
                    Request::Forget { category, name } => match category.as_str() {
                        "preferences" => store.forget(&name)?,
                        "routines" | "notes" => store.edit_record(&category, &name, None)?,
                        _ => return Err("Unknown memory category.".into()),
                    },
                    Request::Reset => self.engine.context = Default::default(),
                    _ => {}
                }
                Ok(
                    json!({"preferences":store.list()?,"routines":store.records("routines")?,"notes":store.records("notes")?,"context":self.engine.context.current()}),
                )
            }
            Request::Verify { pid } => {
                let Some(Review::AwaitingMirage(target, mut action)) = previous else {
                    return Err("No control awaiting verification.".into());
                };
                if pid != target {
                    return Err("The target application changed.".into());
                }
                action.verify(&mut self.engine)?;
                let plan = Pending::Accessibility(action);
                let preview = json!({"preview":plan});
                self.pending = Some(Review::Ready(pid, plan));
                Ok(preview)
            }
            Request::Execute {
                pid,
                external_approved,
            } => {
                if let Some(Review::Workflow(target, flow)) = previous {
                    if pid != target {
                        return Err("Target application changed.".into());
                    }
                    if flow.uses_server() && !external_approved {
                        return Err("Confirm the local MCP server launch first.".into());
                    }
                    return Ok(json!({"result":flow.run(&mut self.engine,pid)?}));
                }
                let Some(Review::Ready(target, action)) = previous else {
                    return Err("No reviewed preview to execute.".into());
                };
                if pid != target {
                    return Err("The target application changed.".into());
                }
                let result = action.execute(&mut self.engine, Some(target))?.join("\n");
                Ok(json!({"result":result}))
            }
            Request::Preview {
                pid,
                voice,
                mirage,
                text,
                tools,
            } => {
                if pid <= 0 {
                    return Err("Select a target application first.".into());
                }
                let text = if voice {
                    self.engine.load_whistle()?;
                    self.engine.transcribe(&crate::audio::microphone(5)?)?
                } else {
                    text
                };
                let store = crate::memory::Store::local()?;
                let trigger = text.trim().trim_end_matches(['.', '!', '?']).to_lowercase();
                if let Some(key) = trigger.strip_prefix("recall ") {
                    let note = store
                        .records("notes")?
                        .remove(key.trim())
                        .ok_or("No saved note with that name.")?;
                    return Ok(json!({"result":note}));
                }
                // Expand exactly once. Re-plan and review every invocation, including speech.
                let text = store.records("routines")?.remove(&trigger).unwrap_or(text);
                let intent = match agent::plan(&mut self.engine, &text, mirage, &tools)? {
                    agent::Planned::Single(intent) => intent,
                    agent::Planned::Sequence(flow) => {
                        ax::pointer::arm();
                        let preview = flow.preview();
                        self.pending = Some(Review::Workflow(pid, flow));
                        return Ok(preview);
                    }
                };
                let tree = if matches!(intent, Intent::Control(_)) {
                    Some(ax::inspect(Some(&pid.to_string()), false)?)
                } else {
                    None
                };
                let plan = resolve(intent, tree.as_ref())?;
                if mirage && let Pending::Accessibility(action) = plan {
                    // AppKit must get out of the way before the control is captured.
                    self.pending = Some(Review::AwaitingMirage(pid, action));
                    return Ok(json!({"verify":true}));
                }
                let pointer = matches!(plan, Pending::Pointer(_));
                if pointer {
                    ax::pointer::arm();
                }
                let preview = json!({"preview":plan,"pointer":pointer});
                self.pending = Some(Review::Ready(pid, plan));
                Ok(preview)
            }
        }
    }
}

type Message = (Request, mpsc::Sender<Result<Value, String>>);
static WORKER: OnceLock<mpsc::Sender<Message>> = OnceLock::new();
type Reply = extern "C" fn(*const c_char);
type Submit = extern "C" fn(*const c_char, Reply);

extern "C" fn submit(input: *const c_char, reply: Reply) {
    let send = || -> Result<Value, String> {
        // SAFETY: Swift passes a UTF-8 C string valid through the synchronous call.
        let request = serde_json::from_slice(unsafe { CStr::from_ptr(input) }.to_bytes())
            .map_err(|e| e.to_string())?;
        let (tx, rx) = mpsc::channel();
        WORKER
            .get()
            .ok_or("No worker.")?
            .send((request, tx))
            .map_err(|_| "Worker stopped.")?;
        rx.recv().map_err(|_| "Worker stopped.")?
    };
    let response = send().unwrap_or_else(|error| json!({"error":error}));
    let output = CString::new(response.to_string()).expect("JSON escapes NUL");
    reply(output.as_ptr());
}

type Highlight = extern "C" fn(i32, i32, i32, i32);
static HIGHLIGHT: OnceLock<Highlight> = OnceLock::new();
pub fn highlight([x, y, w, h]: [i32; 4]) {
    if let Some(draw) = HIGHLIGHT.get() {
        draw(x, y, w, h)
    }
}

type Window = extern "C" fn(i32, *const c_char) -> i32;
static BROWSER: OnceLock<Window> = OnceLock::new();
pub fn navigate(pid: i32, action: &str) -> Result<(), String> {
    let command = CString::new(action).map_err(|_| "Invalid browser action.")?;
    let send = BROWSER.get().ok_or("Use the menu app for navigation.")?;
    if send(pid, command.as_ptr()) != 0 {
        return Err("Focus a supported browser and enable Accessibility.".into());
    }
    Ok(())
}
static WINDOW: OnceLock<Window> = OnceLock::new();
pub fn arrange(pid: i32, layout: &str) -> Result<(), String> {
    let layout = CString::new(layout).map_err(|_| "Invalid layout.")?;
    let apply = WINDOW
        .get()
        .ok_or("Use the Sezi menu app for window layouts.")?;
    match apply(pid, layout.as_ptr()) {
        0 => Ok(()),
        2 => Err("No previous layout for this window.".into()),
        3 => Err("Window focus changed before the layout could be verified.".into()),
        4 => Err("The window did not reach the requested layout. Check its size limits.".into()),
        _ => Err(
            "Cannot arrange the active window. Check Accessibility and window size limits.".into(),
        ),
    }
}

pub fn run(contents: &Path) -> Result<(), String> {
    let (tx, rx) = mpsc::channel::<Message>();
    WORKER.set(tx).map_err(|_| "Worker already started.")?;
    std::thread::spawn(move || {
        let mut session = Engine::load().map(|engine| Session {
            engine,
            pending: None,
        });
        for (request, reply) in rx {
            let response = match &mut session {
                Ok(s) => s.handle(request),
                Err(e) => Err(e.clone()),
            };
            let _ = reply.send(response);
        }
    });
    // SAFETY: The bundled Swift entry point runs AppKit on the main thread
    // until exit. The library stays loaded throughout the application lifetime.
    unsafe {
        let lib = libloading::Library::new(contents.join("Frameworks/SeziUI.dylib"))
            .map_err(|e| e.to_string())?;
        let _ = HIGHLIGHT.set(
            *lib.get::<Highlight>(b"sezi_highlight")
                .map_err(|e| e.to_string())?,
        );
        let _ = BROWSER.set(
            *lib.get::<Window>(b"sezi_browser")
                .map_err(|e| e.to_string())?,
        );
        let _ = WINDOW.set(
            *lib.get::<Window>(b"sezi_window")
                .map_err(|e| e.to_string())?,
        );
        let start = lib
            .get::<unsafe extern "C" fn(Submit, extern "C" fn(), extern "C" fn() -> u32)>(
                b"sezi_start_v3",
            )
            .map_err(|e| e.to_string())?;
        start(submit, ax::pointer::stop, agent::progress);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[ignore = "requires Needle and Python 3"]
    fn mcp_approval_is_required_and_consumed_once() {
        let _exclusive = crate::needle::MODEL_TEST.lock().unwrap();
        let mut session = Session {
            engine: Engine::load().unwrap(),
            pending: None,
        };
        let preview = || Request::Preview {
            pid: 123,
            voice: false,
            mirage: false,
            text: "Use tool words then wait 1 second".into(),
            tools: vec![mcp::sample()],
        };
        let execute = |external_approved| Request::Execute {
            pid: 123,
            external_approved,
        };
        let review = session.handle(preview()).unwrap();
        assert_eq!(review["preview"]["tool_calls"][0]["name"], "mcp_call");
        assert!(
            session
                .handle(execute(false))
                .unwrap_err()
                .contains("Confirm")
        );
        assert!(session.handle(execute(true)).is_err());
        session.handle(preview()).unwrap();
        session.handle(Request::Cancel).unwrap();
        assert!(session.handle(execute(true)).is_err());
        session.handle(preview()).unwrap();
        let result = session.handle(execute(true)).unwrap();
        assert_eq!(
            result["result"],
            "MCP result · words\nWords: 4\nCompleted 2 steps."
        );
        assert!(session.handle(execute(true)).is_err());
    }
}
