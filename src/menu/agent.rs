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
    steps: Vec<ActionStep>,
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

enum ActionStep {
    Native(Intent),
    External { preset: mcp::Preset, list: bool },
    Wait(u64),
}

fn extension(part: &str, tools: &[mcp::Preset]) -> Result<Option<ActionStep>, String> {
    let normalized = part
        .trim()
        .trim_end_matches(['.', '!', '?'])
        .to_ascii_lowercase();
    let words = normalized.split_whitespace().collect::<Vec<_>>();
    match words.as_slice() {
        ["wait", n, "second" | "seconds"] => {
            let seconds = n
                .parse::<u64>()
                .ok()
                .filter(|n| (1..=15).contains(n))
                .ok_or("Wait for 1–15 seconds per step.")?;
            Ok(Some(ActionStep::Wait(seconds)))
        }
        ["use" | "inspect", "tool", alias] => {
            let mut matches = tools
                .iter()
                .filter(|item| item.alias.eq_ignore_ascii_case(alias));
            let preset = matches
                .next()
                .ok_or("Unknown tool alias. Check Settings → Tools.")?;
            if matches.next().is_some() {
                return Err("Duplicate tool aliases.".into());
            }
            preset.validate()?;
            let list = words[0] == "inspect";
            if !list && preset.tool.is_empty() {
                return Err("Choose a tool name in Settings → Tools first.".into());
            }
            Ok(Some(ActionStep::External {
                preset: preset.clone(),
                list,
            }))
        }
        ["wait", ..] => Err("Use Wait N seconds, where N is from 1 to 15.".into()),
        ["use" | "inspect", "tool", ..] => Err("Use one saved tool alias.".into()),
        _ => Ok(None),
    }
}

pub fn plan(
    engine: &mut Engine,
    text: &str,
    mirage: bool,
    tools: &[mcp::Preset],
) -> Result<Planned, String> {
    let parts = clauses(text)?;
    let mut steps = Vec::new();
    let mut delay = 0;
    for (i, part) in parts.iter().enumerate() {
        if let Some(step) = extension(part, tools)? {
            if let ActionStep::Wait(seconds) = step {
                delay += seconds;
                if delay > 30 {
                    return Err("Use at most 30 seconds of waits per workflow.".into());
                }
            }
            steps.push(step);
            continue;
        }
        if parts.len() == 1 {
            return engine.plan(text).map(Planned::Single);
        }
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
        steps.push(ActionStep::Native(intent));
    }
    Ok(Planned::Sequence(Workflow { steps, mirage }))
}

// Only observations are repeatable. An AX error after dispatch may still mean
// the app received the action, so dispatch never runs inside this loop.
fn checkpoint(end: Instant) -> Result<(), String> {
    check_stop()?;
    if Instant::now() >= end {
        return Err("Workflow timed out.".into());
    }
    Ok(())
}

fn observe_until<T>(
    attempts: usize,
    mut read: impl FnMut() -> Result<ax::Observation<T>, String>,
    mut guard: impl FnMut() -> Result<(), String>,
    mut wait: impl FnMut() -> Result<(), String>,
) -> Result<T, String> {
    for attempt in 1..=attempts {
        guard()?;
        let state = read()?;
        guard()?;
        match state {
            ax::Observation::Ready(value) => return Ok(value),
            ax::Observation::Waiting(reason) if attempt == attempts => return Err(reason.into()),
            ax::Observation::Waiting(_) => wait()?,
        }
    }
    unreachable!()
}

#[repr(u32)]
enum Phase {
    Observe = 1,
    Run,
    Check,
    Retry,
}

struct Step {
    index: usize,
    total: usize,
    end: Instant,
}

impl Step {
    fn phase(&self, phase: Phase) {
        // Shared with Activity.swift: phase, step index, step count.
        let position = ((self.index << 8) | self.total) as u32;
        PROGRESS.store(((phase as u32) << 16) | position, Ordering::Relaxed);
    }

    fn observe<T>(
        &self,
        phase: Phase,
        read: impl FnMut() -> Result<ax::Observation<T>, String>,
    ) -> Result<T, String> {
        self.phase(phase);
        observe_until(
            10,
            read,
            || checkpoint(self.end),
            || {
                self.phase(Phase::Retry);
                pause(220)
            },
        )
    }
}

impl Workflow {
    pub fn uses_server(&self) -> bool {
        self.steps
            .iter()
            .any(|step| matches!(step, ActionStep::External { .. }))
    }

    pub fn preview(&self) -> Value {
        let calls = self
            .steps
            .iter()
            .map(|step| match step {
                ActionStep::Wait(seconds) => json!({"name":"wait","arguments":{"seconds":seconds}}),
                ActionStep::External { preset, list } => {
                    let mut args = json!({"alias":preset.alias,"executable":preset.executable,"args":preset.args});
                    if !list {
                        args["tool"] = json!(preset.tool);
                        args["input"] = preset.input.clone();
                    }
                    json!({"name":if *list {"mcp_inspect"} else {"mcp_call"}, "arguments":args})
                }
                ActionStep::Native(intent) => match intent {
                Intent::Desktop(p) => json!(p.actions()[0]),
                Intent::Pointer(p) => json!(p.tool_calls[0]),
                Intent::Control(c) => json!(c),
                },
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
            let current = Step {
                index: i + 1,
                total,
                end,
            };
            let step = || -> Result<(), String> {
                checkpoint(end)?;
                current.phase(Phase::Run);
                let intent = match intent {
                    ActionStep::Native(native) => native,
                    ActionStep::Wait(seconds) => {
                        current.phase(Phase::Retry);
                        for _ in 0..seconds {
                            checkpoint(end)?;
                            pause(1000)?;
                        }
                        return checkpoint(end);
                    }
                    ActionStep::External { preset, list } => {
                        output.push(preset.run(list, end)?);
                        return Ok(());
                    }
                };
                match intent {
                    Intent::Desktop(plan) => {
                        let launch = match &plan.actions()[0] {
                            Action::OpenApplication { name } => {
                                Some(Apps::discover().resolve(name)?.to_owned())
                            }
                            _ => None,
                        };
                        output.extend(plan.execute_for(Some(pid))?);
                        if let Some(path) = launch {
                            pid = current.observe(Phase::Check, || ax::active_bundle(&path))?;
                        }
                        engine.context.completed(plan.actions());
                    }
                    Intent::Control(control) => {
                        let window =
                            current.observe(Phase::Observe, || ax::ControlWindow::current(pid))?;
                        let mut action =
                            current.observe(Phase::Observe, || window.observe(&control))?;
                        if self.mirage {
                            current.phase(Phase::Check);
                            observe_until(
                                3,
                                || action.visual_observation(engine, true),
                                || checkpoint(end),
                                || pause(220),
                            )?;
                        }
                        current.phase(Phase::Run);
                        action.dispatch(|| {
                            ax::require_focus(pid)?;
                            checkpoint(end)
                        })?;
                        current.observe(Phase::Check, || action.focus_result())?;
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
        output.push(if total == 1 {
            "Completed 1 step.".into()
        } else {
            format!("Completed {total} steps.")
        });
        Ok(output.join("\n"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn observations_recover_without_repeating_actions() {
        let mut reads = 0;
        let mut waits = 0;
        let value = observe_until(
            10,
            || {
                reads += 1;
                if reads < 3 {
                    Ok(ax::Observation::Waiting("loading"))
                } else {
                    Ok(ax::Observation::Ready(42))
                }
            },
            || Ok(()),
            || {
                waits += 1;
                Ok(())
            },
        )
        .unwrap();
        assert_eq!((value, reads, waits), (42, 3, 2));
        let fatal = observe_until::<()>(10, || Err("ambiguous".into()), || Ok(()), || panic!());
        assert_eq!(fatal.unwrap_err(), "ambiguous");
    }

    #[test]
    fn observations_respect_limit_and_cancellation_after_read() {
        let mut reads = 0;
        let result = observe_until::<()>(
            10,
            || {
                reads += 1;
                Ok(ax::Observation::Waiting("disabled"))
            },
            || Ok(()),
            || Ok(()),
        );
        assert_eq!(reads, 10);
        assert_eq!(result.unwrap_err(), "disabled");
        let mut checks = [Ok(()), Err("cancelled".into())].into_iter();
        let result = observe_until(
            10,
            || Ok(ax::Observation::Ready(1)),
            || checks.next().unwrap(),
            || panic!(),
        );
        assert_eq!(result.unwrap_err(), "cancelled");
    }

    #[test]
    fn explicit_tool_and_pause_steps() {
        let preset = mcp::sample();
        assert!(matches!(
            extension("Use tool WORDS.", std::slice::from_ref(&preset)),
            Ok(Some(ActionStep::External { list: false, .. }))
        ));
        assert!(matches!(
            extension("Inspect tool words", &[preset]),
            Ok(Some(ActionStep::External { list: true, .. }))
        ));
        assert!(matches!(
            extension("Wait 2 seconds", &[]),
            Ok(Some(ActionStep::Wait(2)))
        ));
        for bad in [
            "Use tool",
            "Use tool unknown",
            "Use tool words extra",
            "Wait 0 seconds",
            "Wait 16 seconds",
        ] {
            assert!(extension(bad, &[]).is_err());
        }
    }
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
        let mut preset = mcp::sample();
        // Preview must never start the process or require a live server.
        preset.executable = "/missing/server".into();
        let Planned::Sequence(mixed) = plan(
            &mut engine,
            "Scroll down then wait 1 second then use tool words",
            false,
            &[preset],
        )
        .unwrap() else {
            panic!()
        };
        let preview = mixed.preview();
        assert_eq!(
            preview["preview"]["tool_calls"][2]["arguments"]["input"]["text"],
            "Open Safari then wait"
        );
        assert!(
            plan(
                &mut engine,
                "Wait 15 seconds then wait 15 seconds then wait 1 second",
                false,
                &[]
            )
            .is_err()
        );
        let Planned::Sequence(flow) = plan(
            &mut engine,
            "Open Safari then scroll down then click the Save button",
            true,
            &[],
        )
        .unwrap() else {
            panic!("expected sequence")
        };
        let p = flow.preview();
        assert_eq!(p["preview"]["tool_calls"][2]["name"], "click_element");
        assert_eq!(p["preview"]["tool_calls"][1]["name"], "scroll");
        assert!(
            plan(
                &mut engine,
                "Scroll down then don't open Safari",
                false,
                &[]
            )
            .is_err()
        );
    }
}
