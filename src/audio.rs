//! Convert short voice commands to Whistle's 16 kHz mono input in memory.
use std::{fs::File, process::Command};

const RATE: usize = 16000;
const MAX_SECONDS: usize = 30;

pub fn wav(path: &str) -> Result<Vec<f32>, String> {
    let file = File::open(path).map_err(|e| format!("Cannot open WAV file: {e}"))?;
    if !file.metadata().map_err(|e| e.to_string())?.is_file() {
        return Err("Expected a regular WAV file.".into());
    }
    let mut cmd = ffmpeg();
    cmd.stdin(file).args([
        "-protocol_whitelist",
        "pipe",
        "-f",
        "wav",
        "-i",
        "pipe:0",
        "-t",
        "31",
    ]);
    convert(cmd)
}

pub fn duration(value: Option<&str>) -> Result<u8, String> {
    value
        .unwrap_or("5")
        .parse::<u8>()
        .ok()
        .filter(|s| (1..=30).contains(s))
        .ok_or_else(|| "Choose a recording duration of 1 to 30 whole seconds.".into())
}

pub fn microphone(seconds: u8) -> Result<Vec<f32>, String> {
    if !cfg!(target_os = "macos") {
        return Err("Microphone capture requires macOS.".into());
    }
    eprintln!("Listening for {seconds} seconds. Speak now.");
    let mut cmd = ffmpeg();
    cmd.args([
        "-f",
        "avfoundation",
        "-i",
        ":default",
        "-t",
        &seconds.to_string(),
    ]);
    capture(cmd, seconds)
}

// A device waiting for permission may never supply timestamps for FFmpeg's -t.
fn capture(mut cmd: Command, seconds: u8) -> Result<Vec<f32>, String> {
    use std::{
        io::Read,
        process::Stdio,
        thread,
        time::{Duration, Instant},
    };
    let mut child = cmd
        .args(PCM)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .spawn()
        .map_err(|e| format!("Cannot start FFmpeg. Install it with brew install ffmpeg. {e}"))?;
    let stdout = child.stdout.take().expect("piped audio");
    let reader = thread::spawn(move || {
        let mut bytes = Vec::new();
        stdout
            .take((RATE * MAX_SECONDS * 4 + 1) as u64)
            .read_to_end(&mut bytes)?;
        Ok::<_, std::io::Error>(bytes)
    });
    let deadline = Instant::now() + Duration::from_secs(u64::from(seconds) + 10);
    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break status,
            Ok(None) if Instant::now() < deadline => thread::sleep(Duration::from_millis(40)),
            _ => {
                let _ = child.kill();
                let _ = child.wait();
                return Err(
                    "Microphone timed out. Check macOS microphone access and retry.".into(),
                );
            }
        }
    };
    let bytes = reader
        .join()
        .map_err(|_| "Audio reader failed.")?
        .map_err(|e| e.to_string())?;
    if !status.success() {
        return Err(
            "Recording failed. Check the default input and macOS microphone access.".into(),
        );
    }
    decode(&bytes)
}

const PCM: [&str; 7] = ["-ac", "1", "-ar", "16000", "-f", "f32le", "pipe:1"];

fn ffmpeg() -> Command {
    let mut cmd = Command::new("ffmpeg");
    #[cfg(target_os = "macos")]
    if crate::menu::contents().is_some() {
        cmd.env("PATH", "/usr/bin:/bin:/opt/homebrew/bin:/usr/local/bin");
    }
    cmd.args(["-nostdin", "-hide_banner", "-loglevel", "error", "-xerror"]);
    cmd
}

fn convert(mut cmd: Command) -> Result<Vec<f32>, String> {
    let output = cmd
        .args(PCM)
        .output()
        .map_err(|e| format!("Cannot start FFmpeg. Install it with brew install ffmpeg. {e}"))?;
    if !output.status.success() {
        return Err(format!(
            "Audio input failed: {:?}",
            String::from_utf8_lossy(&output.stderr).trim()
        ));
    }
    decode(&output.stdout)
}

fn decode(bytes: &[u8]) -> Result<Vec<f32>, String> {
    if !bytes.len().is_multiple_of(4)
        || !(RATE / 4..=RATE * MAX_SECONDS).contains(&(bytes.len() / 4))
    {
        return Err("Provide 0.25 to 30 seconds of audio.".into());
    }
    let mut samples = Vec::with_capacity(bytes.len() / 4);
    let mut peak = 0f32;
    for &chunk in bytes.as_chunks::<4>().0 {
        let value = f32::from_le_bytes(chunk);
        if !value.is_finite() {
            return Err("Invalid audio samples.".into());
        }
        peak = peak.max(value.abs());
        samples.push(value.clamp(-1., 1.));
    }
    if peak < 0.001 {
        return Err("Audio is silent or too quiet.".into());
    }
    Ok(samples)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn limits_recording_time() {
        assert_eq!(duration(None).unwrap(), 5);
        assert_eq!(duration(Some("30")).unwrap(), 30);
        for invalid in ["0", "31", "-1", "1.5", "5 extra"] {
            assert!(duration(Some(invalid)).is_err());
        }
    }

    #[test]
    fn rejects_silence_invalid_and_oversized_input() {
        for bytes in [
            vec![],
            vec![0; RATE],
            vec![255; RATE],
            vec![0; RATE * 4 * MAX_SECONDS + 4],
        ] {
            assert!(decode(&bytes).is_err());
        }
        assert_eq!(
            decode(&2f32.to_le_bytes().repeat(RATE)).unwrap(),
            vec![1.; RATE]
        );
    }
}
