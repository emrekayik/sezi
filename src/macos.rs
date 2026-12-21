use crate::{Action, Apps, Key};
use std::{
    process::Command,
    time::{Duration, SystemTime, UNIX_EPOCH},
};
use url::Url;

fn run(program: &str, args: &[&str]) -> Result<String, String> {
    let output = Command::new(program)
        .args(args)
        .output()
        .map_err(|e| e.to_string())?;
    if !output.status.success() {
        let message = String::from_utf8_lossy(&output.stderr);
        return Err(format!(
            "{program} exited with {}. {}",
            output.status,
            message.trim()
        ));
    }
    Ok(String::from_utf8_lossy(&output.stdout).into_owned())
}

// Script source is fixed. Application paths and text are passed as data.
fn javascript(source: &str, args: &[&str]) -> Result<String, String> {
    let mut options = vec!["-l", "JavaScript", "-e", source, "--"];
    options.extend_from_slice(args);
    run("/usr/bin/osascript", &options)
}

fn screenshot() -> Result<String, String> {
    use std::os::unix::fs::DirBuilderExt;
    let stamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(|e| e.to_string())?
        .as_nanos();
    let dir = std::env::home_dir()
        .ok_or("No home directory.")?
        .join("Pictures")
        .join(format!("Sezi-{stamp}"));
    std::fs::DirBuilder::new()
        .mode(0o700)
        .create(&dir)
        .map_err(|e| e.to_string())?;
    let path = dir.join("screen.png");
    run(
        "/usr/sbin/screencapture",
        &["-x", "-m", path.to_str().ok_or("Invalid screenshot path.")?],
    )?;
    Ok(path.display().to_string())
}

fn keyboard(kind: &str, value: &str) -> Result<String, String> {
    eprintln!("Switch to the intended field now. Sending keyboard input in 3 seconds.");
    std::thread::sleep(Duration::from_secs(3));
    javascript(include_str!("keyboard.js"), &[kind, value])
}

pub fn execute_one(action: &Action, apps: &Apps) -> Result<(), String> {
    use Action::*;
    let path = |name: &str| {
        apps.resolve(name)?
            .to_str()
            .ok_or_else(|| String::from("Invalid application path."))
    };
    let result = match action {
        OpenApplication { name } => run("/usr/bin/open", &[path(name)?]),
        QuitApplication { name } => javascript(
            r#"
            ObjC.import('AppKit')
            function run(args) {
                const target = ObjC.unwrap($.NSURL.fileURLWithPath(args[0]).URLByResolvingSymlinksInPath.path)
                const app = ObjC.unwrap($.NSWorkspace.sharedWorkspace.runningApplications)
                    .find(a => a.bundleURL && ObjC.unwrap(a.bundleURL.URLByResolvingSymlinksInPath.path) === target)
                if (!app) throw Error('Application is not running.')
                if (!app.terminate) throw Error('Quit request rejected.')
                return 'Quit requested.'
            }"#,
            &[path(name)?],
        ),
        ListApplications {} => javascript(
            r#"
            ObjC.import('AppKit')
            ObjC.unwrap($.NSWorkspace.sharedWorkspace.runningApplications)
                .filter(a => Number(a.activationPolicy) === 0)
                .map(a => ObjC.unwrap(a.localizedName)).sort().join(', ')"#,
            &[],
        ),
        GetActiveWindow {} => javascript(
            r#"
            const app = Application('System Events').applicationProcesses.whose({frontmost:true})()[0]
            const windows = app.windows()
            app.name() + (windows.length ? ' — ' + windows[0].name() : '')"#,
            &[],
        ),
        SetVolume { percent } => run(
            "/usr/bin/osascript",
            &["-e", &format!("set volume output volume {percent}")],
        ),
        MuteVolume {} => run(
            "/usr/bin/osascript",
            &["-e", "set volume with output muted"],
        ),
        UnmuteVolume {} => run(
            "/usr/bin/osascript",
            &["-e", "set volume without output muted"],
        ),
        OpenUrl { url } => run("/usr/bin/open", &[url]),
        SearchWeb { query } => {
            let search = Url::parse_with_params("https://duckduckgo.com/", [("q", query)])
                .map_err(|e| e.to_string())?;
            run("/usr/bin/open", &[search.as_str()])
        }
        TakeScreenshot {} => screenshot(),
        GetClipboard {} => run("/usr/bin/pbpaste", &[]),
        TypeText { text } => keyboard("text", text),
        PressKey {
            key: Key::Spotlight,
        } => javascript(include_str!("keyboard.js"), &["key", "command space"]),
        PressKey { key } => keyboard("key", serde_json::to_value(key).unwrap().as_str().unwrap()),
    }?;
    // Escape control characters before displaying untrusted window or clipboard text.
    if !result.is_empty() || matches!(action, GetClipboard {}) {
        eprintln!(
            "Result: {}",
            serde_json::to_string(&result).map_err(|e| e.to_string())?
        );
    }
    Ok(())
}
