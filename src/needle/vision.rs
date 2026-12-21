//! Mirage observations stay separate from action plans.
use super::Engine;
use image::{ImageReader, Limits, RgbImage};
use serde_json::{Value, json};
use std::{
    ffi::{CStr, c_char, c_int},
    fs,
    path::Path,
    ptr::null,
};

fn read_image(path: &Path) -> Result<RgbImage, String> {
    let info = fs::metadata(path).map_err(|e| format!("Cannot access image: {e}"))?;
    if !info.is_file() || info.len() > 64 * 1024 * 1024 {
        return Err("Expected a regular image file up to 64 MiB.".into());
    }
    let mut reader = ImageReader::open(path)
        .and_then(|r| r.with_guessed_format())
        .map_err(|e| e.to_string())?;
    let mut limits = Limits::default();
    limits.max_image_width = Some(8192);
    limits.max_image_height = Some(8192);
    limits.max_alloc = Some(256 * 1024 * 1024);
    reader.limits(limits);
    let image = reader
        .decode()
        .map_err(|e| format!("Cannot decode PNG or JPEG: {e}"))?;
    Ok(image.into_rgb8())
}

#[cfg(target_os = "macos")]
enum Capture {
    Main,
    Interactive,
    Control([i32; 4]),
}

#[cfg(target_os = "macos")]
fn capture(mode: Capture) -> Result<RgbImage, String> {
    use std::{os::unix::fs::PermissionsExt, process::Command};
    let dir = tempfile::Builder::new()
        .prefix("sezi-")
        .permissions(fs::Permissions::from_mode(0o700))
        .tempdir()
        .map_err(|e| format!("Cannot create private capture directory: {e}"))?;
    let path = dir.path().join("screen.png");
    let mut cmd = Command::new("/usr/sbin/screencapture");
    cmd.args(["-x", "-t", "png"]);
    match mode {
        Capture::Interactive => {
            cmd.args(["-i", "-s"]);
        }
        Capture::Main => {
            cmd.arg("-m");
        }
        Capture::Control([x, y, w, h]) => {
            cmd.arg(format!("-R{x},{y},{w},{h}"));
        }
    }
    let status = cmd
        .arg(&path)
        .status()
        .map_err(|e| format!("Cannot start screen capture: {e}"))?;
    let result = if status.success() && path.is_file() {
        read_image(&path)
    } else {
        Err("Screen capture cancelled or unavailable. Check Screen Recording access for your terminal.".into())
    };
    dir.close()
        .map_err(|e| format!("Cannot remove temporary screen capture: {e}"))?;
    result
}

impl Engine {
    #[cfg(target_os = "macos")]
    pub fn screen(&mut self, region: bool) -> Result<Value, String> {
        self.load_mirage()?;
        let rgb = capture(if region {
            Capture::Interactive
        } else {
            Capture::Main
        })?;
        self.describe(&rgb)
    }

    #[cfg(target_os = "macos")]
    pub fn control_image(&mut self, rect: [i32; 4]) -> Result<Value, String> {
        self.load_mirage()?;
        let rgb = capture(Capture::Control(rect))?;
        self.describe(&rgb)
    }

    #[cfg(not(target_os = "macos"))]
    pub fn screen(&mut self, _: bool) -> Result<Value, String> {
        Err("Screen capture requires macOS.".into())
    }

    fn load_mirage(&mut self) -> Result<(), String> {
        if self.mirage.is_some() {
            return Ok(());
        }
        let weights =
            fs::read(Path::new(env!("CARGO_MANIFEST_DIR")).join(".cactus/mirage.cact"))
                .map_err(|e| format!("Run ./setup-needle.sh --vision to install Mirage. {e}"))?;
        // SAFETY: Cactus 4.2.2 model loader. The engine retains the weights.
        unsafe {
            type Load = unsafe extern "C" fn(*const u8, u64) -> c_int;
            let load = self
                .library
                .get::<Load>(b"cactus_load")
                .map_err(|e| e.to_string())?;
            let models = self
                .library
                .get::<unsafe extern "C" fn() -> c_int>(b"cactus_models")
                .map_err(|e| e.to_string())?;
            if load(weights.as_ptr(), weights.len() as u64) < 0 || models() & 4 == 0 {
                return Err("Cactus could not load Mirage.".into());
            }
        }
        self.mirage = Some(weights);
        Ok(())
    }

    pub fn image(&mut self, path: &Path) -> Result<Value, String> {
        let rgb = read_image(path)?;
        self.load_mirage()?;
        self.describe(&rgb)
    }

    fn describe(&mut self, rgb: &RgbImage) -> Result<Value, String> {
        let (width, height) = rgb.dimensions();
        let mut buffer = vec![0u8; 16 * 1024 * 1024];
        let options = cr#"{"sections":["scene","objects","text"]}"#;
        // SAFETY: The decoder bounds dimensions to 8192. RgbImage holds contiguous
        // RGB triples. Both buffers live through this synchronous Cactus 4.2.2 call.
        unsafe {
            type Describe = unsafe extern "C" fn(
                *const u8,
                c_int,
                c_int,
                *const c_char,
                *const c_char,
                *const c_char,
                *mut u8,
                c_int,
            ) -> c_int;
            let describe = self
                .library
                .get::<Describe>(b"cactus_describe")
                .map_err(|e| e.to_string())?;
            if describe(
                rgb.as_ptr(),
                width as c_int,
                height as c_int,
                options.as_ptr(),
                c"en".as_ptr(),
                null(),
                buffer.as_mut_ptr(),
                buffer.len() as c_int,
            ) < 0
            {
                return Err("Mirage analysis failed. Try a smaller image.".into());
            }
        }
        let raw = CStr::from_bytes_until_nul(&buffer).map_err(|_| "Truncated Mirage response.")?;
        let mut result: Value = serde_json::from_slice(raw.to_bytes())
            .map_err(|e| format!("Invalid Mirage response: {e}"))?;
        if let Some(objects) = result["objects"].as_array_mut() {
            for object in objects.iter_mut().filter_map(Value::as_object_mut) {
                object.remove("mask");
            }
        }
        Ok(json!({"width":width,"height":height,"mirage":result}))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reject_non_images() {
        for path in [".", "Cargo.toml", "tests/fixtures/missing.png"] {
            assert!(read_image(Path::new(path)).is_err());
        }
    }
}
