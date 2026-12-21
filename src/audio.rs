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

fn ffmpeg() -> Command {
    let mut cmd = Command::new("ffmpeg");
    cmd.args(["-nostdin", "-hide_banner", "-loglevel", "error", "-xerror"]);
    cmd
}

fn convert(mut cmd: Command) -> Result<Vec<f32>, String> {
    let output = cmd
        .args(["-ac", "1", "-ar", "16000", "-f", "f32le", "pipe:1"])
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
