use super::protocol::{JsonRpcError, JsonRpcRequest, JsonRpcResponse, ToolCallContent, ToolCallResult};
use super::tools::get_available_tools;
use crate::bridge::controller::FlowController;
use anyhow::Result;
use serde_json::{json, Value};
use std::path::PathBuf;
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};

pub struct McpServer {
    controller: FlowController,
}

impl McpServer {
    pub fn new() -> Self {
        Self {
            controller: FlowController::new(),
        }
    }

    pub async fn run_stdio(&self) -> Result<()> {
        let stdin = tokio::io::stdin();
        let mut stdout = tokio::io::stdout();
        let mut reader = BufReader::new(stdin).lines();

        eprintln!("[flow-mcp] Google Flow Rust MCP server running on stdio (JSON-RPC 2.0)");

        while let Some(line) = reader.next_line().await? {
            let trimmed = line.trim();
            if trimmed.is_empty() {
                continue;
            }

            let req: JsonRpcRequest = match serde_json::from_str(trimmed) {
                Ok(r) => r,
                Err(e) => {
                    eprintln!("[flow-mcp] Failed to parse request: {}", e);
                    let err_resp = JsonRpcResponse {
                        jsonrpc: "2.0".to_string(),
                        id: Value::Null,
                        result: None,
                        error: Some(JsonRpcError {
                            code: -32700,
                            message: format!("Parse error: {}", e),
                            data: None,
                        }),
                    };
                    let out = serde_json::to_string(&err_resp)? + "\n";
                    stdout.write_all(out.as_bytes()).await?;
                    stdout.flush().await?;
                    continue;
                }
            };

            let id = req.id.clone();
            let resp = self.handle_request(req).await;

            if let Some(mut r) = resp {
                if let Some(req_id) = id {
                    r.id = req_id;
                    let out = serde_json::to_string(&r)? + "\n";
                    stdout.write_all(out.as_bytes()).await?;
                    stdout.flush().await?;
                }
            }
        }

        Ok(())
    }

    async fn handle_request(&self, req: JsonRpcRequest) -> Option<JsonRpcResponse> {
        match req.method.as_str() {
            "initialize" => Some(JsonRpcResponse {
                jsonrpc: "2.0".to_string(),
                id: req.id.unwrap_or(Value::Null),
                result: Some(json!({
                    "protocolVersion": "2024-11-05",
                    "capabilities": {
                        "tools": {}
                    },
                    "serverInfo": {
                        "name": "google-flow-mcp",
                        "version": "1.0.0"
                    }
                })),
                error: None,
            }),

            "notifications/initialized" => None,

            "ping" => Some(JsonRpcResponse {
                jsonrpc: "2.0".to_string(),
                id: req.id.unwrap_or(Value::Null),
                result: Some(json!({})),
                error: None,
            }),

            "tools/list" => Some(JsonRpcResponse {
                jsonrpc: "2.0".to_string(),
                id: req.id.unwrap_or(Value::Null),
                result: Some(json!({
                    "tools": get_available_tools()
                })),
                error: None,
            }),

            "tools/call" => {
                let params = req.params.unwrap_or(Value::Null);
                let tool_name = params.get("name").and_then(|v| v.as_str()).unwrap_or("");
                let args = params.get("arguments").cloned().unwrap_or(json!({}));

                let result = match self.dispatch_tool(tool_name, args).await {
                    Ok(tool_res) => JsonRpcResponse {
                        jsonrpc: "2.0".to_string(),
                        id: req.id.unwrap_or(Value::Null),
                        result: Some(serde_json::to_value(tool_res).unwrap_or(Value::Null)),
                        error: None,
                    },
                    Err(e) => JsonRpcResponse {
                        jsonrpc: "2.0".to_string(),
                        id: req.id.unwrap_or(Value::Null),
                        result: Some(json!({
                            "content": [{
                                "type": "text",
                                "text": format!("Error executing tool '{}': {}", tool_name, e)
                            }],
                            "isError": true
                        })),
                        error: None,
                    },
                };
                Some(result)
            }

            unknown => Some(JsonRpcResponse {
                jsonrpc: "2.0".to_string(),
                id: req.id.unwrap_or(Value::Null),
                result: None,
                error: Some(JsonRpcError {
                    code: -32601,
                    message: format!("Method not found: {}", unknown),
                    data: None,
                }),
            }),
        }
    }

    async fn dispatch_tool(&self, name: &str, args: Value) -> Result<ToolCallResult> {
        match name {
            "flow_generate_image" => {
                let prompt = args.get("prompt").and_then(|v| v.as_str()).unwrap_or("");
                let model = args.get("model").and_then(|v| v.as_str()).unwrap_or("Nano Banana 2.1");
                let aspect_ratio = args
                    .get("aspect_ratio")
                    .or_else(|| args.get("ratio"))
                    .and_then(|v| v.as_str())
                    .unwrap_or("16:9");
                let quantity = args.get("quantity").and_then(|v| v.as_str()).unwrap_or("x1");
                let output_dir_str = args
                    .get("output_dir")
                    .or_else(|| args.get("output_folder"))
                    .and_then(|v| v.as_str())
                    .unwrap_or("./flow_output");
                let timeout_secs = args.get("timeout_seconds").and_then(|v| v.as_u64()).unwrap_or(90);

                let output_dir = PathBuf::from(output_dir_str);
                let result = self
                    .controller
                    .generate_image(
                        prompt,
                        model,
                        aspect_ratio,
                        quantity,
                        timeout_secs,
                        Some(&output_dir),
                    )
                    .await?;

                let json_text = serde_json::to_string_pretty(&result)?;
                Ok(ToolCallResult {
                    content: vec![ToolCallContent {
                        content_type: "text".to_string(),
                        text: json_text,
                    }],
                    is_error: None,
                })
            }

            "flow_generate_video" => {
                let prompt = args.get("prompt").and_then(|v| v.as_str()).unwrap_or("");
                let model = args.get("model").and_then(|v| v.as_str()).unwrap_or("Omni 1.1 Flash");
                let duration = args.get("duration").and_then(|v| v.as_str()).unwrap_or("4s");
                let resolution = args.get("resolution").and_then(|v| v.as_str()).unwrap_or("720p");
                let aspect_ratio = args
                    .get("aspect_ratio")
                    .or_else(|| args.get("ratio"))
                    .and_then(|v| v.as_str())
                    .unwrap_or("16:9");
                let quantity = args.get("quantity").and_then(|v| v.as_str()).unwrap_or("x1");
                let output_dir_str = args
                    .get("output_dir")
                    .or_else(|| args.get("output_folder"))
                    .and_then(|v| v.as_str())
                    .unwrap_or("./flow_output");
                let timeout_secs = args.get("timeout_seconds").and_then(|v| v.as_u64()).unwrap_or(180);

                let output_dir = PathBuf::from(output_dir_str);
                let result = self
                    .controller
                    .generate_video(
                        prompt,
                        model,
                        duration,
                        resolution,
                        aspect_ratio,
                        quantity,
                        timeout_secs,
                        Some(&output_dir),
                    )
                    .await?;

                let json_text = serde_json::to_string_pretty(&result)?;
                Ok(ToolCallResult {
                    content: vec![ToolCallContent {
                        content_type: "text".to_string(),
                        text: json_text,
                    }],
                    is_error: None,
                })
            }

            "flow_get_status" => {
                let status = self.controller.get_status().await?;
                let json_text = serde_json::to_string_pretty(&status)?;
                Ok(ToolCallResult {
                    content: vec![ToolCallContent {
                        content_type: "text".to_string(),
                        text: json_text,
                    }],
                    is_error: None,
                })
            }

            "flow_list_canvas_assets" => {
                let assets = self.controller.get_canvas_assets().await?;
                let json_text = serde_json::to_string_pretty(&assets)?;
                Ok(ToolCallResult {
                    content: vec![ToolCallContent {
                        content_type: "text".to_string(),
                        text: json_text,
                    }],
                    is_error: None,
                })
            }

            "flow_download_asset" => {
                let url = args.get("url").and_then(|v| v.as_str()).unwrap_or("");
                let output_path = args.get("output_path").and_then(|v| v.as_str()).unwrap_or("");
                if url.is_empty() || output_path.is_empty() {
                    return Err(anyhow::anyhow!("Missing 'url' or 'output_path'"));
                }

                let bytes = FlowController::download_bytes(url).await?;
                let path = PathBuf::from(output_path);
                if let Some(parent) = path.parent() {
                    std::fs::create_dir_all(parent)?;
                }
                let len = bytes.len();
                std::fs::write(&path, bytes)?;

                let res_json = json!({
                    "success": true,
                    "path": path.to_string_lossy(),
                    "size_bytes": len
                });

                Ok(ToolCallResult {
                    content: vec![ToolCallContent {
                        content_type: "text".to_string(),
                        text: serde_json::to_string_pretty(&res_json)?,
                    }],
                    is_error: None,
                })
            }

            unknown => Err(anyhow::anyhow!("Unknown tool: {}", unknown)),
        }
    }
}
