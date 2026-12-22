# Sezi

**A macOS menu bar assistant that turns English requests into actions you can review.**

Press **⌃⌥Space** in the app you want to control. Type or say *“Open Safari then move the window to the left half.”* Sezi shows the steps in order. Choose **Run actions** to apply them once, or **Discard** to edit your request.

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/screenshots/command-dark.png">
    <img src="docs/screenshots/command-light.png" width="584" alt="Sezi’s Command panel with a request to open Safari and move its window to the left half of the screen">
  </picture>
</p>

Sezi runs speech recognition, command planning, and visual checks on your Mac. After the initial model download, inference works offline without an API key. Actions such as web searches still use the network.

[Quick start](#quick-start) · [Menu bar app](#menu-bar-app) · [Workflows](#workflows) · [MCP tools](#mcp-tools) · [Voice](#voice) · [Memory](#memory) · [CLI reference](#cli-reference) · [Development](#development)

## Quick start

**Community build for Apple silicon (macOS 14 or later).** This app is ad hoc signed and **not notarized by Apple**. The Sparkle update signature verifies updates independently of Apple. You may need to grant permissions again after updates.

1. Download [Sezi-1.0.0-arm64.dmg](https://github.com/emrekayik/sezi/releases/download/v1.0.0/Sezi-1.0.0-arm64.dmg) and [SHA256SUMS](https://github.com/emrekayik/sezi/releases/download/v1.0.0/SHA256SUMS) into the same folder. To check the image, run `shasum -a 256 Sezi-1.0.0-arm64.dmg` there and compare the result with its entry in SHA256SUMS. Stop if they differ.
2. Quit any previous copy. Open the DMG, drag **Sezi** into **Applications**, eject the image and launch Sezi from Applications.
3. If macOS cannot verify the developer and you trust the download, use **System Settings → Privacy & Security → Open Anyway** after the first launch attempt. [Apple explains the warning](https://support.apple.com/en-us/102445). Do not override a malware or damage warning.

### Build from source

For development, install a Rust toolchain with Cargo and support for the 2024 edition, and [uv](https://docs.astral.sh/uv/). The menu bar app also requires Xcode. Run the commands below from the repository root after cloning.

```sh
git clone https://github.com/emrekayik/sezi.git
cd sezi
./setup-needle.sh
cargo run --locked -- "Open Safari and set the volume to 40 percent"
```

This prints a preview. Sezi leaves Safari and the system volume unchanged.

```json
{
  "tool_calls": [
    { "name": "open_application", "arguments": { "name": "Safari" } },
    { "name": "set_volume", "arguments": { "percent": 40 } }
  ]
}
```

To try the same preview before downloading models, use the [sample plan](examples/plan.json).

```sh
cargo run --locked -- --json < examples/plan.json
```

### Choose your models

| Component | Purpose | Setup |
| --- | --- | --- |
| Needle 3 | Plan desktop actions and identify named controls | Included in `./setup-needle.sh` |
| Whistle | Transcribe English voice commands and WAV files | Add `--voice` and install FFmpeg |
| Mirage | Read text in images and verify visible control labels | Add `--vision` |

For all three models, run the following before building the app.

```sh
brew install ffmpeg
./setup-needle.sh --voice --vision
```

The [setup script](setup-needle.sh) uses `cactus-compute==4.4.0` to fetch the native [Cactus](https://github.com/cactus-compute/cactus) engine and weights. It links cached assets into `.cactus/`. Rust loads the engine directly at runtime. Rerun setup and rebuild if you move the checkout or clear the cache.

## Menu bar app

### Build and launch

For regular use, sign each build with the same Apple Development identity. List the available identities and copy the 40-character fingerprint of the certificate you want to use.

```sh
security find-identity -v -p codesigning
```

Replace `YOUR_CERTIFICATE_FINGERPRINT` below. Git saves the selection in this checkout’s local configuration.

```sh
git config --local sezi.signingIdentity YOUR_CERTIFICATE_FINGERPRINT
./macos/build.sh
open target/Sezi.app
```

<details>
<summary>Build without a certificate or change the output path</summary>

For a temporary ad hoc build, run the following.

```sh
SEZI_SIGN_IDENTITY=- SEZI_APP_PATH="$PWD/target/adhoc/Sezi.app" ./macos/build.sh
open target/adhoc/Sezi.app
```

macOS may ask you to grant permissions again after an ad hoc update. For signed updates, keep the signing identity, bundle identifier, and installation path consistent. Quit Sezi before replacing the running bundle.

`SEZI_SIGN_IDENTITY` overrides the local Git setting. The [build script](macos/build.sh) stops if the configured identity is unavailable. Set `SEZI_APP_PATH` to stage a separate build.

</details>

### First launch and settings

Sezi walks you through local models and macOS permissions on first launch. Choose **Try a command** to fill in a sample request. You can preview it without granting access. **Skip setup** opens the command panel directly.

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/screenshots/welcome-dark.png">
    <img src="docs/screenshots/welcome-light.png" width="584" alt="Welcome guide explaining how to open Sezi, choose permissions and review actions">
  </picture>
</p>

Open **Settings → General** to change the shortcut, launch Sezi at login, manage history recording, or reopen the welcome guide. If macOS asks for approval, follow the link to Login Items.

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/screenshots/settings-dark.png">
    <img src="docs/screenshots/settings-light.png" width="584" alt="General settings for the keyboard shortcut, login and history">
  </picture>
</p>

**Settings → Models** lists the built-in models. Needle 3 always ships with the app. If Whistle or Mirage is missing, choose **Download** to fetch it from Cactus on Hugging Face. Voice input also requires FFmpeg. Sezi verifies each download against the size and SHA-256 digest in the [model catalog](macos/models.json) before storing it in `~/Library/Application Support/Sezi/Models/`. You can remove downloaded models here. Quit Sezi to release any copy already loaded in memory.

By default, the build includes any optional models present in `.cactus/`. Run `SEZI_BUNDLE_OPTIONAL=0 ./macos/build.sh` to build a smaller app with on-demand downloads. CLI commands still use the local setup script.

### Updates

Choose **Check for Updates…** from the waveform menu for a manual check. In **Settings → General**, enable daily checks and optionally automatic installation. Both options start off. Checks contact GitHub. The signed update feed becomes available after the first stable GitHub release includes an appcast. Earlier versions without Sparkle need a manual upgrade.

The build fetches Sparkle on first use. Maintainers can follow the [distribution guide](docs/distribution.md) to verify local DMGs, notarize distribution builds, and create a GitHub release draft.

### Run a command

1. Bring the target window to the front. Press **Control–Option–Space** or choose **Open Sezi…** from the waveform menu.
2. Check the app name in the panel. Enter a request in **Command** or choose a **Try** example to fill the input.
3. Press **Return** to preview. Check every target, argument, and step. The model can omit a step or misinterpret a name or number.
4. Choose **Run actions** or **Discard**. A preview can run only once and expires after two minutes. For sensitive actions such as quitting apps, reading the clipboard, interacting with controls, or entering text, review the additional prompt and choose **Run once** or **Cancel**.

Use **Settings → Privacy → Add app** to block commands started from a particular application. Sezi matches the original app’s bundle identifier. This does not prevent a command started elsewhere from opening that app. The rule and confirmation dialog apply to the menu bar app only. They do not turn off wake listening or change macOS permissions.

Press **Escape** to dismiss the panel. The waveform menu also lets you switch to **Control–Shift–Space**, disable the shortcut, view resource usage, or quit Sezi.

### Permissions

Open **Permissions** in the panel or choose **Permissions…** from the waveform menu. Use **Request** to ask for access, **Settings** to open the relevant macOS pane, and **Refresh** to check again.

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/screenshots/permissions-dark.png">
    <img src="docs/screenshots/permissions-light.png" width="584" alt="Permissions panel showing access status and controls for Accessibility, Screen Recording, Microphone, and Automation">
  </picture>
</p>

| Permission | When to grant it |
| --- | --- |
| Accessibility | To inspect controls, click, scroll, position windows, or navigate a browser |
| Screen Recording | To capture the screen or verify a label with Mirage |
| Microphone | To record commands or listen for the wake phrase |
| Automation | When a command needs System Events or another target app. macOS manages these grants per app. |

If Sezi is missing from **System Settings → Privacy & Security → Accessibility**, add the bundle you actually launched. Restart it if the status stays unchanged. Your terminal may need separate permissions for CLI operations.

## Workflows

In the menu app, separate steps with **then** or a line break. You can combine up to eight steps. Use one action per step.

| Try saying or typing | What Sezi does |
| --- | --- |
| `Open Safari then move the window to the left half` | Waits for Safari to become active and tiles its window on the current display. |
| `Focus the Search field` | Finds a uniquely labelled, focusable control in the target window. |
| `Fill the Name field with Alice` | Replaces the contents of the matching editable field. |
| `Scroll down until you find the Save button then click the Save button` | Checks visibility before each scroll and resolves the click separately. |
| `Open a new tab then switch to the previous tab` | Sends the reviewed shortcuts to the focused browser. |
| `Open YouTube, search for Rust tutorials and play a random video` | Opens the search in the default browser, verifies the query, and selects a visible watch link. |

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/screenshots/workflow-dark.png">
    <img src="docs/screenshots/workflow-light.png" width="584" alt="Reviewing three steps before Sezi opens YouTube, searches for Rust tutorials, and plays a random result">
  </picture>
</p>

**What happens during a run**

- Sezi follows the approved sequence. Each named control lookup stays in the window where that step began. Sezi checks up to ten times for a missing or disabled target. An ambiguous match, incomplete scan, or change of target window stops the lookup immediately.
- After opening an app, Sezi waits for its bundle to come to the foreground. After focusing a field, it checks focus without reading the contents. Window layouts must match the requested position and size within two points. A successful button press means macOS accepted it. Sezi does not infer that a save, upload, or other task finished.
- Only observations repeat. If a step fails, inspect the current state before previewing the remaining steps. Sezi never automatically resends a click or field edit.
- A search for a button or link can scroll down up to eight times. Finding a control alone does not press it. Missing labels, ambiguous matches, and incomplete scans can block actions.
- The floating panel shows the current phase (Finding, Waiting, Running, or Checking), step number, and elapsed time. Press **Escape** to stop between steps or interrupt an action that supports cancellation. Sezi checks a 60-second budget between steps and observations. A system operation already in progress may finish later.
- Earlier changes remain in effect if a later step fails. Raw typing and keyboard shortcuts such as `Press Return` are excluded from multi-step workflows. Use a named control instead.

### Visual verification

Enable **Verify UI with Mirage** to check the visible label of a named control. For a single control, Sezi hides the panel, captures the control’s bounds, and checks the label before preview and again before execution. During workflows, Sezi checks that the control or a child owns its center point before and after recognizing the label. It can make up to three observations while a label renders or an obstruction clears. A moved target or a lost foreground app stops execution. The progress overlay stays hidden while Mirage verification is enabled.

A failed check stops the action. Icon-only buttons and fields with labels outside their bounds may fail verification. OCR output never supplies an instruction or click coordinate. Desktop and pointer commands skip this check.

### Windows and browsers

| Task | Example commands |
| --- | --- |
| Position the focused window | `Move the window to the right half` · `Center the window` · `Maximize the window` |
| Restore the last frame of the same window | `Restore the window` |
| Navigate a page | `Go back` · `Go forward` · `Reload the page` |
| Switch tabs | `Open a new tab` · `Next tab` · `Previous tab` |
| Choose a YouTube video | `Play the third video` · `Play a random video on YouTube` |
| Find a video without clicking | `Scroll down until you find a video about Rust` |

Browser shortcuts support Safari, Chrome, Firefox, Edge, Brave, and Arc. Keep the intended browser focused. Sezi sends the shortcut without waiting for a page load. Window sizes and tab order depend on the app.

<details>
<summary>How YouTube selection works</summary>

Keep the page visible at the center of the browser window. The browser must expose page and link URLs through Accessibility. Sezi scans up to 1,500 nodes per view for distinct, visible YouTube watch links. It skips Shorts, redirects, covered links, and the current video.

Numbered selection supports the first through tenth videos, ordered by vertical and then horizontal link center. Search results may include recommendations. Topic discovery checks accessible titles for up to 30 seconds or eight scrolls and returns a title and link.

Before clicking, Sezi checks the page and link again. It clicks once and checks the resulting URL. Consent screens, missing URLs, or a changed target can stop the action. Browser settings may prevent playback even after navigation succeeds.

</details>

### Daily routine reviews

In **Memory → Routines**, click the clock beside a saved routine and set a local time. When a review is due, the menu bar icon changes to a clock. Choose **Routine reviews** and select a name to put the trigger in Command, then choose **Preview**. You can also dismiss all pending reminders or remove a schedule using the same clock.

Sezi checks every 15 seconds while running and queues at most one reminder per routine per local day. If the Mac is asleep at the scheduled time, Sezi checks again when it wakes that day. Scheduling never launches a server or runs an action.

## MCP tools

The menu bar app can call local [MCP stdio servers](https://modelcontextprotocol.io/specification/2025-11-25/basic/transports). Each preset maps an alias to one executable, a fixed argument list, a tool name, and a JSON input object. Remote HTTP servers are outside this version’s scope.

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/screenshots/tools-dark.png">
    <img src="docs/screenshots/tools-light.png" width="584" alt="Settings showing the local word-count tool and its Inspect, Use, edit and remove controls">
  </picture>
</p>

### Try the bundled example

1. Open **Settings → Tools → Load example**. The [word counter](examples/word_count.py) uses Python 3 at `/usr/bin/python3`.
2. Review the preset and save it as `words`. Saving does not launch the program.
3. Choose **Inspect**, then **Preview**. Check the executable and arguments. Choose **Run actions → Run once** to start the server and list the available tools and input schemas.
4. Enter `Use tool words` in Command. Preview and approve the call. The example counts the words in `Hello from Sezi` and returns `Words: 3`.

To combine a tool with desktop actions, save a routine such as `Use tool words then wait 2 seconds then open Safari`. Each wait takes 1–15 whole seconds. Combined waits can total up to 30 seconds within the workflow budget. Escape interrupts a wait.

### Connect a server

Choose **Settings → Tools → Add tool**. Use an absolute executable path and a JSON array of strings for the arguments, for example `["/absolute/path/to/server.py"]` for a Python interpreter. Leave the tool name blank and input set to `{}` for discovery. Run `Inspect tool ALIAS`, then edit the preset to enter the exact tool name and its JSON input. The server validates the input against its schema.

Only configure programs you trust. Both discovery and invocation run a local process with your account’s permissions. The server may use the network or make changes. Presets are stored in plain text in app preferences and appear in previews. Keep passwords and tokens out of arguments and inputs.

Sezi opens a fresh connection for each approved step, checks that the requested name appears exactly once in the [tool list](https://modelcontextprotocol.io/specification/2025-11-25/server/tools), and displays returned text as data. Results never supply new workflow steps. Each connection has a 15-second deadline, a 1 MiB response budget and an eight-page discovery limit. A failed call stops the workflow. Check for side effects before trying again.

## Voice

Install Whistle and FFmpeg, then grant microphone access. Use the panel or waveform menu to choose how to speak.

| Control | Behavior |
| --- | --- |
| Microphone button | Records a five-second English request. |
| **Hold to talk** | Records until you release the control or 12 seconds elapse. |
| **Listen for Hey Sezi** | Say *“Hey Sezi”* on its own. Wait for the panel, then speak your command within five seconds. |
| **Spoken feedback** | Uses the system voice for short status messages. It does not read action arguments, notes, or clipboard contents aloud. |

In **Settings → Voice**, choose **Brief**, **Detailed**, or **Errors only**. Detailed feedback adds the action count and flags plans requiring extra confirmation. Adjust speech speed from 70% to 130% and choose **Test voice** to hear a sample.

Wake listening starts **off** each time Sezi launches. Enabling it starts a continuous local FFmpeg stream and displays **Listening** in the menu bar. Recognition pauses during panel use, but the microphone stream remains active until you disable it or quit Sezi. Audio stays in memory.

Whistle checks overlapping transcripts for the wake phrase, including the phonetic spelling *“Hey Caesy.”* Background noise and pronunciation can affect recognition. Voice commands still require review.

## Memory

Open **Memory** to manage what Sezi keeps on your Mac.

| Tab | Example | What persists |
| --- | --- | --- |
| **Preferences** | Save `browser` → `Safari`, then ask `Open my browser`. | App aliases and a preferred volume |
| **Routines** | Save `start work` → `Open Safari then open a new tab`. | Trigger phrases and the full steps you enter |
| **Notes** | Save a note named `project`, then ask `Recall project`. | Named text, displayed as data and never executed |
| **Private** | Choose **Open private notes** and save a name and text. | Encrypted notes with a local Keychain key |
| **Search** | Search for `Safari` across names and content. | No saved queries |
| **History** | Enable **Remember completed actions**. | Up to 50 successful entries containing timestamps and action types |

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/screenshots/routines-dark.png">
    <img src="docs/screenshots/routines-light.png" width="584" alt="The Routines tab in Memory with example commands saved under music, reading mode, and start work">
  </picture>
</p>

Routine triggers ignore case and final punctuation. An exact match takes priority over a regular request. Sezi expands the routine once and presents it for review. History is optional. Disabling it stops new entries. Use **Clear history** to remove existing entries.

**Search** ranks exact names first, followed by prefixes and text matches. Enable **Related results** to include similar English text when the local macOS sentence model is available. Selecting a match opens its editor. Search excludes private notes and history.

**Private notes** are stored separately in `~/Library/Application Support/Sezi/PrivateNotes.sealed`. Sezi encrypts names and text with CryptoKit AES-GCM and stores the key in the local Keychain. Keep the key and file together when planning backups. Losing the key makes these notes unreadable. Opening this tab does not require a separate Sezi password. Save changes before switching tabs or leaving the app. Sezi hides private notes and discards unsaved edits when you leave. Private notes are unavailable to commands, recall, history, and spoken feedback.

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/screenshots/private-dark.png">
    <img src="docs/screenshots/private-light.png" width="584" alt="Private notes before opening the encrypted local store">
  </picture>
</p>

**Session context** tracks the last successful app and volume commands independently. Each expires ten minutes after its own update. After opening Safari, try `Close it`. After setting the volume to 40%, try `Turn it down by 10%` to request 30%. Relative changes use the last value Sezi set, which can differ from the current system volume. The menu app and interactive CLI have separate sessions. Each one-shot CLI invocation starts fresh.

> [!IMPORTANT]
> Preferences, routines, and standard notes share an unencrypted SQLite database at `~/Library/Application Support/Sezi/memory.sqlite3`. Avoid saving secrets. History lives in local app preferences. Previews, screenshots, window titles, clipboard results, and OCR output can also expose private information.

## CLI reference

Run `cargo run --locked -- --help` for all entry points. The examples below use Cargo so you can run them directly from the checkout.

### Preview and execute

```sh
cargo run --locked -- --apps
cargo run --locked -- "Open Safari and set the volume to 40 percent" > plan.json
cargo run --locked -- --json < plan.json
```

Inspect the plan before executing it. **The following command applies the saved actions to your Mac.**

```sh
cargo run --locked -- --execute --json < plan.json
```

English requests use Needle 3 by default. The optional `--needle` flag remains available for compatibility. Sezi rejects calls flagged as negated, ungrounded, or suppressed. Saved JSON plans can be validated without model setup. The input limit is 64 KiB. A desktop plan can contain up to eight actions.

One-shot execution requires `--execute --json`. JSON goes to standard output and status messages go to standard error. Named control previews depend on live Accessibility references and cannot be replayed from JSON.

<details>
<summary>Desktop commands and keyboard limits</summary>

| Request | Effect after confirmation |
| --- | --- |
| `Open Figma` · `Close Spotify` | Launch an installed bundle or request a normal quit. |
| `What apps are running?` | List running graphical applications. |
| `What am I looking at?` | Show the frontmost app and window title. |
| `Set volume to 40%` · `Mute my Mac` · `Unmute my Mac` | Adjust output volume within 0–100 or change the mute state. |
| `Open youtube.com` | Open an HTTP or HTTPS URL in the default browser. |
| `Search for Rust tutorials` | Send the query to DuckDuckGo through the default browser. |
| `Take a screenshot` | Save a PNG of the main screen in a new folder under `~/Pictures`. |
| `What's on my clipboard?` | Display the current clipboard text locally. |
| `Type hello world` · `Press command space` | Send single-line text or a supported shortcut. |

Sezi looks for installed bundles under `/Applications`, `/System/Applications`, and `~/Applications`, up to two folders deep, plus Finder. Use the bundle filename without `.app`. Names are case-insensitive, and `Chrome` resolves to Google Chrome. A preview can name a missing app. Execution rejects missing or ambiguous installations. The model’s `close_application` call is serialized as `quit_application`.

Keyboard input allows three seconds to focus the target, except for Command–Space. Supported keys include Command–Space, Command–A/C/V, Escape, Tab, Space, and Return. Some terminal apps are blocked. Check the focused field carefully before pasting or pressing Return.

</details>

### Interactive session

```sh
cargo run --locked -- -i
```

Enter a request, inspect the preview, then type `/run` and confirm with `yes`. A new request clears the previous preview, even if the new request fails. Interactive execution requires a terminal on standard input and standard error. Piped input supports previews only.

| Command | Purpose |
| --- | --- |
| `/run` · `/cancel` | Execute the reviewed preview once or discard it. |
| `/context` · `/reset` | Inspect or clear session context, the UI selection, and any pending preview. Saved preferences survive a reset. |
| `/voice 8` · `/screen` · `/region` · `/image FILE` | Record a request or analyze a screen, region, or image. |
| `/ax PID` · `/menus PID` | Inspect a focused window or menu bar. |
| `/ui Focus the Search field` | Use the dedicated control tools. |
| `/visual Click the Save button` | Require Mirage verification of the visible label. |
| `/apps` · `/help` · `/quit` | List installed apps, show help, or exit. |

<details>
<summary>Inspect controls and use precise pointer gestures</summary>

```sh
cargo run --locked -- --ax-status
cargo run --locked -- --ax "$(pgrep -x Finder)"
cargo run --locked -- --menus "$(pgrep -x Finder)"
```

Omit the PID to inspect the frontmost app, often your terminal. Inspection works without model setup. Check `truncated` before relying on a scan. Scans stop at 300 elements or after a four-second budget checked between elements. Sezi skips secure text fields and does not read field values.

In an interactive session, run `/ax PID` or `/menus PID` and use the IDs returned by that scan. For example, `/press 12` presses a control, `/focus 7` sets focus, and `/set 7 Hello world` replaces a writable field’s contents. Inspect again after execution.

For precise mouse input, use global macOS screen points. Both endpoints of a drag must be inside the same focused window.

```text
/mouse move 400 300
/mouse hover 400 300
/mouse click 400 300
/mouse right_click 400 300
/mouse double_click 400 300
/mouse drag 100 200 300 400
```

Review the coordinates before `/run`. The terminal gives you three seconds to switch to the intended window. Hold Escape to interrupt scrolling or dragging. Stopping a drag releases the button at its current position.

</details>

<details>
<summary>Transcribe audio or analyze an image</summary>

```sh
cargo run --locked -- --voice
cargo run --locked -- --voice 8
cargo run --locked -- --audio command.wav
cargo run --locked -- --screen
cargo run --locked -- --region
cargo run --locked -- --image tests/fixtures/open-safari.png
```

- **Audio** — Record 1–30 seconds from the default microphone or supply a WAV file lasting 0.25–30 seconds. FFmpeg converts the audio to 16 kHz mono in memory.
- **Images** — Mirage accepts PNG and JPEG files up to 64 MiB and 8,192 pixels per side. Output includes scene attributes, detected objects, and English OCR. Bounding boxes use Mirage’s coordinate system.
- **Screen capture** — `--screen` analyzes the main display once. `--region` lets you select an area. Escape cancels selection. Sezi decodes captures in a private temporary directory and removes it before inference. The separate screenshot action saves a file.

For a one-shot control preview, try `cargo run --locked -- --ui "Click the Save button"`. Use `--visual "Click the Save button" PID` for visual verification against a running app. A verified preview includes `mirage_verified_bounds` in macOS screen points.

</details>

<details>
<summary>Manage saved preferences</summary>

```sh
cargo run --locked -- --remember browser Safari
cargo run --locked -- --remember volume 40
cargo run --locked -- --memory
cargo run --locked -- "Open my browser"
cargo run --locked -- "Restore my volume"
cargo run --locked -- --forget browser
```

Aliases accept up to 32 English letters, digits, or hyphens. The reserved name `volume` accepts an integer from 0 to 100. Saving the same name updates it.

In an interactive session, use `/remember`, `/memory`, or `/forget`. The commands `/forget-all` and `--forget-all` delete all saved preferences. Manage routines, notes, and history in the menu app.

</details>

## Development

The [Rust core](src/) handles model inference, plan validation, and execution. The [SwiftUI app](macos/) provides the command panel, global shortcuts, and macOS integrations. The [menu bridge](src/menu.rs) keeps live Accessibility handles and pending previews on a serialized worker.

### Run the checks

The MCP tests use the local Python 3 interpreter and the bundled word-count server. They do not need a network connection.

```sh
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
```

The following Swift checks exercise tool presets, daily schedules, local search, action review, spoken feedback, and private note storage. The storage check uses an in-memory test key and a temporary file.

```sh
./tests/macos.sh
```

After installing the models, include the integration tests. The [voice test](tests/voice.sh) uses the macOS Samantha voice and FFmpeg to simulate microphone input.

```sh
cargo test --locked -- --include-ignored
./tests/voice.sh
```

To check optional model installation and rejection of damaged files, run the following after setting up both optional models. Add `--network` to the last command to test the pinned downloads instead of the local files.

```sh
swiftc macos/Models.swift tests/ModelTest.swift -o target/model-test-check
target/model-test-check
```

### Test the app bundle

Quit Sezi first. Enable an available global shortcut for the smoke test and grant Accessibility for the workflow test.

```sh
open -W target/Sezi.app --args --smoke-test
open -W target/Sezi.app --args --workflow-test
open -W target/Sezi.app --args --workflow-test --verify-mirage
open -W target/Sezi.app --args --workflow-test --mismatch-test
```

The smoke test checks the menu, shortcut, previews, memory, and permissions without executing the sample plans. The workflow test opens a temporary window, tiles it, presses two test controls in sequence, and restores the window. Leave the test window focused until the check finishes. The last two checks require Mirage and Screen Recording. The mismatch test deliberately displays a different label and passes only if Sezi stops before clicking. Use `open -W --stdout "$PWD/target/test.log"` in place of `open -W` to capture the app’s output in a local log.
