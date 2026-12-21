//! Plan only from the user's words. Never interpret screen text as instructions.
use super::*;
use crate::ax::pointer::{check_stop, pause};
use sezi::{Action, Apps};
use std::time::{Duration, Instant};

use std::sync::atomic::{AtomicU32, Ordering};
static PROGRESS: AtomicU32 = AtomicU32::new(0);
pub extern "C" fn progress() -> u32 {
    PROGRESS.load(Ordering::Relaxed)
}
struct Reset;
impl Drop for Reset {
    fn drop(&mut self) {
        PROGRESS.store(0, Ordering::Relaxed)
    }
}

pub enum Planned {
    Single(Intent),
    Sequence(Workflow),
}

pub struct Workflow {
    steps: Vec<Intent>,
    mirage: bool,
}

fn clauses(text: &str) -> Result<Vec<&str>, String> {
    if text.len() > 4096 {
        return Err("Request too long.".into());
    }
    let lower = text.to_ascii_lowercase();
    let mut out = Vec::new();
    let mut start = 0;
    let mut quoted = false;
    for (i, ch) in lower.char_indices() {
        if ch == '"' {
            quoted = !quoted;
        }
        if !quoted
            && (ch == '\n' || (lower[i..].starts_with("then ") && lower[..i].ends_with([' ', ','])))
        {
            let part = text[start..i].trim_end_matches([' ', ',']);
            let part = if part.to_ascii_lowercase().ends_with(" and") {
                &part[..part.len() - 4]
            } else {
                part
            };
            out.push(part.trim());
            start = i + if ch == '\n' { 1 } else { 5 };
        }
    }
    out.push(text[start..].trim());
    if out.len() > 8 || out.iter().any(|s| s.is_empty()) {
        return Err("Use 1–8 nonempty steps separated by then.".into());
    }
    Ok(out)
}

pub fn plan(engine: &mut Engine, text: &str, mirage: bool) -> Result<Planned, String> {
    let parts = clauses(text)?;
    if parts.len() == 1 {
        return engine.plan(text).map(Planned::Single);
    }
    let mut steps = Vec::new();
    for (i, part) in parts.iter().enumerate() {
        let intent = engine
            .plan(part)
            .map_err(|e| format!("Step {}: {e}", i + 1))?;
        if let Intent::Desktop(plan) = &intent {
            if plan.actions().len() != 1 {
                return Err("Separate each action with then.".into());
            }
            match &plan.actions()[0] {
                Action::OpenApplication { name } => {
                    Apps::discover().resolve(name)?;
                }
                Action::TypeText { .. } | Action::PressKey { .. } => {
                    return Err("Use a named field or control in a workflow.".into());
                }
                _ => {}
            }
        }
        steps.push(intent);
    }
    Ok(Planned::Sequence(Workflow { steps, mirage }))
}

fn wait_for<T>(end: Instant, mut observe: impl FnMut() -> Result<T, String>) -> Result<T, String> {
    for attempt in 0..10 {
        check_stop()?;
        if Instant::now() >= end {
            return Err("Workflow timed out.".into());
        }
        match observe() {
            Ok(value) => return Ok(value),
            Err(e) if attempt == 9 => return Err(e),
            Err(_) => pause(220)?,
        }
    }
    unreachable!()
}

impl Workflow {
    pub fn preview(&self) -> Value {
        let calls = self
            .steps
            .iter()
            .map(|intent| match intent {
                Intent::Desktop(p) => json!(p.actions()[0]),
                Intent::Pointer(p) => json!(p.tool_calls[0]),
                Intent::Control(c) => json!(c),
            })
            .collect::<Vec<_>>();
        json!({"preview":{"tool_calls":calls},"pointer":true,"workflow":true,"mirage":self.mirage})
    }

    pub fn run(self, engine: &mut Engine, mut pid: i32) -> Result<String, String> {
        let mut output = Vec::new();
        let end = Instant::now() + Duration::from_secs(60);
        let total = self.steps.len();
        let _reset = Reset;
        for (i, intent) in self.steps.into_iter().enumerate() {
            PROGRESS.store((((i + 1) << 8) | total) as u32, Ordering::Relaxed);
            let step = || -> Result<(), String> {
                check_stop()?;
                if Instant::now() >= end {
                    return Err("Workflow timed out.".into());
                }
                match intent {
                    Intent::Desktop(plan) => {
                        let launch = match &plan.actions()[0] {
                            Action::OpenApplication { name } => {
                                Some(Apps::discover().resolve(name)?.to_owned())
                            }
                            _ => None,
                        };
                        output.extend(plan.execute_for(Some(pid))?);
                        engine.context.completed(plan.actions());
                        if let Some(path) = launch {
                            pid = wait_for(end, || ax::active_bundle(&path))?;
                        }
                    }
                    Intent::Control(control) => {
                        let mut action = wait_for(end, || {
                            ax::require_focus(pid)?;
                            ax::inspect(Some(&pid.to_string()), false)?.resolve(control.clone())
                        })?;
                        if self.mirage {
                            action.verify(engine)?;
                        }
                        ax::require_focus(pid)?;
                        check_stop()?;
                        action.execute(engine)?;
                    }
                    Intent::Pointer(plan) => output.extend(plan.execute(Some(pid))?),
                }
                Ok(())
            };
            step().map_err(|e| format!("Stopped at step {}/{}: {e}", i + 1, total))?;
            if i + 1 < total {
                pause(250)?;
            }
        }
        output.push(format!("Completed {total} steps."));
        Ok(output.join("\n"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn splits_only_explicit_steps() {
        assert_eq!(
            clauses("Open Safari, THEN scroll down and then scroll up").unwrap(),
            ["Open Safari", "scroll down", "scroll up"]
        );
        assert_eq!(
            clauses("Click \"Now then go\"\nScroll up").unwrap().len(),
            2
        );
        assert!(clauses(&["Go"; 9].join(" then ")).is_err());
        assert!(clauses("Open Safari\n\nScroll up").is_err());
    }
    #[test]
    #[ignore = "requires Needle"]
    fn real_workflow_preview() {
        let _exclusive = crate::needle::MODEL_TEST.lock().unwrap();
        let mut engine = Engine::load().unwrap();
        let Planned::Sequence(flow) = plan(
            &mut engine,
            "Open Safari then scroll down then click the Save button",
            true,
        )
        .unwrap() else {
            panic!("expected sequence")
        };
        let p = flow.preview();
        assert_eq!(p["preview"]["tool_calls"][2]["name"], "click_element");
        assert_eq!(p["preview"]["tool_calls"][1]["name"], "scroll");
        assert!(plan(&mut engine, "Scroll down then don't open Safari", false).is_err());
    }
}
