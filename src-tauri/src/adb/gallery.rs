use base64::{engine::general_purpose::STANDARD as BASE64, Engine as _};
use image::codecs::jpeg::JpegEncoder;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::fs;
use std::path::Path;
use std::time::Duration;

use crate::adb::actions::is_safe_sdcard_delete_path;
use crate::adb::runner::AdbRunner;

const MB: u64 = 1024 * 1024;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GalleryMediaItem {
    pub id: String,
    pub file_name: String,
    pub path: String,
    pub media_kind: String, // "image" | "video"
    pub size_bytes: u64,
    pub modified_epoch: u64,
    pub preview_data_url: Option<String>,
}

fn classify_media_ext(path: &str) -> Option<&'static str> {
    let lower = path.to_ascii_lowercase();
    if lower.ends_with(".jpg")
        || lower.ends_with(".jpeg")
        || lower.ends_with(".png")
        || lower.ends_with(".webp")
    {
        Some("image")
    } else if lower.ends_with(".mp4")
        || lower.ends_with(".mov")
        || lower.ends_with(".mkv")
        || lower.ends_with(".webm")
        || lower.ends_with(".3gp")
    {
        Some("video")
    } else {
        None
    }
}

fn svg_data_url(svg: &str) -> String {
    format!("data:image/svg+xml;base64,{}", BASE64.encode(svg.as_bytes()))
}

pub fn mock_device_gallery() -> Vec<GalleryMediaItem> {
    vec![
        GalleryMediaItem {
            id: "gal-1".to_string(),
            file_name: "IMG_20261227_Sunset_Coast.jpg".to_string(),
            path: "/storage/emulated/0/DCIM/Camera/IMG_20261227_Sunset_Coast.jpg".to_string(),
            media_kind: "image".to_string(),
            size_bytes: 6_840_000,
            modified_epoch: 1798368000,
            preview_data_url: Some(svg_data_url(
                r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 320 240"><defs><linearGradient id="g" x1="0" y1="0" x2="0" y2="1"><stop offset="0%" stop-color="#3b1d5e"/><stop offset="55%" stop-color="#d96b43"/><stop offset="100%" stop-color="#f2b866"/></linearGradient></defs><rect width="320" height="240" fill="url(#g)"/><circle cx="215" cy="128" r="34" fill="#fbe29d" opacity="0.9"/><path d="M0 172 Q80 148 160 168 T320 162 L320 240 L0 240 Z" fill="#1e192b"/></svg>"##,
            )),
        },
        GalleryMediaItem {
            id: "gal-2".to_string(),
            file_name: "VID_20261225_Stage_4K60.mp4".to_string(),
            path: "/storage/emulated/0/DCIM/Camera/VID_20261225_Stage_4K60.mp4".to_string(),
            media_kind: "video".to_string(),
            size_bytes: 412 * MB,
            modified_epoch: 1798200000,
            preview_data_url: Some(svg_data_url(
                r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 320 240"><defs><linearGradient id="v1" x1="0" y1="0" x2="1" y2="1"><stop offset="0%" stop-color="#140c2e"/><stop offset="50%" stop-color="#5c199e"/><stop offset="100%" stop-color="#1278b8"/></linearGradient></defs><rect width="320" height="240" fill="url(#v1)"/><polygon points="40,0 120,240 160,240 70,0" fill="#e6a6ff" opacity="0.22"/><polygon points="260,0 175,240 215,240 290,0" fill="#5ce1e6" opacity="0.22"/><rect y="186" width="320" height="54" fill="#0d0b14"/></svg>"##,
            )),
        },
        GalleryMediaItem {
            id: "gal-3".to_string(),
            file_name: "Screenshot_20261222_MatchResult.png".to_string(),
            path: "/storage/emulated/0/Pictures/Screenshots/Screenshot_20261222_MatchResult.png".to_string(),
            media_kind: "image".to_string(),
            size_bytes: 3_420_000,
            modified_epoch: 1797950000,
            preview_data_url: Some(svg_data_url(
                r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 320 240"><rect width="320" height="240" fill="#18202c"/><rect x="26" y="28" width="268" height="44" rx="10" fill="#253244"/><rect x="26" y="86" width="128" height="122" rx="12" fill="#233a3c"/><rect x="166" y="86" width="128" height="122" rx="12" fill="#2b2845"/><circle cx="90" cy="146" r="26" fill="#3ecf8e" opacity="0.7"/></svg>"##,
            )),
        },
        GalleryMediaItem {
            id: "gal-4".to_string(),
            file_name: "IMG_20261219_Morning_Coffee.jpg".to_string(),
            path: "/storage/emulated/0/DCIM/Camera/IMG_20261219_Morning_Coffee.jpg".to_string(),
            media_kind: "image".to_string(),
            size_bytes: 5_180_000,
            modified_epoch: 1797710000,
            preview_data_url: Some(svg_data_url(
                r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 320 240"><rect width="320" height="240" fill="#d8cfc4"/><circle cx="160" cy="126" r="68" fill="#f3efe9"/><circle cx="160" cy="126" r="50" fill="#6f472b"/><path d="M145 118 Q160 98 176 118 Q160 138 145 118 Z" fill="#dfd2c3" opacity="0.85"/></svg>"##,
            )),
        },
        GalleryMediaItem {
            id: "gal-5".to_string(),
            file_name: "VID_20261216_ScreenRecord_60fps.mp4".to_string(),
            path: "/storage/emulated/0/Movies/ScreenRecorder/VID_20261216_ScreenRecord_60fps.mp4".to_string(),
            media_kind: "video".to_string(),
            size_bytes: 685 * MB,
            modified_epoch: 1797440000,
            preview_data_url: Some(svg_data_url(
                r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 320 240"><defs><linearGradient id="v2" x1="0" y1="0" x2="1" y2="1"><stop offset="0%" stop-color="#1b2735"/><stop offset="100%" stop-color="#090a0f"/></linearGradient></defs><rect width="320" height="240" fill="url(#v2)"/><rect x="44" y="34" width="232" height="172" rx="16" fill="#253549"/><rect x="64" y="58" width="120" height="16" rx="6" fill="#7aa2f7"/><rect x="64" y="88" width="188" height="92" rx="10" fill="#1a2433"/></svg>"##,
            )),
        },
        GalleryMediaItem {
            id: "gal-6".to_string(),
            file_name: "IMG_20261212_Mountain_Ridge.jpg".to_string(),
            path: "/storage/emulated/0/DCIM/Camera/IMG_20261212_Mountain_Ridge.jpg".to_string(),
            media_kind: "image".to_string(),
            size_bytes: 7_910_000,
            modified_epoch: 1797100000,
            preview_data_url: Some(svg_data_url(
                r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 320 240"><defs><linearGradient id="m" x1="0" y1="0" x2="0" y2="1"><stop offset="0%" stop-color="#8bb8e8"/><stop offset="100%" stop-color="#dceaf7"/></linearGradient></defs><rect width="320" height="240" fill="url(#m)"/><polygon points="0,240 95,98 195,240" fill="#496580"/><polygon points="105,240 218,76 320,240" fill="#2f455c"/><polygon points="218,76 192,115 244,115" fill="#eef4fa"/></svg>"##,
            )),
        },
        GalleryMediaItem {
            id: "gal-7".to_string(),
            file_name: "IMG_20261208_City_Neon.jpg".to_string(),
            path: "/storage/emulated/0/DCIM/Camera/IMG_20261208_City_Neon.jpg".to_string(),
            media_kind: "image".to_string(),
            size_bytes: 6_120_000,
            modified_epoch: 1796750000,
            preview_data_url: Some(svg_data_url(
                r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 320 240"><rect width="320" height="240" fill="#101124"/><rect x="28" y="64" width="56" height="176" fill="#1b1e3b"/><rect x="98" y="34" width="70" height="206" fill="#23264a"/><rect x="184" y="78" width="60" height="162" fill="#191c36"/><rect x="112" y="58" width="42" height="10" fill="#eba8ff"/><rect x="198" y="104" width="32" height="10" fill="#00bfff"/></svg>"##,
            )),
        },
        GalleryMediaItem {
            id: "gal-8".to_string(),
            file_name: "VID_20261128_Coast_Clip.mp4".to_string(),
            path: "/storage/emulated/0/DCIM/Camera/VID_20261128_Coast_Clip.mp4".to_string(),
            media_kind: "video".to_string(),
            size_bytes: 294 * MB,
            modified_epoch: 1795900000,
            preview_data_url: Some(svg_data_url(
                r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 320 240"><rect width="320" height="135" fill="#7fc8e8"/><rect y="135" width="320" height="105" fill="#16698a"/><path d="M0 175 Q90 158 185 178 T320 170 L320 240 L0 240 Z" fill="#e5d2b0"/></svg>"##,
            )),
        },
    ]
}

pub async fn scan_real_device_gallery(
    runner: &AdbRunner,
    serial: &str,
) -> Result<Vec<GalleryMediaItem>, String> {
    let out = runner
        .run_for_device(
            serial,
            &[
                "shell",
                "find",
                "/storage/emulated/0/DCIM",
                "/storage/emulated/0/Pictures",
                "/storage/emulated/0/Movies",
                "-maxdepth",
                "4",
                "-not",
                "-path",
                "*/.*",
                "-type",
                "f",
                "-exec",
                "stat",
                "-c",
                "%s|%Y|%n",
                "{}",
                "+",
            ],
            Duration::from_secs(12),
        )
        .await?;

    let mut items = Vec::new();

    for (idx, line) in out.stdout.lines().enumerate() {
        let trimmed = line.trim();
        let mut parts = trimmed.splitn(3, '|');
        let Some(size_str) = parts.next() else {
            continue;
        };
        let Some(mtime_str) = parts.next() else {
            continue;
        };
        let Some(path_raw) = parts.next() else {
            continue;
        };

        let path = path_raw.trim();
        if !is_safe_sdcard_delete_path(path) {
            continue;
        }
        let Some(media_kind) = classify_media_ext(path) else {
            continue;
        };

        let Ok(size_bytes) = size_str.trim().parse::<u64>() else {
            continue;
        };
        if size_bytes < 4096 {
            continue;
        }
        let modified_epoch = mtime_str.trim().parse::<u64>().unwrap_or(0);
        let file_name = path.rsplit('/').next().unwrap_or(path).to_string();

        items.push(GalleryMediaItem {
            id: format!("adb-gal-{idx}-{modified_epoch}"),
            file_name,
            path: path.to_string(),
            media_kind: media_kind.to_string(),
            size_bytes,
            modified_epoch,
            preview_data_url: None,
        });
    }

    // Sort newest media first and cap to 72 items for responsive gallery browsing
    items.sort_by(|a, b| b.modified_epoch.cmp(&a.modified_epoch));
    items.truncate(72);

    Ok(items)
}

fn cache_file_for_thumb(app_data_dir: &Path, serial: &str, path: &str, max_dim: u32) -> std::path::PathBuf {
    let mut hasher = Sha256::new();
    hasher.update(format!("{serial}|{path}|{max_dim}").as_bytes());
    let key = hex::encode(hasher.finalize());
    app_data_dir.join("gallery-thumbs").join(format!("{key}.jpg"))
}

fn decode_and_resize_to_jpeg(raw_bytes: &[u8], max_dim: u32) -> Result<Vec<u8>, String> {
    let img = image::load_from_memory(raw_bytes)
        .map_err(|e| format!("Unsupported image encoding: {e}"))?;
    let thumb = img.thumbnail(max_dim, max_dim);
    let mut jpeg_bytes = Vec::new();
    let mut encoder = JpegEncoder::new_with_quality(&mut jpeg_bytes, 80);
    encoder
        .encode_image(&thumb)
        .map_err(|e| format!("Failed encoding thumbnail JPEG: {e}"))?;
    Ok(jpeg_bytes)
}

pub async fn fetch_real_gallery_thumbnail(
    runner: &AdbRunner,
    app_data_dir: &Path,
    serial: &str,
    path: &str,
    media_kind: &str,
    max_dim: u32,
) -> Result<Option<String>, String> {
    if !is_safe_sdcard_delete_path(path) {
        return Err("Path outside /storage/emulated/0 gallery allowlist".to_string());
    }

    let cache_file = cache_file_for_thumb(app_data_dir, serial, path, max_dim);
    if cache_file.is_file() {
        if let Ok(bytes) = fs::read(&cache_file) {
            return Ok(Some(format!(
                "data:image/jpeg;base64,{}",
                BASE64.encode(&bytes)
            )));
        }
    }

    if media_kind == "image" {
        // Stream image bytes safely (up to 18 MB cap so huge RAWs cannot exhaust memory)
        let raw = runner
            .run_raw_for_device(
                serial,
                &["exec-out", "head", "-c", "18874368", path],
                Duration::from_secs(10),
            )
            .await?;

        if raw.len() < 64 {
            return Ok(None);
        }

        let dim = max_dim.clamp(160, 1080);
        let jpeg = tokio::task::spawn_blocking(move || decode_and_resize_to_jpeg(&raw, dim))
            .await
            .map_err(|e| format!("Thumbnail worker error: {e}"))??;

        if let Some(parent) = cache_file.parent() {
            let _ = fs::create_dir_all(parent);
        }
        let _ = fs::write(&cache_file, &jpeg);

        return Ok(Some(format!(
            "data:image/jpeg;base64,{}",
            BASE64.encode(&jpeg)
        )));
    }

    // For video files: try extracting a quick first frame on-device via Android's toybox/MediaStore thumbnail if cached
    // Check if MediaStore cached a matching video thumbnail id
    let file_name = path.rsplit('/').next().unwrap_or("");
    if !file_name.is_empty() {
        // Query MediaStore video _id for this file name
        if let Ok(q_out) = runner
            .run_for_device(
                serial,
                &[
                    "shell",
                    "content",
                    "query",
                    "--uri",
                    "content://media/external/video/media",
                    "--projection",
                    "_id:_display_name",
                ],
                Duration::from_secs(5),
            )
            .await
        {
            let mut matched_id: Option<String> = None;
            for line in q_out.stdout.lines() {
                if line.contains(file_name) {
                    // Format: Row: 0 _id=12345, _display_name=VID_...mp4
                    for tok in line.split(|c: char| c == ',' || c.is_whitespace()) {
                        if let Some(id_val) = tok.strip_prefix("_id=") {
                            if id_val.chars().all(|c| c.is_ascii_digit()) {
                                matched_id = Some(id_val.to_string());
                                break;
                            }
                        }
                    }
                }
                if matched_id.is_some() {
                    break;
                }
            }

            if let Some(vid_id) = matched_id {
                // Check video/thumbnails table for _data path
                let where_clause = format!("video_id={vid_id}");
                if let Ok(t_out) = runner
                    .run_for_device(
                        serial,
                        &[
                            "shell",
                            "content",
                            "query",
                            "--uri",
                            "content://media/external/video/thumbnails",
                            "--projection",
                            "_data",
                            "--where",
                            &where_clause,
                        ],
                        Duration::from_secs(5),
                    )
                    .await
                {
                    for line in t_out.stdout.lines() {
                        if let Some(idx) = line.find("_data=") {
                            let thumb_path = line[idx + 6..].trim();
                            if is_safe_sdcard_delete_path(thumb_path) {
                                if let Ok(raw) = runner
                                    .run_raw_for_device(
                                        serial,
                                        &["exec-out", "head", "-c", "4194304", thumb_path],
                                        Duration::from_secs(6),
                                    )
                                    .await
                                {
                                    if raw.len() > 64 {
                                        if let Ok(Ok(jpeg)) = tokio::task::spawn_blocking(move || {
                                            decode_and_resize_to_jpeg(&raw, 360)
                                        })
                                        .await
                                        {
                                            if let Some(parent) = cache_file.parent() {
                                                let _ = fs::create_dir_all(parent);
                                            }
                                            let _ = fs::write(&cache_file, &jpeg);
                                            return Ok(Some(format!(
                                                "data:image/jpeg;base64,{}",
                                                BASE64.encode(&jpeg)
                                            )));
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }

    Ok(None)
}
