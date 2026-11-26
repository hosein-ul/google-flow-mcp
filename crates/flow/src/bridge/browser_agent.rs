use anyhow::{anyhow, Context, Result};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::env;
use std::fs;
use std::io::{Read, Write};
use std::net::TcpStream;
use std::path::PathBuf;
use std::thread;
use std::time::Duration;

pub const DEFAULT_HOST: &str = "127.0.0.1";
pub const DEFAULT_PORT: u16 = 8765;

#[derive(Debug, Serialize, Deserialize)]
pub struct BridgeResponse {
    pub success: bool,
    #[serde(default)]
    pub data: Option<Value>,
    #[serde(default)]
    pub error: Option<String>,
}

pub struct BrowserAgentClient {
    host: String,
    port: u16,
    token: Option<String>,
}

impl BrowserAgentClient {
    pub fn new() -> Self {
        let token = Self::load_token();
        Self {
            host: DEFAULT_HOST.to_string(),
            port: DEFAULT_PORT,
            token,
        }
    }

    fn load_token() -> Option<String> {
        let home = env::var("USERPROFILE")
            .or_else(|_| env::var("HOME"))
            .ok()?;
        let path = PathBuf::from(home).join(".browser-agent").join("token");
        if path.exists() {
            fs::read_to_string(path).ok().map(|s| s.trim().to_string())
        } else {
            None
        }
    }

    fn raw_http_post(&self, path: &str, body: &str, timeout_secs: u64) -> Result<String> {
        let mut stream = TcpStream::connect((self.host.as_str(), self.port))
            .with_context(|| format!("Failed to connect to browser-agent daemon at {}:{}", self.host, self.port))?;
        stream.set_read_timeout(Some(Duration::from_secs(timeout_secs)))?;
        stream.set_write_timeout(Some(Duration::from_secs(30)))?;

        let auth_header = match &self.token {
            Some(t) => format!("Authorization: Bearer {}\r\n", t),
            None => String::new(),
        };

        let req = format!(
            "POST {} HTTP/1.1\r\n\
             Host: {}:{}\r\n\
             Content-Type: application/json\r\n\
             Content-Length: {}\r\n\
             Connection: close\r\n\
             {}\r\n\
             {}",
            path, self.host, self.port, body.len(), auth_header, body
        );

        stream.write_all(req.as_bytes())?;

        let mut response_bytes = Vec::new();
        stream.read_to_end(&mut response_bytes)?;

        let header_end = response_bytes
            .windows(4)
            .position(|w| w == b"\r\n\r\n")
            .ok_or_else(|| anyhow!("Invalid HTTP response from browser-agent: no header delimiter"))?;

        let headers_part = String::from_utf8_lossy(&response_bytes[..header_end]);
        let body_part = &response_bytes[header_end + 4..];

        let first_line = headers_part.lines().next().unwrap_or("");
        if !first_line.contains("200") {
            return Err(anyhow!("HTTP error from browser-agent daemon: {} (body: {})", first_line, String::from_utf8_lossy(body_part)));
        }

        let is_chunked = headers_part.to_lowercase().contains("transfer-encoding: chunked");
        if is_chunked {
            Self::decode_chunked(body_part)
        } else {
            Ok(String::from_utf8_lossy(body_part).to_string())
        }
    }

    fn decode_chunked(mut data: &[u8]) -> Result<String> {
        let mut result = Vec::new();
        while !data.is_empty() {
            let crlf = match data.windows(2).position(|w| w == b"\r\n") {
                Some(p) => p,
                None => break,
            };
            let size_str = std::str::from_utf8(&data[..crlf])?.trim();
            let size = usize::from_str_radix(size_str, 16)
                .map_err(|e| anyhow!("Failed to parse chunk size '{}': {}", size_str, e))?;
            if size == 0 {
                break;
            }
            let chunk_start = crlf + 2;
            let chunk_end = chunk_start + size;
            if data.len() < chunk_end {
                break;
            }
            result.extend_from_slice(&data[chunk_start..chunk_end]);
            data = if data.len() >= chunk_end + 2 {
                &data[chunk_end + 2..]
            } else {
                &[]
            };
        }
        Ok(String::from_utf8(result)?)
    }

    pub fn send_command(&self, action: &str, extra: Value) -> Result<Value> {
        let mut map = match extra {
            Value::Object(m) => m,
            _ => serde_json::Map::new(),
        };
        map.insert("action".to_string(), json!(action));
        map.insert("unsafe".to_string(), json!(true));

        let payload = Value::Object(map);
        let body_str = serde_json::to_string(&payload)?;

        let timeout = if action == "eval" || action == "cdp" { 120 } else { 45 };
        let res_text = self.raw_http_post("/command", &body_str, timeout)?;

        let body: BridgeResponse = serde_json::from_str(&res_text)
            .with_context(|| format!("Failed to parse browser-agent response JSON: {}", res_text))?;

        if !body.success {
            let err = body.error.unwrap_or_else(|| "Unknown bridge error".to_string());
            return Err(anyhow!("Bridge action '{}' failed: {}", action, err));
        }

        Ok(body.data.unwrap_or(Value::Null))
    }

    pub fn evaluate(&self, code: &str) -> Result<Value> {
        let payload = json!({
            "code": code
        });
        self.send_command("eval", payload)
    }

    pub fn cdp(&self, method: &str, command_params: Value) -> Result<Value> {
        let payload = json!({
            "method": method,
            "commandParams": command_params
        });
        self.send_command("cdp", payload)
    }

    pub fn ensure_flow_tab(&self) -> Result<()> {
        let tabs = self.send_command("tabs", json!({}))?;
        if let Some(arr) = tabs.as_array() {
            for tab in arr {
                let url = tab.get("url").and_then(|u| u.as_str()).unwrap_or("");
                if url.contains("flow.google.com") {
                    if let Some(id) = tab.get("id").and_then(|i| i.as_i64()) {
                        let _ = self.send_command("switch", json!({ "tabId": id }));
                        thread::sleep(Duration::from_millis(100));
                        return Ok(());
                    }
                }
            }
        }

        eprintln!("[flow] No Flow tab found. Opening https://flow.google.com...");
        self.send_command("open", json!({ "url": "https://flow.google.com" }))?;
        thread::sleep(Duration::from_millis(1000));
        Ok(())
    }
}
