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
    ]
}
