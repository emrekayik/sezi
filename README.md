# Sezi

A local desktop assistant for macOS. Sezi turns English requests into JSON plans.
Run `cargo run -- --apps` to list installed applications. Sezi scans
`/Applications`, `/System/Applications` and `~/Applications` up to two folders deep,
plus Finder. Use the bundle filename without `.app`. Names are case insensitive.
Chrome maps to Google Chrome. Previews can name missing apps. Execution checks
all targets first and rejects missing or ambiguous installations.

## Menu bar app

On macOS with Xcode, Rust and uv installed, choose a code signing identity
once per checkout. Use the 40-character fingerprint of your Apple Development
certificate from the first command. Git stores this choice locally.

```sh
security find-identity -v -p codesigning
git config --local sezi.signingIdentity YOUR_CERTIFICATE_FINGERPRINT
```

Build and open the app with the same identity for subsequent updates.

```sh
./setup-needle.sh --voice --vision
./macos/build.sh
open target/Sezi.app
```

Press **Control–Option–Space** from another app or click the waveform icon and
choose **Open Sezi**. Press the shortcut again to dismiss the focused panel.
The **Shortcut** submenu offers Control–Shift–Space and Off. Sezi remembers
the selection and flags registration conflicts in the menu. The shortcut
registers one combination without monitoring other keystrokes.

The panel
shows the previously active app. Enter an English request and click **Preview**.
Review the target and every action. **Run actions** executes the preview once.
**Discard** clears it. Escape dismisses the panel.

Use **Command** for typed requests and five-second voice commands. The
microphone uses FFmpeg from Homebrew. Needle can open apps, scroll, or
target a named control in the original app without switching tabs. Try
**Click the Save button**, **Focus the Search field** or **Fill the Name
field with Alice**. Use one action per workflow step.

Enable **Verify UI with Mirage** to check visible control labels. This is
off by default. When enabled, Sezi hides the panel for a named control,
checks a crop of that control and repeats the check before execution.
An unsuccessful check blocks the action. Icon-only controls may have no
visible label. Desktop and pointer commands skip this visual check.

### Workflows in the menu app

Join up to eight requests with **then** or line breaks. For example, try
**Open Safari then move the window to the left half then open a new tab**.
Needle plans each step locally. Check the complete preview before running.
The sequence is fixed. Sezi checks the foreground app after a launch and
resolves each named control from the current window as the step begins.
It retries observation up to ten times, never a failed click. With Mirage
enabled, each named control is verified at execution time. The progress
overlay stays hidden during Mirage use to keep it out of screen captures.

**Scroll down until you find the Save button then click the Save button**
checks the current window before each scroll. It scrolls at most eight times,
stops when a matching accessible button or link is under its center point,
and resolves the click separately. A missing, ambiguous or incomplete target
can prevent the click. Search alone never presses the control.

Escape stops the next step or interrupts a cooperative action. Sezi checks
a 60-second budget between steps and observations. An in-flight system
operation may finish later. Stopping does not undo earlier steps. Raw typing
and key presses are unavailable in sequences. Use named controls instead.

| Request | Behavior |
| --- | --- |
| Move the window to the left half | Tile the focused window on its current display. Right also works. |
| Center the window | Keep its size and move it to the center. |
| Maximize the window | Use the visible display area. Apps can enforce their own minimum size. |
| Restore the window | Restore the previous frame of the same window in this session. |
| Go back, Go forward, Reload the page | Send the corresponding shortcut to a focused supported browser. |
| Open a new tab, Next tab, Previous tab | Use browser shortcuts. Tab order depends on browser preferences. |
| Play the third video | Pick by vertical, then horizontal center of visible YouTube watch links, up to tenth. |

Browser shortcuts target Safari, Chrome, Firefox, Edge, Brave or Arc.
The shortcuts do not verify page load. Keep the intended browser focused.

### Hands-free controls

- **Hold to talk** records until release or 12 seconds. The microphone button
  still captures a five-second request.
- **Listen for Hey Sezi** in the waveform menu starts a local FFmpeg stream.
  Grant Microphone access first. The menu shows **Listening**. Say **Hey Sezi**
  alone, wait for the panel, then give a five-second command. This uses
  overlapping Whistle transcripts, including the phonetic spelling “Hey Caesy”.
  Accuracy and resource use depend on audio conditions. Recognition pauses
  during panel use. The stream stays active until switched off or Sezi quits.
  Audio stays in memory. The listener starts off each launch.
- **Spoken feedback** uses the system voice for short status messages. It
  does not read notes, clipboard contents or action arguments aloud.

### Routines, notes and history

In **Memory → Routines**, save a trigger such as **Start work** and steps such
as **Open Safari then move the window to the left half**. Type or speak the
trigger to preview the routine. Matching ignores case and terminal punctuation.
A routine takes priority over a normal request with the same name. No automatic
execution or nested expansion occurs.

Use **Memory → Notes** to save a named note. Type **Recall project** to see
the note named **project**. Notes are data and never become actions. Edit
or delete records from their respective tabs. Both use the local unencrypted
SQLite database. **History** is opt-in and retains up to 50 successful action
types with timestamps in local app preferences. Clear it in the History tab.
Turning history off stops new entries.

### Permissions

Choose **Permissions…** from the waveform menu or select **Permissions** in
the panel. Checking access does not prompt for permissions. **Request** asks
macOS for access. **Settings** opens the corresponding Privacy & Security
pane. If Sezi is missing under Accessibility, add the running app bundle.
Use **Refresh** after making changes or restart Sezi if required.

Accessibility enables pointer and UI control. Screen Recording lets Mirage
inspect screen regions. Microphone access enables voice input. Automation
is listed per target app. Check System Events under Sezi in Settings after
using an action that needs it. These checks apply to the menu app. Terminal
commands may require separate permissions for the terminal.

### Command shortcuts

The **Try** shortcuts fill the input without running anything. Press Return
to preview. Choose **Discard** to edit or **Run actions** to confirm.

Use **Quit Sezi** from the status menu to exit. The bundle includes the
cached engine and installed models. Keep the bundle identifier, signing
identity and install location consistent. Switching from an ad hoc build
may require a fresh grant in Privacy & Security. If the configured identity
is unavailable, the build stops before replacing the existing app.

For a disposable test without a certificate, use
`SEZI_SIGN_IDENTITY=- SEZI_APP_PATH="$PWD/target/adhoc/Sezi.app" ./macos/build.sh`.
Ad hoc builds can lose privacy permissions on every update. A specific
fingerprint in `SEZI_SIGN_IDENTITY` overrides the local Git setting.
Run `target/Sezi.app/Contents/MacOS/Sezi --smoke-test` with Sezi closed to
test shortcut dispatch, the panel and preview without executing the sample actions.
Enable a free shortcut before running this test.

## Try Needle 3

Install Rust with Cargo and [uv](https://docs.astral.sh/uv/). Run these commands
from the project root. Setup needs internet access on the first download.

```sh
./setup-needle.sh
cargo run -- "Please launch Chrome and turn the volume down to 40%" > plan.json
cat plan.json
```

Review every action. Models can omit steps or infer a different intent.
To apply the saved plan on macOS, run the following command.

```sh
cargo run -- --execute --json < plan.json
```

The setup script uses cactus-compute 4.4.0 to fetch the matching Cactus 4.2.2
engine and Needle 3 weights. It links the cached files into `.cactus/` under
the build-time project directory. Only use trusted engine binaries. If you move
the checkout or clear the cache, rerun setup and rebuild.

Rust loads the native [Cactus](https://github.com/cactus-compute/cactus) library
directly. Each invocation starts a fresh session with the [tool definitions](src/tools.json).
Inference runs offline without Python, an API key, microphone access or screen capture.
Sezi rejects negated, ungrounded or suppressed calls flagged by the engine.
Needle 3 handles every English prompt. The optional `--needle` flag remains
available for compatibility. Prompts always produce previews. If inference
fails, Sezi returns an error. Apps must be installed before execution.

## Local screen and image analysis

Install the optional Mirage model with `./setup-needle.sh --vision`. Include
`--voice` in the same command to install Whistle too.

```sh
cargo run -- --screen
cargo run -- --region
cargo run -- --image tests/fixtures/open-safari.png
```

On macOS, `--screen` analyzes the main display once. Use `--region` and drag
over a smaller area for fine text. Escape cancels selection. If capture fails,
check the terminal's Screen Recording permission in System Settings. Sezi
decodes the capture inside a private temporary directory and deletes the
directory before running Mirage. The separate screenshot action still saves
a PNG under Pictures. OCR results can contain private text in terminal logs.

Sezi accepts PNG and JPEG files up to 64 MiB and 8192 pixels per side.
The JSON includes image dimensions, scene attributes, detected objects and
English OCR text. Bounding boxes use Mirage's native coordinates, not screen
pixels. Scores and labels are estimates. Check important details visually.
Image content never becomes a command, even if it says “Open Safari”.

## English voice commands

Install FFmpeg and fetch the optional Whistle weights once. Text commands still
work without either dependency.

```sh
brew install ffmpeg
./setup-needle.sh --voice
cargo run -- --voice
cargo run -- --voice 8
cargo run -- --audio command.wav
```

On macOS, `--voice` captures one English command from the default microphone
through FFmpeg AVFoundation. Speak after the listening message. The default
is five seconds. Choose 1–30 seconds. Allow microphone access for the terminal
if macOS prompts you. Sezi keeps microphone samples in memory and stops
recording after each request. Use `--audio` to skip the microphone.

Use a local WAV file between 0.25 and 30 seconds long. FFmpeg converts the audio
to 16 kHz mono in memory. Whistle transcribes it locally in English and Needle 3
plans the request. Check both the transcript on stderr and the JSON on stdout.
Transcription can change names or numbers. Speech never authorizes execution.

Run `./tests/voice.sh` on macOS with the Samantha voice installed for a synthetic
speech test that checks the resulting plan without opening the microphone.

## Interactive terminal

Run `cargo run -- -i` or `sezi --interactive` after setup. Needle loads once
and resets its context before each request. Enter a prompt such as
`What apps are running?` to preview the JSON plan.

- `/screen` and `/region` capture once. `/image FILE` analyzes an existing image.
  Each clears the pending plan. No visual result can be executed with `/run`.
- `/voice` records five seconds. Use `/voice 8` for eight seconds.
- `/run` shows the last plan again. Type `yes` to execute it once.
- `/cancel` clears the preview. A new request also clears it, even on failure.
- `/apps` lists installed bundles. `/help` shows commands. `/quit` exits.

Piped input supports previews only. Interactive execution requires a terminal
for both stdin and stderr.

## Desktop actions

| English prompt | Execution behavior |
| --- | --- |
| Open Figma | Launch the resolved local app |
| Close Spotify | Request a normal quit without forcing it |
| What apps are running? | Print running graphical apps |
| Set volume to 40% | Set output volume between 0 and 100 |
| Mute my Mac / Unmute my Mac | Toggle output muting as requested |
| Open youtube.com | Open an HTTP or HTTPS website in the default browser |
| Search for Rust tutorials | Send the query to DuckDuckGo through the default browser |
| Take a screenshot | Save the main screen to a new private folder under ~/Pictures |
| Type hello world | Send single-line text to the focused control |
| Press command space | Send a supported keyboard shortcut |
| What am I looking at? | Print the frontmost app and window title |
| What's on my clipboard? | Print clipboard text locally |

Keyboard input waits three seconds for you to focus the target, except Command-Space.
Check the target carefully. Return can submit forms and pasting can expose clipboard data.
Supported keys are Command-Space, Command-A/C/V, Escape, Tab, Space and Return.
Some terminal apps are blocked. System Events may ask for Accessibility and Automation
permissions. Screenshots may require Screen Recording access. Results appear on stderr
and are never sent back to Needle. Avoid sharing terminal logs containing private data.
The model tool `close_application` is saved as `quit_application`.

## Review a saved plan

JSON input works without model setup. Preview the sample plan with this command.

```sh
cargo run -- --json < examples/plan.json
```

Outside interactive mode, only `--execute --json` applies actions.
JSON goes to stdout and status messages go to stderr. All input paths share
the same application list, volume limits and maximum of eight actions.
JSON input is limited to 64 KiB. Sezi validates the entire plan before execution.
If a macOS action fails, earlier actions remain in effect and later actions stop.

## Verify

```sh
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
# Include real model inference after ./setup-needle.sh --vision
cargo test --locked -- --include-ignored
```

Tests preview plans without changing desktop settings.

## macOS Accessibility

Run `cargo run -- --ax-status` to check permission without prompting. If
`trusted` is false, enable the app hosting Sezi in System Settings → Privacy &
Security → Accessibility. Restart that app and check again.

```sh
cargo run -- --ax
cargo run -- --ax "$(pgrep -x Finder)"
cargo run -- --menus "$(pgrep -x Finder)"
```

These native commands work without the models. By default Sezi inspects the
frontmost application, often your terminal. Specify a running app's PID to
inspect its focused window or menu bar without switching apps. Some apps expose
only part of their interface. Scans stop at 300 elements or after a four-second
budget between elements. Check `truncated` for incomplete results.
Each entry includes its parent ID, role, label and available state. Sezi skips
secure text fields and never requests field values. Window titles and labels
may still contain private information.

### Interact with a control

Start `cargo run -- -i`. Use `/ax PID` for a window or `/menus PID` for
its menu bar. Omit the PID for the frontmost app. Find a PID in Activity
Monitor or with `pgrep -x Finder`. Choose an ID from the latest inspection.

| Example | Preview |
| --- | --- |
| `/press 12` | Perform the control's native AXPress action |
| `/focus 7` | Set keyboard focus on a focusable control |
| `/set 7 Hello world` | Replace the entire contents of a writable text control |

Use the actual ID shown in your session. Review the target and text, then
enter `/run` and type `yes` to apply the operation once. Use `/cancel` to
discard the preview. Inspect again after execution. These actions require
live Accessibility references and cannot be replayed from JSON or OCR.
Sezi checks the app, window or menu, control identity, label, state and
supported operation before executing. Avoid entering secrets because previews
show replacement text in the terminal.

### Natural language controls

In interactive mode, inspect the target with `/ax PID` or `/menus PID`, then
ask for one control by its accessible label. With no snapshot, Sezi checks
the focused window of the frontmost app, which may be your terminal.

```text
Click the Save button
/ui Focus the Search field
/ui Fill the Name field with Alice
```

The default Needle tools include clicks, field focus and field replacement for typed and spoken commands.
Use `/ui` for the dedicated click, focus and field replacement tools.
Only a single enabled match in a complete scan can become a preview.
If labels are missing or ambiguous, inspect again and choose a numeric ID.
Use `/run` and confirm with `yes` after checking the application and target.
For a one-shot preview, use `sezi --ui "Click the Save button"`.
Interface commands cannot be saved as executable JSON.

### Verify a named control with Mirage

Use `./setup-needle.sh --vision` and grant both Accessibility and Screen
Recording to the host. Keep the target visible. In `sezi -i`, inspect with
`/ax PID` first, replacing PID with the app's process ID. Then enter

```text
/visual Click the Save button
```

Needle extracts one request. Sezi resolves the label against the selected
Accessibility snapshot and captures only the rectangle reported for that
control. Mirage must read the same label in the crop. The preview includes
`mirage_verified_bounds` in macOS screen points. Use `/run` and confirm to
repeat the visual check and act on the retained Accessibility element.
Moving the control or covering its label can prevent execution.
OCR never supplies an action or a click coordinate.

For a preview outside interactive mode, run
`sezi --visual "Click the Save button" PID`. Omit PID for the frontmost app.
Ordinary clicks and `/ui` do not capture the screen. Use them for controls
whose labels are not visible inside their bounds, such as an empty text field
with a separate label.

## Local preferences

The Preferences tab stores the app aliases and preferred volume you explicitly save.
The CLI and menu app share a local SQLite file at
`~/Library/Application Support/Sezi/memory.sqlite3`. It is unencrypted
and created with owner-only permissions. Do not store secrets here.
Use a single alias of up to 32 English letters, digits or hyphens.
The reserved name `volume` accepts a whole number from 0 to 100.

```sh
cargo run -- --remember browser Safari
cargo run -- --remember volume 40
cargo run -- --memory
cargo run -- "Open my browser"
cargo run -- "Restore my volume"
cargo run -- --forget browser
```

Interactive equivalents are `/remember editor Visual Studio Code`, `/memory`,
`/forget editor` and `/forget-all`. Use `--forget-all` outside interactive mode
to delete all preferences. Saving the same name updates it. Commands like
“Close my editor” resolve the preference before Needle inference. Sezi rejects
a different target or extra actions and still requires review for execution.
The database stores explicit entries, including the full steps of saved routines.
It does not automatically archive commands, audio, screenshots or clipboard data.

### Follow-up commands

The interactive terminal and the menu app each keep their own ten-minute
context in RAM. After a successful plan, Sezi retains only the last application
name and explicit volume in that plan. Other successful actions clear previous
targets. Previews never update them.

- After running “Open Safari”, preview “Close it” or “Open it again”.
- After running “Set volume to 40 percent”, preview “Turn it down by 10%”
  to request 30 percent. Changes use percentage points relative to the last
  value Sezi set. They do not read the current system volume.
- Use `/context` to inspect the session and `/reset` to clear context,
  UI selection and pending actions. Saved preferences survive a reset.

These references also work with English voice input. A new one-shot CLI
process has no session context. Every follow-up still needs its own approval.

Open **Memory** in the menu panel to view session targets, reset context,
or add, change and delete preferences. Use the refresh button to pick up CLI
changes while that tab is open. The app reads saved values again on each
request. Changing tabs discards any pending preview.

## Mouse control on macOS

From the target app, open Sezi and preview **Scroll down** or **Scroll up**.
Run actions restores the original application. Sezi checks Accessibility
permission, the foreground PID and the window under the event before posting
a Core Graphics scroll near the center. The terminal gives you three seconds
after confirmation to switch to the target window.

For precise gestures in interactive mode, use `/mouse move 400 300`,
`/mouse hover 400 300`, `/mouse click 400 300`, `/mouse right_click 400 300`,
`/mouse double_click 400 300` or `/mouse drag 100 200 300 400`.
Coordinates are global macOS screen points. Drag endpoints must be inside
the same focused window. Review coordinates carefully before `/run`.
Press Escape during a menu app pointer action to cancel. In the terminal,
hold Escape to interrupt scrolling or dragging. Stopping a drag releases
the button at its current position. Pointer actions run one at a time.

### YouTube

From any app, press Control–Option–Space and enter or say **Open YouTube,
search for Rust tutorials and play a random video** in **Command**. Check the
query and the three steps, then choose **Run actions** once. This sends the
query to YouTube in the default browser. Previewing stays local.

Sezi checks that the results URL contains the requested query before choosing one random
visible watch link on that results page. YouTube may include recommendations.
If a consent page blocks the results or the browser hides the URL, Sezi
stops without clicking. Press Escape to interrupt the workflow. An already
opened tab stays open.

To work on the current page instead, open YouTube with the page visible at the center of the
window. Press Control–Option–Space, use **Command**, then review the preview
before choosing **Run actions**. Try typing or speaking either request.

- **Play a random video on YouTube** chooses one distinct visible watch link,
  excluding the current video. Sezi checks the link again before clicking
  once and checks the resulting URL. Browser settings may prevent playback.
- **Scroll down until you find a video about Rust** checks accessible titles
  for the topic and returns a title and link without clicking. Discovery
  has a 30-second budget and stops after at most eight downward scrolls.

The browser must expose the page and link URLs through Accessibility.
Sezi scans up to 1,500 nodes per view and skips Shorts, redirects and
covered links. A missing accessible title can prevent a match. Sezi stops
if it detects a page or window change.
