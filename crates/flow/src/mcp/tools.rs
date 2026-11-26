use super::protocol::ToolDefinition;
use serde_json::json;

pub fn get_available_tools() -> Vec<ToolDefinition> {
    vec![
        ToolDefinition {
            name: "flow_generate_image".to_string(),
            description: "Generate high-resolution images in Google Flow using Nano Banana 2.1 (0 credits) or Nano Banana Pro via user's authenticated Google Account session.".to_string(),
            input_schema: json!({
                "type": "object",
                "properties": {
                    "prompt": {
                        "type": "string",
                        "description": "Rich descriptive prompt detailing subject, style, composition, lighting, camera angle, and atmosphere.",
                        "minLength": 1
                    },
                    "model": {
                        "type": "string",
                        "description": "Model family: 'Nano Banana 2.1' (default, free 0 credits) or 'Nano Banana Pro'.",
                        "default": "Nano Banana 2.1"
                    },
                    "aspect_ratio": {
                        "type": "string",
                        "description": "Aspect ratio: '16:9' (cinematic landscape), '1:1' (square), '9:16' (vertical/portrait), '4:3', '3:4'.",
                        "enum": ["16:9", "1:1", "9:16", "4:3", "3:4"],
                        "default": "16:9"
                    },
                    "quantity": {
                        "type": "string",
                        "description": "Number of variations to generate: 'x1' (default), 'x2', 'x3', 'x4'.",
                        "enum": ["x1", "x2", "x3", "x4"],
                        "default": "x1"
                    },
                    "output_dir": {
                        "type": "string",
                        "description": "Local directory path to automatically download and persist output PNG files (default: './flow_output')."
                    },
                    "timeout_seconds": {
                        "type": "integer",
                        "description": "Max wait time in seconds (default: 90).",
                        "default": 90
                    }
                },
                "required": ["prompt"]
            }),
        },
        ToolDefinition {
            name: "flow_generate_video".to_string(),
            description: "Generate cinematic AI video in Google Flow using Omni 1.1 Flash via user's authenticated Google Account credits.".to_string(),
            input_schema: json!({
                "type": "object",
                "properties": {
                    "prompt": {
                        "type": "string",
                        "description": "Cinematic prompt detailing camera motion, character movement, lighting dynamics, and atmosphere.",
                        "minLength": 1
                    },
                    "model": {
                        "type": "string",
                        "description": "Video model: 'Omni 1.1 Flash' (default).",
                        "default": "Omni 1.1 Flash"
                    },
                    "duration": {
                        "type": "string",
                        "description": "Video length: '4s' (default), '6s', '8s', '10s'.",
                        "enum": ["4s", "6s", "8s", "10s"],
                        "default": "4s"
                    },
                    "resolution": {
                        "type": "string",
                        "description": "Video resolution: '720p' (default) or '360p'.",
                        "enum": ["720p", "360p"],
                        "default": "720p"
                    },
                    "aspect_ratio": {
                        "type": "string",
                        "description": "Aspect ratio: '16:9' (landscape, default) or '9:16' (vertical).",
                        "enum": ["16:9", "9:16"],
                        "default": "16:9"
                    },
                    "quantity": {
                        "type": "string",
                        "description": "Quantity variations: 'x1' (default), 'x2'.",
                        "enum": ["x1", "x2"],
                        "default": "x1"
                    },
                    "output_dir": {
                        "type": "string",
                        "description": "Local directory path to download the generated MP4 video (default: './flow_output')."
                    },
                    "timeout_seconds": {
                        "type": "integer",
                        "description": "Max wait time in seconds (default: 180).",
                        "default": 180
                    }
                },
                "required": ["prompt"]
            }),
        },
        ToolDefinition {
            name: "flow_get_status".to_string(),
            description: "Inspect Google Flow session status, logged-in Google account, active project title, and canvas state.".to_string(),
            input_schema: json!({
                "type": "object",
                "properties": {}
            }),
        },
        ToolDefinition {
            name: "flow_list_canvas_assets".to_string(),
            description: "List all generated images and videos currently on the Google Flow canvas with their dimensions and CDN URLs.".to_string(),
            input_schema: json!({
                "type": "object",
                "properties": {}
            }),
        },
        ToolDefinition {
            name: "flow_download_asset".to_string(),
            description: "Download any Google Flow media asset directly to local disk.".to_string(),
            input_schema: json!({
                "type": "object",
                "properties": {
                    "url": {
                        "type": "string",
                        "description": "Direct asset URL from Google Flow."
                    },
                    "output_path": {
                        "type": "string",
                        "description": "Local destination file path."
                    }
                },
                "required": ["url", "output_path"]
            }),
        },
        ToolDefinition {
            name: "flow_submit_image".to_string(),
            description: "Submit an image generation prompt to Google Flow WITHOUT waiting for render. Returns a job_id immediately so multiple prompts can be queued back-to-back and collected later with flow_collect.".to_string(),
            input_schema: json!({
                "type": "object",
                "properties": {
                    "prompt": { "type": "string", "minLength": 1, "description": "Image prompt." },
                    "model": { "type": "string", "default": "Nano Banana 2.1", "description": "Image model ('Nano Banana 2.1' or 'Nano Banana Pro')." },
                    "aspect_ratio": { "type": "string", "enum": ["16:9", "1:1", "9:16", "4:3", "3:4"], "default": "16:9" },
                    "quantity": { "type": "string", "enum": ["x1", "x2", "x3", "x4"], "default": "x1" }
                },
                "required": ["prompt"]
            }),
        },
        ToolDefinition {
            name: "flow_submit_video".to_string(),
            description: "Submit a video generation prompt to Google Flow WITHOUT waiting for render. Aborts before submit if any setting fails (no credits spent). Collect results with flow_collect.".to_string(),
            input_schema: json!({
                "type": "object",
                "properties": {
                    "prompt": { "type": "string", "minLength": 1, "description": "Video prompt." },
                    "model": { "type": "string", "default": "Omni 1.1 Flash" },
                    "duration": { "type": "string", "enum": ["4s", "6s", "8s", "10s"], "default": "4s" },
                    "resolution": { "type": "string", "enum": ["720p", "360p"], "default": "720p" },
                    "aspect_ratio": { "type": "string", "enum": ["16:9", "9:16"], "default": "16:9" },
                    "quantity": { "type": "string", "enum": ["x1", "x2"], "default": "x1" }
                },
                "required": ["prompt"]
            }),
        },
        ToolDefinition {
            name: "flow_collect".to_string(),
            description: "Check or wait for previously submitted flow_submit_image / flow_submit_video jobs and download their generated files.".to_string(),
            input_schema: json!({
                "type": "object",
                "properties": {
                    "job_ids": {
                        "type": "array",
                        "items": { "type": "string" },
                        "description": "Job IDs to collect. Omit to collect all pending jobs."
                    },
                    "output_dir": {
                        "type": "string",
                        "description": "Local directory to save downloaded assets (default: './flow_output')."
                    },
                    "wait": {
                        "type": "boolean",
                        "default": true,
                        "description": "If true (default), wait up to timeout_seconds for all requested jobs; if false, return current status immediately."
                    },
                    "timeout_seconds": {
                        "type": "integer",
                        "default": 120,
                        "description": "Max wait time in seconds when wait=true."
                    }
                }
            }),
        },
    ]
}
