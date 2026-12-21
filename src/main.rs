mod audio;
#[cfg(target_os = "macos")]
mod ax;
mod memory;
#[cfg(target_os = "macos")]
mod menu;
mod needle;

fn assets() -> std::path::PathBuf {
    #[cfg(target_os = "macos")]
    if let Some(contents) = menu::contents() {
        return contents.join("Resources");
    }
    std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(".cactus")
}
use needle::Intent;
use sezi::Plan;
use std::{
    env,
    io::{self, IsTerminal, Read, Write},
    process::ExitCode,
};

const HELP: &str = r#"Sezi • Local desktop assistant

  sezi "Please launch Chrome and turn the volume down to 40%"
  sezi --ui "Focus the Search field"
  sezi --visual "Click the Save button" [PID]
  sezi --screen | --region
  sezi --image picture.png
  sezi --voice [seconds]
  sezi --audio command.wav
  sezi --interactive | -i
  sezi --ax-status | --ax [PID] | --menus [PID]
  sezi --memory | --remember NAME VALUE | --forget NAME | --forget-all
  sezi --apps
  sezi [--execute] --json < plan.json

Preview by default. Use --execute to run a reviewed plan on macOS.
Needle 3 previews all prompts. The --needle flag is optional. Run ./setup-needle.sh once before use.
Image analysis requires ./setup-needle.sh --vision.
Voice requires FFmpeg and ./setup-needle.sh --voice. Recording defaults to 5 seconds.
Use --apps to list installed applications."#;

fn run() -> Result<(), String> {
    #[cfg(target_os = "macos")]
    if let Some(contents) = menu::contents() {
        return menu::run(&contents);
    }
    let mut args = env::args().skip(1).peekable();
    if matches!(
        args.peek().map(String::as_str),
        None | Some("-h" | "--help")
    ) {
        println!("{HELP}");
        return Ok(());
    }
    let execute = args.next_if(|s| s == "--execute").is_some();
    let input = args.next().ok_or("Missing command.")?;
    if !execute
        && matches!(
            input.as_str(),
            "--memory" | "--remember" | "--forget" | "--forget-all"
        )
    {
        let values = args.collect::<Vec<_>>();
        return show(&memory::Store::local()?.command(
            &input[2..],
            &values.iter().map(String::as_str).collect::<Vec<_>>(),
        )?);
    }
    if matches!(input.as_str(), "--interactive" | "-i") && !execute && args.peek().is_none() {
        return interactive();
    }
    #[cfg(target_os = "macos")]
    if !execute && input == "--ax-status" && args.peek().is_none() {
        return show(&ax::status());
    }
    #[cfg(target_os = "macos")]
    if !execute && matches!(input.as_str(), "--ax" | "--menus") {
        let target = args.next();
        if args.next().is_some() {
            return Err("Expected at most one PID.".into());
        }
        return show(&ax::inspect(target.as_deref(), input == "--menus")?);
    }
    #[cfg(target_os = "macos")]
    if input == "--visual" && !execute {
        let prompt = args.next().ok_or("Expected a UI request.")?;
        let pid = args.next();
        if args.next().is_some() {
            return Err("Usage: sezi --visual REQUEST [PID]".into());
        }
        let mut engine = needle::Engine::load()?;
        let tree = ax::inspect(pid.as_deref(), false)?;
        show(&visual(&mut engine, &prompt, Some(&tree))?)?;
        eprintln!("Visual preview only. No actions executed.");
        return Ok(());
    }
    if input == "--apps" && !execute && args.peek().is_none() {
        for path in sezi::Apps::discover().paths() {
            println!("{}", path.display());
        }
        return Ok(());
    }
    if matches!(input.as_str(), "--screen" | "--region") && !execute {
        if args.next().is_some() {
            return Err("Use --screen or --region without arguments.".into());
        }
        return show(&needle::Engine::load()?.screen(input == "--region")?);
    }
    if input == "--image" && !execute {
        let file = args.next().ok_or("Expected a PNG or JPEG file.")?;
        if args.next().is_some() {
            return Err("Usage: sezi --image FILE".into());
        }
        return show(&needle::Engine::load()?.image(std::path::Path::new(&file))?);
    }
    if input == "--voice" && !execute {
        let seconds = audio::duration(args.next().as_deref())?;
        if args.next().is_some() {
            return Err("Usage: sezi --voice [seconds]".into());
        }
        return show_intent(record(&mut needle::Engine::load()?, seconds)?);
    }
    if input == "--audio" && !execute {
        let file = args.next().ok_or("Expected a WAV file after --audio.")?;
        if args.next().is_some() {
            return Err("Expected a single WAV file.".into());
        }
        let samples = audio::wav(&file)?;
        return show_intent(needle::Engine::load()?.speech_plan(&samples)?);
    }
    if input != "--json" {
        if execute {
            return Err(
                "Review the Needle preview first. Use --execute --json with the saved plan.".into(),
            );
        }
        let ui = input == "--ui";
        let prompt = if matches!(input.as_str(), "--needle" | "--ui") {
            args.next().ok_or("Missing English prompt.")?
        } else if input.starts_with('-') {
            return Err(format!("Unknown option {input}. See sezi --help."));
        } else {
            input
        };
        if args.next().is_some() {
            return Err("Quote the entire prompt.".into());
        }
        return show_intent(needle::Engine::load()?.infer(&prompt, ui)?);
    }
    if args.next().is_some() {
        return Err("The --json option reads a plan from stdin.".into());
    }
    let mut raw = String::new();
    io::stdin()
        .take(65537)
        .read_to_string(&mut raw)
        .map_err(|e| e.to_string())?;
    if raw.len() > 65536 {
        return Err("Plan exceeds 64 KiB.".into());
    }
    #[cfg(target_os = "macos")]
    if let Ok(plan) = serde_json::from_str::<ax::pointer::PointerPlan>(&raw) {
        plan.validate()?;
        show(&plan)?;
        if execute {
            for value in plan.execute(None)? {
                eprintln!("{value:?}");
            }
        }
        return Ok(());
    }
    preview(&Plan::from_json(&raw)?, execute)
}

fn read_line(label: &str) -> Result<Option<String>, String> {
    eprint!("{label}");
    io::stderr().flush().map_err(|e| e.to_string())?;
    let mut line = String::new();
    if io::stdin()
        .read_line(&mut line)
        .map_err(|e| e.to_string())?
        == 0
    {
        return Ok(None);
    }
    Ok(Some(line.trim().to_owned()))
}

fn record(engine: &mut needle::Engine, seconds: u8) -> Result<Intent, String> {
    engine.load_whistle()?;
    let samples = audio::microphone(seconds)?;
    engine.speech_plan(&samples)
}

fn request(engine: &mut needle::Engine, line: &str) -> Result<Intent, String> {
    if let Some(prompt) = line.strip_prefix("/ui ") {
        return engine.infer(prompt, true);
    }
    if line == "/voice" || line.starts_with("/voice ") {
        if !io::stdin().is_terminal() {
            return Err("Interactive recording requires a terminal.".into());
        }
        let seconds = audio::duration(line.split_once(' ').map(|(_, s)| s.trim()))?;
        return record(engine, seconds);
    }
    if line.starts_with('/') {
        return Err("Unknown command. Try /help.".into());
    }
    engine.plan(line)
}

#[derive(serde::Serialize)]
#[serde(untagged)]
enum Pending {
    #[cfg(target_os = "macos")]
    Pointer(ax::pointer::PointerPlan),
    Plan(Plan),
    #[cfg(target_os = "macos")]
    Accessibility(ax::Interaction),
}

#[cfg(target_os = "macos")]
type Tree = ax::Snapshot;
#[cfg(not(target_os = "macos"))]
type Tree = ();

fn resolve(intent: Intent, tree: Option<&Tree>) -> Result<Pending, String> {
    match intent {
        #[cfg(target_os = "macos")]
        Intent::Pointer(task) => Ok(Pending::Pointer(task)),
        Intent::Desktop(plan) => Ok(Pending::Plan(plan)),
        #[cfg(target_os = "macos")]
        Intent::Control(control) => {
            let current;
            let target = if let Some(tree) = tree {
                tree
            } else {
                current = ax::inspect(None, false)?;
                &current
            };
            Ok(Pending::Accessibility(target.resolve(control)?))
        }
        #[cfg(not(target_os = "macos"))]
        Intent::Control(_) => {
            let _ = tree;
            Err("Interface actions require macOS.".into())
        }
    }
}

fn show_intent(intent: Intent) -> Result<(), String> {
    show(&resolve(intent, None)?)?;
    eprintln!("Preview only. No actions executed.");
    Ok(())
}

#[cfg(target_os = "macos")]
fn visual(
    engine: &mut needle::Engine,
    prompt: &str,
    tree: Option<&Tree>,
) -> Result<Pending, String> {
    let mut plan = resolve(engine.infer(prompt, true)?, tree)?;
    let Pending::Accessibility(action) = &mut plan else {
        return Err("Expected a control.".into());
    };
    action.verify(engine)?;
    Ok(plan)
}

impl Pending {
    fn execute(
        self,
        engine: &mut needle::Engine,
        target: Option<i32>,
    ) -> Result<Vec<String>, String> {
        match self {
            #[cfg(target_os = "macos")]
            Self::Pointer(task) => task.execute(target),
            Self::Plan(plan) => {
                #[cfg(target_os = "macos")]
                let results = plan.execute_for(target)?;
                #[cfg(not(target_os = "macos"))]
                let results = {
                    let _ = target;
                    plan.execute()?;
                    Vec::new()
                };
                engine.context.completed(plan.actions());
                Ok(results)
            }
            #[cfg(target_os = "macos")]
            Self::Accessibility(action) => action.execute(engine).map(|_| Vec::new()),
        }
    }
}

fn interactive() -> Result<(), String> {
    const GUIDE: &str = "Enter an English request or /voice [seconds] to record. /screen analyzes the main display. /region lets you select an area. /image FILE analyzes a file. /visual REQUEST verifies the target with Mirage. /ui REQUEST targets a named control. /ax [PID] or /menus [PID] lists controls. /press ID, /focus ID or /set ID text previews an action. /mouse GESTURE X Y previews pointer input. /context shows recent targets. /reset clears session context. /memory lists saved preferences. /remember NAME VALUE saves one. /forget NAME deletes it. /run reviews and executes the last preview. /cancel discards it. /apps lists installed apps. /quit exits.";
    let mut engine = needle::Engine::load()?;
    let mut pending: Option<Pending> = None;
    let mut snapshot: Option<Tree> = None;
    eprintln!("Sezi • Needle 3\n{GUIDE}");
    while let Some(line) = read_line("sezi> ")? {
        match line.as_str() {
            "" => continue,
            "/help" => eprintln!("{GUIDE}"),
            "/exit" | "/quit" => break,
            _ if matches!(
                line.split_whitespace().next(),
                Some("/memory" | "/remember" | "/forget" | "/forget-all")
            ) =>
            {
                pending = None;
                let parts = line[1..].split_whitespace().collect::<Vec<_>>();
                match memory::Store::local().and_then(|store| store.command(parts[0], &parts[1..]))
                {
                    Ok(entries) => show(&entries)?,
                    Err(error) => eprintln!("Sezi: {error}"),
                }
            }
            #[cfg(target_os = "macos")]
            _ if line.starts_with("/mouse ") => {
                pending = None;
                match ax::pointer::manual(&line) {
                    Ok(plan) => {
                        show(&plan)?;
                        pending = Some(Pending::Pointer(plan));
                    }
                    Err(e) => eprintln!("Sezi: {e}"),
                }
            }
            "/context" => show(engine.context.current())?,
            "/reset" => {
                pending = None;
                snapshot = None;
                engine.context = Default::default();
                eprintln!("Session context cleared.");
            }
            "/apps" => {
                for path in sezi::Apps::discover().paths() {
                    eprintln!("{:?}", path);
                }
            }
            #[cfg(target_os = "macos")]
            _ if matches!(line.split_whitespace().next(), Some("/ax" | "/menus")) => {
                pending = None;
                snapshot = None;
                let (mode, target) = line
                    .split_once(' ')
                    .map_or((line.as_str(), None), |(mode, pid)| {
                        (mode, Some(pid.trim()))
                    });
                match ax::inspect(target, mode == "/menus") {
                    Ok(tree) => {
                        show(&tree)?;
                        snapshot = Some(tree);
                    }
                    Err(e) => eprintln!("Sezi: {e}"),
                }
            }
            #[cfg(target_os = "macos")]
            _ if matches!(
                line.split_whitespace().next(),
                Some("/press" | "/focus" | "/set")
            ) =>
            {
                pending = None;
                let Some(tree) = &snapshot else {
                    eprintln!("Inspect with /ax or /menus first.");
                    continue;
                };
                match tree.prepare(&line) {
                    Ok(action) => {
                        show(&action)?;
                        pending = Some(Pending::Accessibility(action));
                        eprintln!("Preview only. Use /run to confirm.");
                    }
                    Err(e) => eprintln!("Sezi: {e}"),
                }
            }
            #[cfg(target_os = "macos")]
            _ if line.starts_with("/visual ") => {
                pending = None;
                if !io::stdin().is_terminal() {
                    eprintln!("Interactive visual verification requires a terminal.");
                    continue;
                }
                match visual(&mut engine, &line[8..], snapshot.as_ref()) {
                    Ok(plan) => {
                        show(&plan)?;
                        pending = Some(plan);
                        eprintln!("Mirage confirmed the label. Use /run to review.");
                    }
                    Err(e) => eprintln!("Sezi: {e}"),
                }
            }
            "/screen" | "/region" => {
                pending = None;
                if !io::stdin().is_terminal() {
                    eprintln!("Interactive screen capture requires a terminal.");
                    continue;
                }
                match engine.screen(line == "/region") {
                    Ok(result) => show(&result)?,
                    Err(e) => eprintln!("Sezi: {e}"),
                }
            }
            _ if line.starts_with("/image ") => {
                pending = None;
                match engine.image(std::path::Path::new(line[7..].trim())) {
                    Ok(result) => show(&result)?,
                    Err(e) => eprintln!("Sezi: {e}"),
                }
            }
            "/cancel" => {
                pending = None;
                eprintln!("Preview discarded.");
            }
            "/run" => {
                let Some(plan) = pending.take() else {
                    eprintln!("No pending preview.");
                    continue;
                };
                if !io::stdin().is_terminal() || !io::stderr().is_terminal() {
                    eprintln!("Execution requires an interactive terminal.");
                    continue;
                }
                eprintln!(
                    "{}",
                    serde_json::to_string_pretty(&plan).map_err(|e| e.to_string())?
                );
                if read_line("Execute these actions? Type yes to confirm: ")?.as_deref()
                    != Some("yes")
                {
                    eprintln!("Cancelled.");
                    continue;
                }
                #[cfg(target_os = "macos")]
                {
                    snapshot = None;
                }
                match plan.execute(&mut engine, None) {
                    Ok(results) => {
                        for result in results {
                            eprintln!("{result:?}");
                        }
                        eprintln!("Actions completed.");
                    }
                    Err(e) => eprintln!("Sezi: {e}"),
                }
            }
            _ => {
                pending = None;
                match request(&mut engine, &line)
                    .and_then(|intent| resolve(intent, snapshot.as_ref()))
                {
                    Ok(plan) => {
                        show(&plan)?;
                        eprintln!("Preview only. Use /run to confirm.");
                        pending = Some(plan);
                    }
                    Err(e) => eprintln!("Sezi: {e}"),
                }
            }
        }
    }
    Ok(())
}

fn show(value: &impl serde::Serialize) -> Result<(), String> {
    println!(
        "{}",
        serde_json::to_string_pretty(value).map_err(|e| e.to_string())?
    );
    Ok(())
}

fn preview(plan: &Plan, execute: bool) -> Result<(), String> {
    show(plan)?;
    if execute {
        plan.execute()?;
        eprintln!("Actions completed.");
    } else {
        eprintln!("Preview only. No actions executed.");
    }
    Ok(())
}

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("Sezi: {error}");
            ExitCode::FAILURE
        }
    }
}

#[cfg(all(test, target_os = "macos"))]
mod execution_tests {
    use super::*;

    #[test]
    #[ignore = "requires Needle"]
    fn read_only_plan_keeps_previous_targets() {
        let _exclusive = needle::MODEL_TEST.lock().unwrap();
        let mut engine = needle::Engine::load().unwrap();
        engine
            .context
            .completed(&[sezi::Action::SetVolume { percent: 40 }]);
        let plan = Plan::validate(vec![sezi::Action::ListApplications {}]).unwrap();
        Pending::Plan(plan).execute(&mut engine, None).unwrap();
        assert!(engine.context.resolve("Turn it down by 10%").is_ok());
    }
}
