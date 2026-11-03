use anyhow::{anyhow, Context, Result};
use reqwest::header::{HeaderMap, HeaderValue, AUTHORIZATION, CONTENT_TYPE};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::env;
use std::fs;
use std::path::PathBuf;
use std::time::Duration;

pub const DEFAULT_BROWSER_AGENT_URL: &str = "http://127.0.0.1:8765/command";
pub const HEALTH_URL: &str = "http://127.0.0.1:8765/health";

#[derive(Debug, Serialize, Deserialize)]
pub struct BridgeResponse {
    pub success: bool,
    #[serde(default)]
    pub data: Option<Value>,
    #[serde(default)]
    pub error: Option<String>,
}

pub struct BrowserAgentClient {
    client: reqwest::Client,
    base_url: String,
    token: Option<String>,
}

impl BrowserAgentClient {
    pub fn new() -> Self {
        let token = Self::load_token();
        let client = reqwest::Client::builder()
            .timeout(Duration::from_secs(60))
            .build()
            .unwrap_or_default();

        Self {
            client,
            base_url: DEFAULT_BROWSER_AGENT_URL.to_string(),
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

    pub async fn is_healthy(&self) -> bool {
        match self.client.get(HEALTH_URL).timeout(Duration::from_millis(1500)).send().await {
            Ok(res) if res.status().is_success() => {
                if let Ok(body) = res.json::<Value>().await {
                    return body.get("activeWs").and_then(|v| v.as_bool()).unwrap_or(false)
                        || body.get("status").and_then(|v| v.as_str()) == Some("ok");
                }
                true
            }
            _ => false,
        }
    }

    pub async fn send_command(&self, action: &str, extra: Value) -> Result<Value> {
        let mut map = match extra {
            Value::Object(m) => m,
            _ => serde_json::Map::new(),
        };
        map.insert("action".to_string(), json!(action));
        map.insert("unsafe".to_string(), json!(true));

        let payload = Value::Object(map);

        let mut headers = HeaderMap::new();
        headers.insert(CONTENT_TYPE, HeaderValue::from_static("application/json"));
        if let Some(token) = &self.token {
            if let Ok(val) = HeaderValue::from_str(&format!("Bearer {}", token)) {
                headers.insert(AUTHORIZATION, val);
            }
        }

        let res = self
            .client
            .post(&self.base_url)
            .headers(headers)
            .json(&payload)
            .send()
            .await
            .with_context(|| format!("Failed to connect to browser-agent daemon at {}", self.base_url))?;

        if !res.status().is_success() {
            let status = res.status();
            let text = res.text().await.unwrap_or_default();
            return Err(anyhow!("Browser agent daemon returned HTTP {}: {}", status, text));
        }

        let body: BridgeResponse = res
            .json()
            .await
            .context("Failed to parse browser-agent response JSON")?;

        if !body.success {
            let err = body.error.unwrap_or_else(|| "Unknown bridge error".to_string());
            return Err(anyhow!("Bridge action '{}' failed: {}", action, err));
        }

        Ok(body.data.unwrap_or(Value::Null))
    }

    pub async fn evaluate(&self, code: &str) -> Result<Value> {
        let payload = json!({
            "code": code
        });
        self.send_command("eval", payload).await
    }

    pub async fn cdp(&self, method: &str, params: Value) -> Result<Value> {
        let payload = json!({
            "method": method,
            "params": params
        });
        self.send_command("cdp", payload).await
    }

    pub async fn ensure_flow_tab(&self) -> Result<()> {
        let tabs = self.send_command("tabs", json!({})).await?;
        if let Some(arr) = tabs.as_array() {
            for tab in arr {
                let url = tab.get("url").and_then(|u| u.as_str()).unwrap_or("");
                if url.contains("flow.google.com") {
                    if let Some(id) = tab.get("id").and_then(|i| i.as_i64()) {
                        let _ = self.send_command("switch", json!({ "tabId": id })).await;
                        tokio::time::sleep(Duration::from_millis(500)).await;
                        return Ok(());
                    }
                }
            }
        }

        // If no Flow tab exists, open one
        eprintln!("[flow] No Flow tab found. Opening https://flow.google.com...");
        self.send_command("open", json!({ "url": "https://flow.google.com" })).await?;
        tokio::time::sleep(Duration::from_millis(3000)).await;
        Ok(())
    }
}
