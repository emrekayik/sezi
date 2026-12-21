//! One reviewed stdio session per invocation. The server never supplies a plan.
use crate::ax::pointer::check_stop;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{
    io::{ErrorKind, Read, Write},
    os::fd::AsRawFd,
    path::Path,
    process::{Child, Command, Stdio},
    thread::sleep,
    time::{Duration, Instant},
};

const VERSION: &str = "2025-11-25";
const MAX_BYTES: usize = 1024 * 1024;

#[derive(Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Preset {
    pub alias: String,
    pub executable: String,
    pub args: Vec<String>,
    pub tool: String,
    pub input: Value,
}

impl Preset {
    pub fn validate(&self) -> Result<(), String> {
        if !Path::new(&self.executable).is_absolute()
            || self.executable.len() > 1024
            || self.executable.chars().any(char::is_control)
            || self.args.len() > 16
            || self
                .args
                .iter()
                .any(|arg| arg.len() > 1024 || arg.chars().any(char::is_control))
            || self.alias.is_empty()
            || self.alias.len() > 48
            || !self
                .alias
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'-')
            || self.tool.len() > 128
            || !self
                .tool
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b))
            || !self.input.is_object()
            || self.input.to_string().len() > 4096
        {
            return Err("Invalid MCP preset. Check Settings → Tools.".into());
        }
        Ok(())
    }

    pub fn run(&self, list: bool, end: Instant) -> Result<String, String> {
        self.validate()?;
        let mut client = Client::start(self, end)?;
        let init = client.request(
            "initialize",
            json!({
                "protocolVersion":VERSION,"capabilities":{},
                "clientInfo":{"name":"Sezi","version":env!("CARGO_PKG_VERSION")}
            }),
        )?;
        if !matches!(
            init["protocolVersion"].as_str(),
            Some(VERSION | "2025-06-18" | "2025-03-26" | "2024-11-05")
        ) || !init["capabilities"]["tools"].is_object()
        {
            return Err("The server did not negotiate a supported MCP tools protocol.".into());
        }
        client.send(json!({"jsonrpc":"2.0","method":"notifications/initialized"}))?;
        let mut found = Vec::new();
        let mut params = json!({});
        for _ in 0..8 {
            let result = client.request("tools/list", params)?;
            for entry in result["tools"].as_array().ok_or("Invalid MCP tool list.")? {
                let name = entry["name"].as_str().ok_or("Invalid MCP tool name.")?;
                if !entry["inputSchema"].is_object() {
                    return Err("Missing MCP input schema.".into());
                }
                found.push((name.to_owned(), entry["inputSchema"].clone()));
            }
            match result.get("nextCursor") {
                None | Some(Value::Null) => {
                    params = Value::Null;
                    break;
                }
                Some(Value::String(cursor)) if !cursor.is_empty() => {
                    params = json!({"cursor":cursor})
                }
                _ => return Err("Invalid MCP pagination cursor.".into()),
            }
        }
        if !params.is_null() {
            return Err("MCP tool list exceeded eight pages.".into());
        }
        if list {
            let lines = found
                .iter()
                .map(|(name, schema)| format!("{name}  {schema}"))
                .collect::<Vec<_>>();
            return Ok(format!(
                "{} tools · {}\n{}",
                lines.len(),
                self.alias,
                lines.join("\n").chars().take(12000).collect::<String>()
            ));
        }
        if found.iter().filter(|(name, _)| *name == self.tool).count() != 1 {
            return Err(
                "Tool missing or ambiguous. Inspect the server in Settings → Tools.".into(),
            );
        }
        let result = client.request(
            "tools/call",
            json!({"name":self.tool,"arguments":self.input}),
        )?;
        if result
            .get("isError")
            .is_some_and(|v| v.as_bool() != Some(false))
        {
            return Err("The MCP tool reported an error. Check its inputs before retrying.".into());
        }
        let content = result["content"]
            .as_array()
            .ok_or("Invalid MCP tool result.")?;
        let mut text = content
            .iter()
            .filter(|c| c["type"] == "text")
            .filter_map(|c| c["text"].as_str())
            .collect::<Vec<_>>()
            .join("\n");
        if text.is_empty() {
            text = result
                .get("structuredContent")
                .map(Value::to_string)
                .unwrap_or_else(|| "No text returned.".into());
        }
        Ok(format!(
            "MCP result · {}\n{}",
            self.alias,
            text.chars().take(4096).collect::<String>()
        ))
    }
}

struct Client {
    child: Child,
    buffer: Vec<u8>,
    received: usize,
    id: u32,
    end: Instant,
}

fn nonblocking(pipe: &impl AsRawFd) -> Result<(), String> {
    let fd = pipe.as_raw_fd();
    // SAFETY: The caller owns this open pipe for both fcntl calls.
    unsafe {
        let flags = libc::fcntl(fd, libc::F_GETFL);
        if flags < 0 || libc::fcntl(fd, libc::F_SETFL, flags | libc::O_NONBLOCK) < 0 {
            return Err("Could not configure the MCP pipe.".into());
        }
    }
    Ok(())
}

impl Client {
    fn start(preset: &Preset, end: Instant) -> Result<Self, String> {
        check_stop()?;
        if Instant::now() >= end {
            return Err("MCP deadline expired.".into());
        }
        let mut command = Command::new(&preset.executable);
        command.args(&preset.args).current_dir("/").env_clear().env(
            "PATH",
            "/usr/bin:/bin:/usr/sbin:/sbin:/opt/homebrew/bin:/usr/local/bin",
        );
        for key in ["HOME", "TMPDIR", "LANG"] {
            if let Some(value) = std::env::var_os(key) {
                command.env(key, value);
            }
        }
        let child = command
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|e| format!("Cannot start MCP server: {e}"))?;
        let client = Self {
            child,
            buffer: Vec::new(),
            received: 0,
            id: 0,
            end: end.min(Instant::now() + Duration::from_secs(15)),
        };
        nonblocking(client.child.stdin.as_ref().unwrap())?;
        nonblocking(client.child.stdout.as_ref().unwrap())?;
        Ok(client)
    }

    fn guard(&self) -> Result<(), String> {
        check_stop()?;
        if Instant::now() >= self.end {
            return Err("MCP server timed out. Check for side effects before retrying.".into());
        }
        Ok(())
    }

    fn send(&mut self, message: Value) -> Result<(), String> {
        let line = format!("{message}\n");
        let mut bytes = line.as_bytes();
        while !bytes.is_empty() {
            self.guard()?;
            match self.child.stdin.as_mut().unwrap().write(bytes) {
                Ok(n) if n > 0 => bytes = &bytes[n..],
                Err(e) if e.kind() == ErrorKind::WouldBlock => sleep(Duration::from_millis(10)),
                _ => return Err("MCP server closed its input.".into()),
            }
        }
        Ok(())
    }

    fn read(&mut self) -> Result<Value, String> {
        let mut bytes = [0u8; 8192];
        loop {
            self.guard()?;
            if let Some(i) = self.buffer.iter().position(|b| *b == b'\n') {
                let line = self.buffer.drain(..=i).collect::<Vec<_>>();
                return serde_json::from_slice(&line).map_err(|_| "Malformed MCP response.".into());
            }
            match self.child.stdout.as_mut().unwrap().read(&mut bytes) {
                Ok(n) if n > 0 => {
                    self.received += n;
                    if self.received > MAX_BYTES {
                        return Err("MCP response exceeded 1 MiB.".into());
                    }
                    self.buffer.extend_from_slice(&bytes[..n]);
                }
                Err(e) if e.kind() == ErrorKind::WouldBlock => sleep(Duration::from_millis(10)),
                _ => return Err("MCP server stopped before replying.".into()),
            }
        }
    }

    fn request(&mut self, method: &str, params: Value) -> Result<Value, String> {
        self.id += 1;
        self.send(json!({"jsonrpc":"2.0","id":self.id,"method":method,"params":params}))?;
        for _ in 0..64 {
            let msg = self.read()?;
            if msg["jsonrpc"] != "2.0" {
                return Err("Invalid JSON-RPC version.".into());
            }
            if let Some(method) = msg["method"].as_str() {
                if let Some(id) = msg.get("id") {
                    let reply = if method == "ping" {
                        json!({"jsonrpc":"2.0","id":id,"result":{}})
                    } else {
                        json!({"jsonrpc":"2.0","id":id,"error":{"code":-32601,"message":"Method not supported"}})
                    };
                    self.send(reply)?;
                }
                continue;
            }
            if msg["id"] != self.id || !msg["result"].is_object() || msg.get("error").is_some() {
                return Err(format!("Invalid or unsuccessful response to {method}."));
            }
            return Ok(msg["result"].clone());
        }
        Err("Too many MCP messages.".into())
    }
}

impl Drop for Client {
    fn drop(&mut self) {
        drop(self.child.stdin.take());
        for _ in 0..10 {
            if matches!(self.child.try_wait(), Ok(Some(_))) {
                return;
            }
            sleep(Duration::from_millis(10));
        }
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

#[cfg(test)]
pub(super) fn sample() -> Preset {
    Preset {
        alias: "words".into(),
        executable: "/usr/bin/python3".into(),
        args: vec![format!(
            "{}/examples/word_count.py",
            env!("CARGO_MANIFEST_DIR")
        )],
        tool: "word_count".into(),
        input: json!({"text":"Open Safari then wait"}),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn end() -> Instant {
        Instant::now() + Duration::from_secs(5)
    }

    #[test]
    fn discovery_and_invocation_use_stdio() {
        let mut preset = sample();
        let tools = preset.run(true, end()).unwrap();
        assert!(tools.contains("word_count") && tools.contains("required"));
        assert_eq!(
            preset.run(false, end()).unwrap(),
            "MCP result · words\nWords: 4"
        );
        preset.input = json!({});
        assert!(
            preset
                .run(false, end())
                .unwrap_err()
                .contains("reported an error")
        );
        preset.tool = "missing".into();
        assert!(preset.run(false, end()).unwrap_err().contains("missing"));
    }

    #[test]
    fn invalid_inputs_and_stalled_servers_stop() {
        let mut preset = sample();
        preset.executable = "python3".into();
        assert!(preset.validate().is_err());
        preset = sample();
        preset.input = json!(["unexpected"]);
        assert!(preset.validate().is_err());
        preset = sample();
        preset.args = vec!["-c".into(), "import time; time.sleep(10)".into()];
        let start = Instant::now();
        assert!(
            preset
                .run(false, start + Duration::from_millis(200))
                .unwrap_err()
                .contains("timed out")
        );
        assert!(start.elapsed() < Duration::from_secs(3));
    }
}
