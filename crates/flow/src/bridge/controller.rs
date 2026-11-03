use super::browser_agent::BrowserAgentClient;
use anyhow::{anyhow, Result};
use std::time::SystemTime;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::fs;
use std::path::Path;
use std::thread;
use std::time::Duration;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ImageAsset {
    pub src: String,
    pub width: u64,
    pub height: u64,
    #[serde(default)]
    pub alt: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VideoAsset {
    pub src: String,
    #[serde(default)]
    pub poster: Option<String>,
    #[serde(default)]
    pub duration: Option<f64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SavedFile {
    pub path: String,
    pub size_bytes: usize,
    pub url: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ImageGenerationResult {
    pub success: bool,
    pub prompt: String,
    pub model: String,
    pub ratio: String,
    pub images: Vec<ImageAsset>,
    pub saved_files: Vec<SavedFile>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VideoGenerationResult {
    pub success: bool,
    pub prompt: String,
    pub model: String,
    pub duration: String,
    pub resolution: String,
    pub ratio: String,
    pub videos: Vec<VideoAsset>,
    pub saved_files: Vec<SavedFile>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FlowStatus {
    pub url: String,
    pub title: String,
    pub account: String,
    pub has_pro: bool,
    pub settings_summary: String,
}

pub struct FlowController {
    bridge: BrowserAgentClient,
}

impl FlowController {
    pub fn new() -> Self {
        Self {
            bridge: BrowserAgentClient::new(),
        }
    }

    pub fn ensure_ready(&self) -> Result<()> {
        self.bridge.ensure_flow_tab()?;
        thread::sleep(Duration::from_millis(800));

        let script = r#"
            (() => {
                if (window.location.href.includes('/tools')) {
                    window.location.href = window.location.href.replace(/\/tools.*$/, '');
                    return true;
                }
                if (window.location.href.includes('/project/')) return false;
                const newProjBtn = Array.from(document.querySelectorAll('button')).find(b => 
                    b.innerText?.includes('New project') || b.getAttribute('aria-label')?.includes('New project')
                );
                if (newProjBtn) {
                    newProjBtn.click();
                    return true;
                }
                const firstProj = document.querySelector('a[href*="/project/"]');
                if (firstProj) {
                    firstProj.click();
                    return true;
                }
                return false;
            })()
        "#;
        let res = self.bridge.evaluate(script)?;
        if res.as_bool().unwrap_or(false) {
            thread::sleep(Duration::from_millis(2000));
        }
        Ok(())
    }

    pub fn open_settings(&self) -> Result<()> {
        let script = r#"
            (() => {
                const overlay = document.querySelector('.cdk-overlay-container');
                if (overlay && overlay.innerText.includes('Generating will use')) return true;
                const btn = document.querySelector('button[aria-label="Settings trigger"]');
                if (btn) btn.click();
                return true;
            })()
        "#;
        self.bridge.evaluate(script)?;
        thread::sleep(Duration::from_millis(400));
        Ok(())
    }

    pub fn close_settings(&self) -> Result<()> {
        let script = r#"
            (() => {
                const backdrop = document.querySelector('.cdk-overlay-backdrop');
                if (backdrop) backdrop.click();
                return true;
            })()
        "#;
        let _ = self.bridge.evaluate(script);
        thread::sleep(Duration::from_millis(300));
        Ok(())
    }

    pub fn set_mode(&self, mode: &str) -> Result<()> {
        self.open_settings()?;
        let script = format!(
            r#"
            (() => {{
                const target = "{}";
                const btn = Array.from(document.querySelectorAll('.cdk-overlay-container button')).find(b => 
                    b.innerText?.trim().toLowerCase().includes(target.toLowerCase())
                );
                if (btn) {{
                    btn.click();
                    return true;
                }}
                return false;
            }})()
            "#,
            mode
        );
        self.bridge.evaluate(&script)?;
        thread::sleep(Duration::from_millis(300));
        Ok(())
    }

    pub fn set_ratio(&self, ratio: &str) -> Result<()> {
        self.open_settings()?;
        let script = format!(
            r#"
            (() => {{
                const target = "{}";
                const btn = Array.from(document.querySelectorAll('.cdk-overlay-container button')).find(b => 
                    b.innerText?.includes(target)
                );
                if (btn) {{
                    btn.click();
                    return true;
                }}
                return false;
            }})()
            "#,
            ratio
        );
        self.bridge.evaluate(&script)?;
        thread::sleep(Duration::from_millis(300));
        Ok(())
    }

    pub fn set_quantity(&self, qty: &str) -> Result<()> {
        self.open_settings()?;
        let formatted = if qty.starts_with('x') {
            qty.to_string()
        } else {
            format!("x{}", qty)
        };
        let script = format!(
            r#"
            (() => {{
                const target = "{}";
                const btn = Array.from(document.querySelectorAll('.cdk-overlay-container button')).find(b => 
                    b.innerText?.trim() === target
                );
                if (btn) {{
                    btn.click();
                    return true;
                }}
                return false;
            }})()
            "#,
            formatted
        );
        self.bridge.evaluate(&script)?;
        thread::sleep(Duration::from_millis(300));
        Ok(())
    }

    pub fn select_model(&self, model: &str) -> Result<()> {
        self.open_settings()?;
        let trigger_script = r#"
            (() => {
                const btn = document.querySelector('button[aria-label="Select model family"]');
                if (btn) { btn.click(); return true; }
                return false;
            })()
        "#;
        self.bridge.evaluate(trigger_script)?;
        thread::sleep(Duration::from_millis(400));

        let select_script = format!(
            r#"
            (() => {{
                const target = "{}";
                const menuPanes = Array.from(document.querySelectorAll('.cdk-overlay-pane'));
                const lastPane = menuPanes[menuPanes.length - 1];
                if (!lastPane) return false;
                const items = Array.from(lastPane.querySelectorAll('button, [role="menuitem"], .mdc-list-item, div'));
                const match = items.find(el => el.innerText?.toLowerCase().includes(target.toLowerCase()));
                if (match) {{
                    match.click();
                    return true;
                }}
                return false;
            }})()
            "#,
            model
        );
        self.bridge.evaluate(&select_script)?;
        thread::sleep(Duration::from_millis(300));
        Ok(())
    }

    pub fn set_duration(&self, duration: &str) -> Result<()> {
        self.open_settings()?;
        let formatted = if duration.ends_with('s') {
            duration.to_string()
        } else {
            format!("{}s", duration)
        };
        let script = format!(
            r#"
            (() => {{
                const target = "{}";
                const btn = Array.from(document.querySelectorAll('.cdk-overlay-container button')).find(b => 
                    b.innerText?.trim() === target
                );
                if (btn) {{
                    btn.click();
                    return true;
                }}
                return false;
            }})()
            "#,
            formatted
        );
        self.bridge.evaluate(&script)?;
        thread::sleep(Duration::from_millis(300));
        Ok(())
    }

    pub fn set_resolution(&self, resolution: &str) -> Result<()> {
        self.open_settings()?;
        let script = format!(
            r#"
            (() => {{
                const target = "{}";
                const btn = Array.from(document.querySelectorAll('.cdk-overlay-container button')).find(b => 
                    b.innerText?.trim() === target
                );
                if (btn) {{
                    btn.click();
                    return true;
                }}
                return false;
            }})()
            "#,
            resolution
        );
        self.bridge.evaluate(&script)?;
        thread::sleep(Duration::from_millis(300));
        Ok(())
    }

    pub fn type_prompt_and_submit(&self, prompt: &str) -> Result<()> {
        let focus_script = r#"
            (() => {
                const editor = document.querySelector('div.ProseMirror[contenteditable="true"]');
                if (!editor) throw new Error('Google Flow prompt editor not found');
                editor.focus();
                document.execCommand('selectAll', false, null);
                return true;
            })()
        "#;
        self.bridge.evaluate(focus_script)?;

        // Fast text insertion via CDP
        self.bridge.cdp("Input.insertText", json!({ "text": prompt }))?;
        thread::sleep(Duration::from_millis(300));

        self.close_settings()?;

        // Focus editor again to ensure key event targets the editor
        let refocus_script = r#"
            (() => {
                const editor = document.querySelector('div.ProseMirror');
                if (editor) editor.focus();
                return true;
            })()
        "#;
        self.bridge.evaluate(refocus_script)?;

        // Dispatch Enter key via CDP
        self.bridge
            .cdp(
                "Input.dispatchKeyEvent",
                json!({
                    "type": "rawKeyDown",
                    "windowsVirtualKeyCode": 13,
                    "key": "Enter",
                    "code": "Enter",
                    "text": "\r"
                }),
            )
            ?;

        self.bridge
            .cdp(
                "Input.dispatchKeyEvent",
                json!({
                    "type": "keyUp",
                    "windowsVirtualKeyCode": 13,
                    "key": "Enter",
                    "code": "Enter"
                }),
            )
            ?;

        thread::sleep(Duration::from_millis(1000));
        Ok(())
    }

    pub fn generate_image(
        &self,
        prompt: &str,
        model: &str,
        ratio: &str,
        quantity: &str,
        timeout_secs: u64,
        output_dir: Option<&Path>,
    ) -> Result<ImageGenerationResult> {
        self.ensure_ready()?;
        self.set_mode("Image")?;
        self.set_ratio(ratio)?;
        self.set_quantity(quantity)?;
        if !model.is_empty() {
            self.select_model(model)?;
        }

        // Snapshot existing images
        let existing_script = r#"
            (() => {
                return Array.from(document.querySelectorAll('img'))
                    .map(i => i.src)
                    .filter(s => s.includes('flow-content.google'));
            })()
        "#;
        let existing_val = self.bridge.evaluate(existing_script)?;
        let existing_set: Vec<String> = serde_json::from_value(existing_val).unwrap_or_default();

        eprintln!("[flow] Submitting image prompt: \"{}\"...", prompt);
        self.type_prompt_and_submit(prompt)?;

        let start = std::time::Instant::now();
        let max_dur = Duration::from_secs(timeout_secs);

        while start.elapsed() < max_dur {
            let poll_script = r#"
                (() => {
                    const text = document.body.innerText;
                    const hasFailed = text.includes('failed to generate') || text.includes('Sorry, this image failed');
                    const percent = (text.match(/\b\d{1,3}%/g) || [])[0] || null;

                    const currentImages = Array.from(document.querySelectorAll('img'))
                        .map(img => ({
                            src: img.src,
                            width: img.naturalWidth || img.width,
                            height: img.naturalHeight || img.height,
                            alt: img.alt || null
                        }))
                        .filter(img => img.src.includes('flow-content.google'));

                    return {
                        hasFailed,
                        percent,
                        currentImages
                    };
                })()
            "#;

            let poll_val = self.bridge.evaluate(poll_script)?;
            if let Some(failed) = poll_val.get("hasFailed").and_then(|v| v.as_bool()) {
                if failed {
                    return Err(anyhow!("Google Flow reported: Sorry, this image failed to generate."));
                }
            }

            if let Some(arr) = poll_val.get("currentImages").and_then(|v| v.as_array()) {
                let mut new_images = Vec::new();
                for img_obj in arr {
                    if let Ok(asset) = serde_json::from_value::<ImageAsset>(img_obj.clone()) {
                        if !existing_set.contains(&asset.src) {
                            new_images.push(asset);
                        }
                    }
                }

                if !new_images.is_empty() {
                    let mut saved_files = Vec::new();
                    if let Some(out_dir) = output_dir {
                        fs::create_dir_all(out_dir)?;
                        for (idx, img) in new_images.iter().enumerate() {
                            let ts = SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).map(|d| d.as_millis()).unwrap_or(0);
                            let filename = format!("flow_{}_{}.png", ts, idx + 1);
                            let file_path = out_dir.join(&filename);
                            if let Ok(bytes) = self.download_bytes(&img.src) {
                                let len = bytes.len();
                                fs::write(&file_path, bytes)?;
                                saved_files.push(SavedFile {
                                    path: file_path.to_string_lossy().to_string(),
                                    size_bytes: len,
                                    url: img.src.clone(),
                                });
                            }
                        }
                    }

                    return Ok(ImageGenerationResult {
                        success: true,
                        prompt: prompt.to_string(),
                        model: model.to_string(),
                        ratio: ratio.to_string(),
                        images: new_images,
                        saved_files,
                    });
                }
            }

            thread::sleep(Duration::from_millis(2000));
        }

        Err(anyhow!("Image generation timed out after {}s", timeout_secs))
    }

    pub fn generate_video(
        &self,
        prompt: &str,
        model: &str,
        duration: &str,
        resolution: &str,
        ratio: &str,
        quantity: &str,
        timeout_secs: u64,
        output_dir: Option<&Path>,
    ) -> Result<VideoGenerationResult> {
        self.ensure_ready()?;
        self.set_mode("Video")?;
        self.set_ratio(ratio)?;
        self.set_quantity(quantity)?;
        self.set_duration(duration)?;
        self.set_resolution(resolution)?;
        if !model.is_empty() {
            self.select_model(model)?;
        }

        // Snapshot existing videos
        let existing_script = r#"
            (() => {
                return Array.from(document.querySelectorAll('video'))
                    .map(v => v.src || Array.from(v.querySelectorAll('source')).map(s => s.src).join(''))
                    .filter(s => s.length > 0);
            })()
        "#;
        let existing_val = self.bridge.evaluate(existing_script)?;
        let existing_set: Vec<String> = serde_json::from_value(existing_val).unwrap_or_default();

        eprintln!("[flow] Submitting video prompt: \"{}\"...", prompt);
        self.type_prompt_and_submit(prompt)?;

        let start = std::time::Instant::now();
        let max_dur = Duration::from_secs(timeout_secs);

        while start.elapsed() < max_dur {
            let poll_script = r#"
                (() => {
                    const text = document.body.innerText;
                    const hasFailed = text.includes('failed to generate') || text.includes('Sorry, this video failed');
                    const percent = (text.match(/\b\d{1,3}%/g) || [])[0] || null;

                    const currentVideos = Array.from(document.querySelectorAll('video'))
                        .map(v => ({
                            src: v.src || Array.from(v.querySelectorAll('source')).map(s => s.src)[0] || '',
                            poster: v.poster || null,
                            duration: v.duration || null
                        }))
                        .filter(v => v.src && (v.src.includes('flow.google.com/asb') || v.src.includes('flow-content.google') || v.src.startsWith('blob:')));

                    return {
                        hasFailed,
                        percent,
                        currentVideos
                    };
                })()
            "#;

            let poll_val = self.bridge.evaluate(poll_script)?;
            if let Some(failed) = poll_val.get("hasFailed").and_then(|v| v.as_bool()) {
                if failed {
                    return Err(anyhow!("Google Flow reported: Sorry, this video failed to generate."));
                }
            }

            if let Some(arr) = poll_val.get("currentVideos").and_then(|v| v.as_array()) {
                let mut new_videos = Vec::new();
                for vid_obj in arr {
                    if let Ok(asset) = serde_json::from_value::<VideoAsset>(vid_obj.clone()) {
                        if !asset.src.is_empty() && !existing_set.contains(&asset.src) {
                            new_videos.push(asset);
                        }
                    }
                }

                if !new_videos.is_empty() {
                    let mut saved_files = Vec::new();
                    if let Some(out_dir) = output_dir {
                        fs::create_dir_all(out_dir)?;
                        for (idx, vid) in new_videos.iter().enumerate() {
                            let ts = SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).map(|d| d.as_millis()).unwrap_or(0);
                            let filename = format!("flow_video_{}_{}.mp4", ts, idx + 1);
                            let file_path = out_dir.join(&filename);
                            if let Ok(bytes) = self.download_bytes(&vid.src) {
                                let len = bytes.len();
                                fs::write(&file_path, bytes)?;
                                saved_files.push(SavedFile {
                                    path: file_path.to_string_lossy().to_string(),
                                    size_bytes: len,
                                    url: vid.src.clone(),
                                });
                            }
                        }
                    }

                    return Ok(VideoGenerationResult {
                        success: true,
                        prompt: prompt.to_string(),
                        model: model.to_string(),
                        duration: duration.to_string(),
                        resolution: resolution.to_string(),
                        ratio: ratio.to_string(),
                        videos: new_videos,
                        saved_files,
                    });
                }
            }

            thread::sleep(Duration::from_millis(3000));
        }

        Err(anyhow!("Video generation timed out after {}s", timeout_secs))
    }

    pub fn get_status(&self) -> Result<FlowStatus> {
        self.ensure_ready()?;
        let script = r#"
            (() => {
                const text = document.body.innerText;
                const projectTitle = document.querySelector('input.editable-text-input')?.value || document.title;
                const accountBtn = document.querySelector('[aria-label*="Google Account"]');
                const account = accountBtn?.getAttribute('aria-label') || 'Google Account Active';
                const settingsText = document.querySelector('.settings-trigger-button')?.innerText || '';
                const hasPro = text.includes('PRO');

                return {
                    url: window.location.href,
                    title: projectTitle,
                    account: account,
                    has_pro: hasPro,
                    settings_summary: settingsText
                };
            })()
        "#;
        let res = self.bridge.evaluate(script)?;
        let status: FlowStatus = serde_json::from_value(res)?;
        Ok(status)
    }

    pub fn get_canvas_assets(&self) -> Result<Value> {
        self.ensure_ready()?;
        let script = r#"
            (() => {
                const imgs = Array.from(document.querySelectorAll('img'))
                    .filter(i => i.src.includes('flow-content.google'))
                    .map(i => ({
                        type: 'image',
                        src: i.src,
                        alt: i.alt || null,
                        width: i.naturalWidth || i.width,
                        height: i.naturalHeight || i.height
                    }));

                const videos = Array.from(document.querySelectorAll('video'))
                    .filter(v => (v.src && (v.src.includes('flow-content.google') || v.src.includes('flow.google.com/asb'))) || v.querySelector('source'))
                    .map(v => ({
                        type: 'video',
                        src: v.src || Array.from(v.querySelectorAll('source')).map(s => s.src)[0] || '',
                        poster: v.poster || null,
                        duration: v.duration || null
                    }));

                return {
                    images_count: imgs.length,
                    videos_count: videos.length,
                    images: imgs,
                    videos: videos
                };
            })()
        "#;
        let res = self.bridge.evaluate(script)?;
        Ok(res)
    }

    pub fn download_bytes(&self, url: &str) -> Result<Vec<u8>> {
        let script = format!(
            r#"
            (async () => {{
                try {{
                    const res = await fetch("{}");
                    const blob = await res.blob();
                    return new Promise((resolve, reject) => {{
                        const reader = new FileReader();
                        reader.onloadend = () => {{
                            const base64data = reader.result.split(',')[1];
                            resolve(base64data);
                        }};
                        reader.onerror = reject;
                        reader.readAsDataURL(blob);
                    }});
                }} catch (e) {{
                    return null;
                }}
            }})()
            "#,
            url
        );
        let val = self.bridge.evaluate(&script)?;
        let b64 = val
            .as_str()
            .ok_or_else(|| anyhow!("Failed to download asset via Chrome session"))?;
        let bytes = base64::Engine::decode(&base64::engine::general_purpose::STANDARD, b64)?;
        Ok(bytes)
    }
}
