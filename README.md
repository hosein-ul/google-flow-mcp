# Google Flow Engine (Native Rust MCP & CLI) 🎨 🎬

> Production-grade Model Context Protocol (MCP) server & standalone CLI written in pure, high-performance **Rust** (`flow.exe`), enabling AI coding agents (Antigravity, Cursor, Claude Code) to generate cinematic videos (`Omni 1.1 Flash`) and high-resolution images (`Nano Banana 2.1` / `Nano Banana Pro`) directly using your authenticated Google Account on **Google Flow** (`flow.google.com`) with zero official API keys.

---

## ✨ Features

- **⚡ Native Single-Binary (`flow.exe`):** 2.6 MB self-contained binary built in pure Rust. 3ms cold start, minimal memory footprint, and zero dependency on Node or Python at runtime.
- **🍌 Nano Banana 2.1 & Pro Image Generation:** 0 credits consumed (unlimited free tier). Supports `16:9`, `1:1`, `9:16`, `4:3`, `3:4` aspect ratios and batch quantities (`x1`..`x4`).
- **🎬 Omni 1.1 Flash Video Generation:** Generates cinematic videos with configurable durations (`4s`, `6s`, `8s`, `10s`) and resolutions (`720p`, `360p`).
- **🛡️ Authentic reCAPTCHA Enterprise VM:** Dispatches prompts directly via Chrome DevTools Protocol (`Input.insertText` + `Enter`) into Flow's ProseMirror editor, properly triggering Google reCAPTCHA Enterprise inside the Angular application.
- **💾 Browser-Side Base64 Extraction:** Bypasses cookie and CORS restrictions by extracting generated assets directly inside the user's authenticated Chrome session via `FileReader.readAsDataURL()`.
- **🖥️ Dual Interface:** Full MCP stdio server (JSON-RPC 2.0) + native standalone CLI (`flow.exe status`, `flow.exe image`, `flow.exe video`).

---

## 🏗️ Architecture

```
┌─────────────────────────────────┐
│ AI Coding Agent (Cursor / AGY) │
└────────────────┬────────────────┘
                 │ stdio (JSON-RPC 2.0)
                 ▼
┌─────────────────────────────────┐
│     flow.exe (Native Rust)      │
│  - MCP Stdio Server             │
│  - Standalone CLI Dispatcher    │
│  - Synchronous HTTP Bridge      │
└────────────────┬────────────────┘
                 │ POST /command (HTTP/1.1)
                 ▼
┌─────────────────────────────────┐
│  browser-agent daemon (:8765)   │
└────────────────┬────────────────┘
                 │ Chrome DevTools Protocol (CDP)
                 ▼
┌─────────────────────────────────┐
│   User's Real Google Chrome     │
│   (https://flow.google.com)     │
│   - Google Session & Cookies    │
│   - reCAPTCHA Enterprise VM     │
│   - Free Nano Banana Generations│
└─────────────────────────────────┘
```

---

## 🚀 Quickstart

### 1. Ensure Chrome & Google Flow are Open
Ensure you are logged in to [flow.google.com](https://flow.google.com) in Google Chrome with an open project canvas.

### 2. Run the Daemon
Ensure the local Chrome bridge daemon is running:
```bash
node daemon/src/server.js --unsafe
```

### 3. Run Standalone CLI

```bash
# Check session status, project, and credit tier
bin/flow.exe status

# Generate an image with Nano Banana 2.1 (0 credits)
bin/flow.exe image --prompt "Minimalist Bauhaus composition, 8k" --output-dir ./flow_output

# Generate a video with Omni 1.1 Flash
bin/flow.exe video --prompt "Cinematic drone sweep over cyber metropolis" --duration 4s --output-dir ./flow_output
```

---

## 🛠️ MCP Configuration

Add `google-flow` to your MCP configuration (`mcp_config.json`):

```json
{
  "mcpServers": {
    "google-flow": {
      "command": "C:\\Users\\hashe\\.gemini\\antigravity\\scratch\\google-flow-mcp\\bin\\flow.exe",
      "args": [
        "mcp"
      ]
    }
  }
}
```

---

## 🧰 Available MCP Tools

| Tool | Description | Key Parameters |
|---|---|---|
| `flow_generate_image` | Generate images via Nano Banana 2.1 (0 credits) or Pro | `prompt`, `model`, `aspect_ratio`, `quantity`, `output_dir`, `timeout_seconds` |
| `flow_generate_video` | Generate videos via Omni 1.1 Flash | `prompt`, `model`, `duration`, `resolution`, `aspect_ratio`, `quantity`, `output_dir` |
| `flow_get_status` | Inspect logged-in account, canvas title, URL, and Pro status | none |
| `flow_list_canvas_assets` | List all images and videos currently on the canvas | none |
| `flow_download_asset` | Download any asset CDN URL directly to local disk | `url`, `output_path` |

---

## 📄 License

MIT
