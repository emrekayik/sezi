mod needle;
use sezi::Plan;
use std::{
    env,
    io::{self, Read},
    process::ExitCode,
};

const HELP: &str = r#"Sezi • Local desktop assistant

  sezi "Please launch Chrome and turn the volume down to 40%"
  sezi --apps
  sezi [--execute] --json < plan.json

Preview by default. Use --execute to run a reviewed plan on macOS.
Needle 3 previews all prompts. The --needle flag is optional. Run ./setup-needle.sh once before use.
Use --apps to list installed applications."#;

fn run() -> Result<(), String> {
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
    if input == "--apps" && !execute && args.peek().is_none() {
        for path in sezi::Apps::discover().paths() {
            println!("{}", path.display());
        }
        return Ok(());
    }
    if input != "--json" {
        if execute {
            return Err(
                "Review the Needle preview first. Use --execute --json with the saved plan.".into(),
            );
        }
        let prompt = if input == "--needle" {
            args.next().ok_or("Missing English prompt.")?
        } else if input.starts_with('-') {
            return Err(format!("Unknown option {input}. See sezi --help."));
        } else {
            input
        };
        if args.next().is_some() {
            return Err("Quote the entire prompt.".into());
        }
        return preview(needle::plan(&prompt)?, false);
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
    preview(Plan::from_json(&raw)?, execute)
}

fn preview(plan: Plan, execute: bool) -> Result<(), String> {
    println!(
        "{}",
        serde_json::to_string_pretty(&plan).map_err(|e| e.to_string())?
    );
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
