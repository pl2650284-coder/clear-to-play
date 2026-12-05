use base64::engine::general_purpose::STANDARD as BASE64;
use base64::Engine;
use chrono::Local;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::thread;
use std::time::{Duration, Instant};

const MAX_IMAGE_BYTES: usize = 15 * 1024 * 1024; // 15 MB

pub fn proofs_root(data_dir: &Path) -> PathBuf {
    let dir = data_dir.join("proofs");
    let _ = fs::create_dir_all(&dir);
    dir
}

/// Saves a base64 (or data URL) image into `<data_dir>/proofs/YYYY-MM/task_<id>_<timestamp>.<ext>`.
pub fn save_proof_image(
    data_dir: &Path,
    task_id: i64,
    raw_base64: &str,
) -> Result<String, String> {
    let (ext, b64_payload) = parse_data_url(raw_base64);
    let bytes = BASE64
        .decode(b64_payload.trim())
        .map_err(|e| format!("截图数据解析失败: {e}"))?;

    if bytes.is_empty() {
        return Err("截图内容为空".to_string());
    }
    if bytes.len() > MAX_IMAGE_BYTES {
        return Err("截图体积过大（上限 15 MB）".to_string());
    }

    let detected_ext = detect_image_ext(&bytes).unwrap_or(ext);
    let now = Local::now();
    let month_dir = proofs_root(data_dir).join(now.format("%Y-%m").to_string());
    fs::create_dir_all(&month_dir).map_err(|e| format!("创建证据目录失败: {e}"))?;

    let filename = format!(
        "task_{}_{}.{}",
        task_id,
        now.format("%Y%m%d_%H%M%S"),
        detected_ext
    );
    let full_path = month_dir.join(&filename);
    fs::write(&full_path, &bytes).map_err(|e| format!("保存截图失败: {e}"))?;

    Ok(full_path.to_string_lossy().to_string())
}

fn parse_data_url(input: &str) -> (&'static str, &str) {
    if let Some(rest) = input.strip_prefix("data:") {
        if let Some((meta, payload)) = rest.split_once(',') {
            let ext = if meta.contains("jpeg") || meta.contains("jpg") {
                "jpg"
            } else if meta.contains("webp") {
                "webp"
            } else {
                "png"
            };
            return (ext, payload);
        }
    }
    ("png", input)
}

fn detect_image_ext(bytes: &[u8]) -> Option<&'static str> {
    if bytes.starts_with(&[0x89, 0x50, 0x4E, 0x47]) {
        Some("png")
    } else if bytes.starts_with(&[0xFF, 0xD8, 0xFF]) {
        Some("jpg")
    } else if bytes.len() >= 12 && &bytes[0..4] == b"RIFF" && &bytes[8..12] == b"WEBP" {
        Some("webp")
    } else {
        None
    }
}

/// Launches Windows built-in region snip (`ms-screenclip:`) and waits for a new clipboard image.
/// Returns a PNG data URL if the user completes a snip within `timeout_secs`, or `Ok(None)` if cancelled/timed out.
#[cfg(windows)]
pub fn capture_region_via_snipping_tool(timeout_secs: u64) -> Result<Option<String>, String> {
    use windows_sys::Win32::System::DataExchange::GetClipboardSequenceNumber;

    let initial_seq = unsafe { GetClipboardSequenceNumber() };

    Command::new("explorer.exe")
        .arg("ms-screenclip:")
        .spawn()
        .map_err(|e| format!("无法启动系统截屏工具: {e}"))?;

    let deadline = Instant::now() + Duration::from_secs(timeout_secs);
    while Instant::now() < deadline {
        thread::sleep(Duration::from_millis(220));
        let seq = unsafe { GetClipboardSequenceNumber() };
        if seq != initial_seq {
            // Give Windows a brief moment to finish writing the DIB to the clipboard.
            thread::sleep(Duration::from_millis(120));
            if let Ok(mut clipboard) = arboard::Clipboard::new() {
                if let Ok(img) = clipboard.get_image() {
                    let png_bytes = encode_rgba_to_png(
                        img.width as u32,
                        img.height as u32,
                        img.bytes.as_ref(),
                    )?;
                    let data_url = format!("data:image/png;base64,{}", BASE64.encode(png_bytes));
                    return Ok(Some(data_url));
                }
            }
        }
    }

    Ok(None)
}

#[cfg(not(windows))]
pub fn capture_region_via_snipping_tool(_timeout_secs: u64) -> Result<Option<String>, String> {
    Err("系统区域截屏仅支持 Windows".to_string())
}

fn encode_rgba_to_png(width: u32, height: u32, rgba: &[u8]) -> Result<Vec<u8>, String> {
    let mut out = Vec::new();
    {
        let mut encoder = png::Encoder::new(&mut out, width, height);
        encoder.set_color(png::ColorType::Rgba);
        encoder.set_depth(png::BitDepth::Eight);
        let mut writer = encoder
            .write_header()
            .map_err(|e| format!("PNG 编码头初始化失败: {e}"))?;
        writer
            .write_image_data(rgba)
            .map_err(|e| format!("PNG 数据编码失败: {e}"))?;
    }
    Ok(out)
}
