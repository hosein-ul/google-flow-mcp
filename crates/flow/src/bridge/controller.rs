use super::browser_agent::BrowserAgentClient;
use anyhow::{anyhow, Result};
use serde::{de::DeserializeOwned, Deserialize, Serialize};
use serde_json::{json, Value};
use std::fs;
use std::path::Path;
use std::thread;
use std::time::{Duration, Instant, SystemTime};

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
    pub requested: usize,
    pub images: Vec<ImageAsset>,
    pub saved_files: Vec<SavedFile>,
    #[serde(default)]
    pub warnings: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VideoGenerationResult {
    pub success: bool,
    pub prompt: String,
    pub model: String,
    pub duration: String,
    pub resolution: String,
    pub ratio: String,
    pub requested: usize,
    pub videos: Vec<VideoAsset>,
    pub saved_files: Vec<SavedFile>,
    #[serde(default)]
    pub warnings: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FlowStatus {
    pub url: String,
    pub title: String,
    pub account: String,
    pub has_pro: bool,
    pub settings_summary: String,
}

/// Settings requested for a single generation. `None` = leave untouched.
#[derive(Debug, Default, Clone)]
pub struct GenSettings<'a> {
    pub mode: &'a str,
    pub ratio: &'a str,
    pub quantity: &'a str,
    pub model: &'a str,
    pub duration: Option<&'a str>,
    pub resolution: Option<&'a str>,
}

/// Hosts we are willing to fetch from inside the authenticated Chrome session.
const ALLOWED_HOST_SUFFIXES: &[&str] = &[
    "flow-content.google",
    "flow.google.com",
    "labs.google",
    "googleusercontent.com",
    "storage.googleapis.com",
];

/// Encode any Rust string as a safe JavaScript string literal.
fn js_str(s: &str) -> String {
    serde_json::to_string(s).unwrap_or_else(|_| "\"\"".to_string())
}

fn parse_qty(q: &str) -> usize {
    q.trim_start_matches('x')
        .trim_start_matches('X')
        .parse::<usize>()
        .ok()
        .filter(|n| *n >= 1)
        .unwrap_or(1)
}

/// Validate that a URL is allowed for in-browser download.
pub fn validate_asset_url(url: &str) -> Result<()> {
    if url.starts_with("blob:https://flow.google.com") || url.starts_with("blob:https://labs.google") {
        return Ok(());
    }
    let rest = url
        .strip_prefix("https://")
        .ok_or_else(|| anyhow!("Refusing to fetch '{}': only https:// Google Flow asset URLs are allowed", url))?;
    let host = rest.split(|c| c == '/' || c == '?' || c == '#').next().unwrap_or("");
    let host = host.split('@').last().unwrap_or(host).split(':').next().unwrap_or(host);
    if ALLOWED_HOST_SUFFIXES
        .iter()
        .any(|s| host == *s || host.ends_with(&format!(".{}", s)))
    {
        Ok(())
    } else {
        Err(anyhow!("Refusing to fetch from untrusted host '{}'", host))
    }
}

const JS_IS_READY: &str = r#"
(() => !!document.querySelector('div.ProseMirror[contenteditable="true"]')
        && window.location.href.includes('/project/'))()
"#;

/// Counts failure banners and lists generated assets. `%KIND%` is replaced by image|video.
const JS_POLL_IMAGE: &str = r#"
(() => {
  const t = document.body.innerText;
  const fails = (t.match(/failed to generate|Sorry, this (?:image|video) failed/g) || []).length;
  const items = Array.from(document.querySelectorAll('img'))
    .filter(i => (i.src.includes('flow-content.google') || i.src.includes('flow.google.com/asb')) && i.complete && (i.naturalWidth || i.width) >= 128)
    .map(i => ({ src: i.src, width: i.naturalWidth || i.width, height: i.naturalHeight || i.height, alt: i.alt || null }));
  return { fails, items };
})()
"#;

const JS_POLL_VIDEO: &str = r#"
(() => {
  const t = document.body.innerText;
  const fails = (t.match(/failed to generate|Sorry, this (?:image|video) failed/g) || []).length;
  const items = Array.from(document.querySelectorAll('video'))
    .map(v => ({
      src: v.src || Array.from(v.querySelectorAll('source')).map(s => s.src)[0] || '',
      poster: v.poster || null,
      duration: Number.isFinite(v.duration) ? v.duration : null
    }))
    .filter(v => v.src && (v.src.includes('flow.google.com/asb') || v.src.includes('flow-content.google') || v.src.startsWith('blob:')));
  return { fails, items };
})()
"#;

/// One-shot, self-verifying settings applicator. Runs inside the Flow tab and
/// returns { applied: {...}, failed: [...], notes: [...] }.
const JS_APPLY_SETTINGS: &str = r#"
(async (cfg) => {
  const sleep = ms => new Promise(r => setTimeout(r, ms));
  const waitFor = async (fn, ms = 2500) => {
    const t0 = Date.now();
    while (Date.now() - t0 < ms) { const v = fn(); if (v) return v; await sleep(60); }
    return null;
  };
  const overlay = () => document.querySelector('.cdk-overlay-container');
  const panelOpen = () => (overlay()?.innerText || '').includes('Generating will use');
  const openPanel = async () => {
    if (panelOpen()) return true;
    document.querySelector('button[aria-label="Settings trigger"]')?.click();
    return !!(await waitFor(panelOpen));
  };
  const btns = () => Array.from(document.querySelectorAll('.cdk-overlay-container button'));
  const clickWhere = async (pred) => {
    if (!(await openPanel())) return false;
    const b = btns().find(pred);
    if (!b) return false;
    b.click();
    await sleep(90);
    return true;
  };
  const out = { applied: {}, failed: [], notes: [] };
  const rec = (k, ok) => { out.applied[k] = ok; if (!ok) out.failed.push(k); };

  rec('mode', await clickWhere(b => (b.innerText || '').trim().toLowerCase().includes(cfg.mode.toLowerCase())));
  rec('ratio', await clickWhere(b => (b.innerText || '').includes(cfg.ratio)));
  rec('quantity', await clickWhere(b => (b.innerText || '').trim() === cfg.quantity));
  if (cfg.duration) rec('duration', await clickWhere(b => (b.innerText || '').trim() === cfg.duration));
  if (cfg.resolution) rec('resolution', await clickWhere(b => (b.innerText || '').trim() === cfg.resolution));

  if (cfg.model) {
    let ok = false;
    await openPanel();
    const trig = document.querySelector('button[aria-label="Select model family"]');
    const want = cfg.model.toLowerCase();
    if (trig && (trig.innerText || '').toLowerCase().includes(want)) {
      ok = true; // already selected
    } else if (trig) {
      trig.click();
      await sleep(150);
      const panes = Array.from(document.querySelectorAll('.cdk-overlay-pane'));
      const pane = panes[panes.length - 1];
      if (pane) {
        const cands = Array.from(pane.querySelectorAll('*'))
          .filter(el => (el.innerText || '').toLowerCase().includes(want));
        // prefer the innermost (shortest text) match, then climb to its clickable ancestor
        cands.sort((a, b) => (a.innerText || '').length - (b.innerText || '').length);
        const hit = cands[0];
        if (hit) {
          (hit.closest('button,[role="menuitem"],[role="option"],.mdc-list-item') || hit).click();
          ok = true;
          await sleep(150);
          const t2 = document.querySelector('button[aria-label="Select model family"]');
          if (t2 && !(t2.innerText || '').toLowerCase().includes(want)) {
            out.notes.push('model clicked but trigger label is "' + (t2.innerText || '').trim() + '" (could not confirm)');
          }
        }
      }
    }
    rec('model', ok);
  }
  return out;
})(%CFG%)
"#;

pub struct FlowController {
    bridge: BrowserAgentClient,
}

impl FlowController {
    pub fn new() -> Self {
        Self {
            bridge: BrowserAgentClient::new(),
        }
    }

    /// Make sure a Flow tab is focused. When `create_if_missing` is true we also
    /// navigate into (or create) a project and wait until the editor is ready;
    /// read-only callers pass false so they never mutate the user's workspace.
    pub fn ensure_ready(&self, create_if_missing: bool) -> Result<()> {
        self.bridge.ensure_flow_tab()?;
        if !create_if_missing {
            return Ok(());
        }

        if self.is_ready() {
            return Ok(());
        }

        let script = r#"
            (() => {
                if (window.location.href.includes('/project/')) return false;
                if (window.location.href.includes('/tools')) {
                    window.location.href = window.location.href.replace(/\/tools.*$/, '');
                    return true;
                }
                const newProjBtn = Array.from(document.querySelectorAll('button')).find(b =>
                    b.innerText?.includes('New project') || b.getAttribute('aria-label')?.includes('New project')
                );
                if (newProjBtn) { newProjBtn.click(); return true; }
                const firstProj = document.querySelector('a[href*="/project/"]');
                if (firstProj) { firstProj.click(); return true; }
                return false;
            })()
        "#;
        // Landing pages may need a moment to render their buttons.
        let start = Instant::now();
        let mut acted = false;
        while start.elapsed() < Duration::from_secs(25) {
            if self.is_ready() {
                return Ok(());
            }
            if !acted {
                if let Ok(v) = self.bridge.evaluate(script) {
                    acted = v.as_bool().unwrap_or(false);
                }
            }
            thread::sleep(Duration::from_millis(300));
        }
        Err(anyhow!(
            "Google Flow project editor did not become ready within 25s (not signed in, or an unexpected page / challenge is showing?)"
        ))
    }

    fn is_ready(&self) -> bool {
        self.bridge
            .evaluate(JS_IS_READY)
            .map(|v| v.as_bool().unwrap_or(false))
            .unwrap_or(false)
    }

    /// Apply every setting in a single in-page round trip and verify the result.
    /// Returns the list of settings that could not be applied plus informational notes.
    fn apply_settings(&self, s: &GenSettings) -> Result<(Vec<String>, Vec<String>)> {
        let cfg = json!({
            "mode": s.mode,
            "ratio": s.ratio,
            "quantity": if s.quantity.starts_with('x') { s.quantity.to_string() } else { format!("x{}", s.quantity) },
            "model": s.model,
            "duration": s.duration.map(|d| if d.ends_with('s') { d.to_string() } else { format!("{}s", d) }),
            "resolution": s.resolution,
        });
        let script = JS_APPLY_SETTINGS.replace("%CFG%", &cfg.to_string());
        let res = self.bridge.evaluate(&script)?;
        let failed = res
            .get("failed")
            .and_then(|v| v.as_array())
            .map(|a| a.iter().filter_map(|x| x.as_str().map(String::from)).collect())
            .unwrap_or_default();
        let notes = res
            .get("notes")
            .and_then(|v| v.as_array())
            .map(|a| a.iter().filter_map(|x| x.as_str().map(String::from)).collect())
            .unwrap_or_default();
        Ok((failed, notes))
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
        self.bridge.cdp("Input.insertText", json!({ "text": prompt }))?;
        thread::sleep(Duration::from_millis(120));

        // Close the settings overlay (if open) and re-focus the editor in one trip.
        let refocus_script = r#"
            (() => {
                const backdrop = document.querySelector('.cdk-overlay-backdrop');
                if (backdrop) backdrop.click();
                const editor = document.querySelector('div.ProseMirror');
                if (editor) editor.focus();
                return true;
            })()
        "#;
        self.bridge.evaluate(refocus_script)?;
        thread::sleep(Duration::from_millis(120));

        self.bridge.cdp(
            "Input.dispatchKeyEvent",
            json!({
                "type": "rawKeyDown",
                "windowsVirtualKeyCode": 13,
                "key": "Enter",
                "code": "Enter",
                "text": "\r"
            }),
        )?;
        self.bridge.cdp(
            "Input.dispatchKeyEvent",
            json!({
                "type": "keyUp",
                "windowsVirtualKeyCode": 13,
                "key": "Enter",
                "code": "Enter"
            }),
        )?;
        Ok(())
    }

    /// Poll the page until `want` new assets exist, a new failure banner appears,
    /// or the timeout elapses. If at least one asset is present and the set stops
    /// growing for `settle`, return what we have.
    fn wait_for_new<T: DeserializeOwned>(
        &self,
        poll_script: &str,
        src_of: impl Fn(&T) -> &str,
        existing: &[String],
        base_fails: u64,
        want: usize,
        timeout: Duration,
        poll_every: Duration,
        settle: Duration,
        what: &str,
    ) -> Result<(Vec<T>, Vec<String>)> {
        let start = Instant::now();
        let mut last_len = 0usize;
        let mut last_change = Instant::now();
        let mut warnings = Vec::new();

        while start.elapsed() < timeout {
            let v = self.bridge.evaluate(poll_script)?;
            let fails = v.get("fails").and_then(|x| x.as_u64()).unwrap_or(0);
            let items: Vec<T> = v
                .get("items")
                .and_then(|x| x.as_array())
                .map(|a| {
                    a.iter()
                        .filter_map(|o| serde_json::from_value::<T>(o.clone()).ok())
                        .collect()
                })
                .unwrap_or_default();

            let mut seen = std::collections::HashSet::new();
            let new_items: Vec<T> = items
                .into_iter()
                .filter(|a| {
                    let s = src_of(a);
                    !s.is_empty() && !existing.iter().any(|e| e == s) && seen.insert(s.to_string())
                })
                .collect();

            if new_items.len() != last_len {
                last_len = new_items.len();
                last_change = Instant::now();
            }

            if new_items.len() >= want {
                return Ok((new_items, warnings));
            }
            if fails > base_fails {
                if new_items.is_empty() {
                    return Err(anyhow!("Google Flow reported that the {} failed to generate.", what));
                }
                warnings.push(format!(
                    "Flow reported a failure; returning {} of {} requested {}(s).",
                    new_items.len(),
                    want,
                    what
                ));
                return Ok((new_items, warnings));
            }
            if !new_items.is_empty() && last_change.elapsed() >= settle {
                warnings.push(format!(
                    "Only {} of {} requested {}(s) appeared before results stopped changing.",
                    new_items.len(),
                    want,
                    what
                ));
                return Ok((new_items, warnings));
            }
            thread::sleep(poll_every);
        }
        Err(anyhow!("{} generation timed out after {}s", what, timeout.as_secs()))
    }

    pub fn save_assets(
        &self,
        urls: &[String],
        out_dir: &Path,
        prefix: &str,
        ext: &str,
        warnings: &mut Vec<String>,
    ) -> Result<Vec<SavedFile>> {
        fs::create_dir_all(out_dir)?;
        let ts = SystemTime::now()
            .duration_since(SystemTime::UNIX_EPOCH)
            .map(|d| d.as_millis())
            .unwrap_or(0);
        let mut saved = Vec::new();
        for (idx, url) in urls.iter().enumerate() {
            match self.download_bytes(url) {
                Ok(bytes) => {
                    let file_path = out_dir.join(format!("{}_{}_{}.{}", prefix, ts, idx + 1, ext));
                    let len = bytes.len();
                    fs::write(&file_path, bytes)?;
                    saved.push(SavedFile {
                        path: file_path.to_string_lossy().to_string(),
                        size_bytes: len,
                        url: url.clone(),
                    });
                }
                Err(e) => warnings.push(format!("Download failed for {}: {}", url, e)),
            }
        }
        Ok(saved)
    }
}

#[derive(Debug, Clone)]
pub struct SubmitReceipt {
    pub want: usize,
    pub base_fails: u64,
    pub existing: Vec<String>,
    pub warnings: Vec<String>,
}

impl FlowController {
    pub fn submit_image_only(
        &self,
        prompt: &str,
        model: &str,
        ratio: &str,
        quantity: &str,
    ) -> Result<SubmitReceipt> {
        self.ensure_ready(true)?;
        let (failed, notes) = self.apply_settings(&GenSettings {
            mode: "Image",
            ratio,
            quantity,
            model,
            duration: None,
            resolution: None,
        })?;
        let mut warnings: Vec<String> = notes;
        if !failed.is_empty() {
            warnings.push(format!("Could not apply settings: {}", failed.join(", ")));
        }

        let snap = self.bridge.evaluate(JS_POLL_IMAGE)?;
        let base_fails = snap.get("fails").and_then(|v| v.as_u64()).unwrap_or(0);
        let existing: Vec<String> = snap
            .get("items")
            .and_then(|v| v.as_array())
            .map(|a| a.iter().filter_map(|o| o.get("src").and_then(|s| s.as_str()).map(String::from)).collect())
            .unwrap_or_default();

        eprintln!("[flow] Submitting image prompt: \"{}\"...", prompt);
        self.type_prompt_and_submit(prompt)?;

        Ok(SubmitReceipt {
            want: parse_qty(quantity),
            base_fails,
            existing,
            warnings,
        })
    }

    pub fn submit_video_only(
        &self,
        prompt: &str,
        model: &str,
        duration: &str,
        resolution: &str,
        ratio: &str,
        quantity: &str,
    ) -> Result<SubmitReceipt> {
        self.ensure_ready(true)?;
        let (failed, notes) = self.apply_settings(&GenSettings {
            mode: "Video",
            ratio,
            quantity,
            model,
            duration: Some(duration),
            resolution: Some(resolution),
        })?;
        if !failed.is_empty() {
            let _ = self.bridge.evaluate(
                "(() => { const b = document.querySelector('.cdk-overlay-backdrop'); if (b) b.click(); return true; })()",
            );
            return Err(anyhow!(
                "Aborted before submitting (no credits spent): could not apply setting(s): {}. The Flow UI may have changed.",
                failed.join(", ")
            ));
        }

        let snap = self.bridge.evaluate(JS_POLL_VIDEO)?;
        let base_fails = snap.get("fails").and_then(|v| v.as_u64()).unwrap_or(0);
        let existing: Vec<String> = snap
            .get("items")
            .and_then(|v| v.as_array())
            .map(|a| a.iter().filter_map(|o| o.get("src").and_then(|s| s.as_str()).map(String::from)).collect())
            .unwrap_or_default();

        eprintln!("[flow] Submitting video prompt: \"{}\"...", prompt);
        self.type_prompt_and_submit(prompt)?;

        Ok(SubmitReceipt {
            want: parse_qty(quantity),
            base_fails,
            existing,
            warnings: notes,
        })
    }

    pub fn poll_images_once(&self) -> Result<(u64, Vec<ImageAsset>)> {
        let v = self.bridge.evaluate(JS_POLL_IMAGE)?;
        let fails = v.get("fails").and_then(|x| x.as_u64()).unwrap_or(0);
        let items: Vec<ImageAsset> = v
            .get("items")
            .and_then(|x| x.as_array())
            .map(|a| a.iter().filter_map(|o| serde_json::from_value(o.clone()).ok()).collect())
            .unwrap_or_default();
        Ok((fails, items))
    }

    pub fn poll_videos_once(&self) -> Result<(u64, Vec<VideoAsset>)> {
        let v = self.bridge.evaluate(JS_POLL_VIDEO)?;
        let fails = v.get("fails").and_then(|x| x.as_u64()).unwrap_or(0);
        let items: Vec<VideoAsset> = v
            .get("items")
            .and_then(|x| x.as_array())
            .map(|a| a.iter().filter_map(|o| serde_json::from_value(o.clone()).ok()).collect())
            .unwrap_or_default();
        Ok((fails, items))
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
        let receipt = self.submit_image_only(prompt, model, ratio, quantity)?;
        let mut warnings = receipt.warnings;
        let want = receipt.want;

        let (new_images, mut w) = self.wait_for_new::<ImageAsset>(
            JS_POLL_IMAGE,
            |a| a.src.as_str(),
            &receipt.existing,
            receipt.base_fails,
            want,
            Duration::from_secs(timeout_secs),
            Duration::from_millis(1000),
            Duration::from_secs(8),
            "image",
        )?;
        warnings.append(&mut w);

        let mut saved_files = Vec::new();
        if let Some(out_dir) = output_dir {
            let urls: Vec<String> = new_images.iter().map(|i| i.src.clone()).collect();
            saved_files = self.save_assets(&urls, out_dir, "flow", "png", &mut warnings)?;
        }

        Ok(ImageGenerationResult {
            success: true,
            prompt: prompt.to_string(),
            model: model.to_string(),
            ratio: ratio.to_string(),
            requested: want,
            images: new_images,
            saved_files,
            warnings,
        })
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
        let receipt = self.submit_video_only(prompt, model, duration, resolution, ratio, quantity)?;
        let mut warnings = receipt.warnings;
        let want = receipt.want;

        let (new_videos, mut w) = self.wait_for_new::<VideoAsset>(
            JS_POLL_VIDEO,
            |a| a.src.as_str(),
            &receipt.existing,
            receipt.base_fails,
            want,
            Duration::from_secs(timeout_secs),
            Duration::from_millis(1500),
            Duration::from_secs(15),
            "video",
        )?;
        warnings.append(&mut w);

        let mut saved_files = Vec::new();
        if let Some(out_dir) = output_dir {
            let urls: Vec<String> = new_videos.iter().map(|v| v.src.clone()).collect();
            saved_files = self.save_assets(&urls, out_dir, "flow_video", "mp4", &mut warnings)?;
        }

        Ok(VideoGenerationResult {
            success: true,
            prompt: prompt.to_string(),
            model: model.to_string(),
            duration: duration.to_string(),
            resolution: resolution.to_string(),
            ratio: ratio.to_string(),
            requested: want,
            videos: new_videos,
            saved_files,
            warnings,
        })
    }

    pub fn get_status(&self) -> Result<FlowStatus> {
        // Read-only: never click "New project" just to report status.
        self.ensure_ready(false)?;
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
        self.ensure_ready(false)?;
        let script = r#"
            (() => {
                const imgs = Array.from(document.querySelectorAll('img'))
                    .filter(i => (i.src.includes('flow-content.google') || i.src.includes('flow.google.com/asb')))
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
                return { images_count: imgs.length, videos_count: videos.length, images: imgs, videos: videos };
            })()
        "#;
        self.bridge.evaluate(script)
    }

    pub fn download_bytes(&self, url: &str) -> Result<Vec<u8>> {
        validate_asset_url(url)?;
        let script = format!(
            r#"
            (async () => {{
                try {{
                    const res = await fetch({});
                    if (!res.ok) return null;
                    const blob = await res.blob();
                    return await new Promise((resolve, reject) => {{
                        const reader = new FileReader();
                        reader.onloadend = () => resolve(String(reader.result).split(',')[1]);
                        reader.onerror = reject;
                        reader.readAsDataURL(blob);
                    }});
                }} catch (e) {{
                    return null;
                }}
            }})()
            "#,
            js_str(url)
        );
        let val = self.bridge.evaluate(&script)?;
        let b64 = val
            .as_str()
            .ok_or_else(|| anyhow!("Failed to download asset via Chrome session (non-200 or fetch error)"))?;
        let bytes = base64::Engine::decode(&base64::engine::general_purpose::STANDARD, b64)?;
        Ok(bytes)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn url_allowlist() {
        assert!(validate_asset_url("https://flow-content.google/image/abc").is_ok());
        assert!(validate_asset_url("https://lh3.googleusercontent.com/x").is_ok());
        assert!(validate_asset_url("https://flow.google.com/asb/xyz").is_ok());
        assert!(validate_asset_url("blob:https://flow.google.com/1234").is_ok());
        assert!(validate_asset_url("http://flow.google.com/x").is_err());
        assert!(validate_asset_url("https://evil.com/flow.google.com").is_err());
        assert!(validate_asset_url("https://flow.google.com.evil.com/").is_err());
        assert!(validate_asset_url("https://flow.google.com@evil.com/").is_err());
        assert!(validate_asset_url("javascript:alert(1)").is_err());
    }

    #[test]
    fn js_escaping() {
        let s = js_str("a\"); alert(1); (\"");
        assert!(s.starts_with('"') && s.ends_with('"'));
        assert!(!s[1..s.len() - 1].contains("\"\\\"") || s.contains("\\\""));
        assert_eq!(serde_json::from_str::<String>(&s).unwrap(), "a\"); alert(1); (\"");
    }

    #[test]
    fn qty_parse() {
        assert_eq!(parse_qty("x4"), 4);
        assert_eq!(parse_qty("2"), 2);
        assert_eq!(parse_qty("junk"), 1);
        assert_eq!(parse_qty("x0"), 1);
    }
}
