use base64::{engine::general_purpose::STANDARD as BASE64, Engine as _};
use image::codecs::jpeg::JpegEncoder;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::HashSet;
use std::fs;
use std::path::Path;
use std::time::Duration;

use crate::adb::actions::is_safe_sdcard_delete_path;
use crate::adb::runner::AdbRunner;
use crate::adb::storage::posix_shell_quote;
use crate::providers::mock::MockRuntimeState;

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

const MOCK_ARTWORKS: &[&str] = &[
    r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 320 240"><defs><linearGradient id="g0" x1="0" y1="0" x2="0" y2="1"><stop offset="0%" stop-color="#3b1d5e"/><stop offset="55%" stop-color="#d96b43"/><stop offset="100%" stop-color="#f2b866"/></linearGradient></defs><rect width="320" height="240" fill="url(#g0)"/><circle cx="215" cy="128" r="34" fill="#fbe29d" opacity="0.9"/><path d="M0 172 Q80 148 160 168 T320 162 L320 240 L0 240 Z" fill="#1e192b"/></svg>"##,
    r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 320 240"><defs><linearGradient id="v1" x1="0" y1="0" x2="1" y2="1"><stop offset="0%" stop-color="#140c2e"/><stop offset="50%" stop-color="#5c199e"/><stop offset="100%" stop-color="#1278b8"/></linearGradient></defs><rect width="320" height="240" fill="url(#v1)"/><polygon points="40,0 120,240 160,240 70,0" fill="#e6a6ff" opacity="0.22"/><polygon points="260,0 175,240 215,240 290,0" fill="#5ce1e6" opacity="0.22"/><rect y="186" width="320" height="54" fill="#12101a"/></svg>"##,
    r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 320 240"><rect width="320" height="240" fill="#18202c"/><rect x="26" y="28" width="268" height="44" rx="10" fill="#253244"/><rect x="26" y="86" width="128" height="122" rx="12" fill="#233a3c"/><rect x="166" y="86" width="128" height="122" rx="12" fill="#2b2845"/><circle cx="90" cy="146" r="26" fill="#3ecf8e" opacity="0.7"/></svg>"##,
    r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 320 240"><rect width="320" height="240" fill="#d8cfc4"/><circle cx="160" cy="126" r="68" fill="#f3efe9"/><circle cx="160" cy="126" r="50" fill="#6f472b"/><path d="M145 118 Q160 98 176 118 Q160 138 145 118 Z" fill="#dfd2c3" opacity="0.85"/></svg>"##,
    r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 320 240"><defs><linearGradient id="v2" x1="0" y1="0" x2="1" y2="1"><stop offset="0%" stop-color="#1b2735"/><stop offset="100%" stop-color="#12141c"/></linearGradient></defs><rect width="320" height="240" fill="url(#v2)"/><rect x="44" y="34" width="232" height="172" rx="16" fill="#253549"/><rect x="64" y="58" width="120" height="16" rx="6" fill="#7aa2f7"/><rect x="64" y="88" width="188" height="92" rx="10" fill="#1a2433"/></svg>"##,
    r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 320 240"><defs><linearGradient id="m" x1="0" y1="0" x2="0" y2="1"><stop offset="0%" stop-color="#8bb8e8"/><stop offset="100%" stop-color="#dceaf7"/></linearGradient></defs><rect width="320" height="240" fill="url(#m)"/><polygon points="0,240 95,98 195,240" fill="#496580"/><polygon points="105,240 218,76 320,240" fill="#2f455c"/><polygon points="218,76 192,115 244,115" fill="#eef4fa"/></svg>"##,
    r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 320 240"><rect width="320" height="240" fill="#101124"/><rect x="28" y="64" width="56" height="176" fill="#1b1e3b"/><rect x="98" y="34" width="70" height="206" fill="#23264a"/><rect x="184" y="78" width="60" height="162" fill="#191c36"/><rect x="112" y="58" width="42" height="10" fill="#eba8ff"/><rect x="198" y="104" width="32" height="10" fill="#38bdf8"/></svg>"##,
    r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 320 240"><rect width="320" height="135" fill="#7fc8e8"/><rect y="135" width="320" height="105" fill="#16698a"/><path d="M0 175 Q90 158 185 178 T320 170 L320 240 L0 240 Z" fill="#e5d2b0"/></svg>"##,
    r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 320 240"><defs><linearGradient id="f" x1="0" y1="0" x2="1" y2="1"><stop offset="0%" stop-color="#1f3a2e"/><stop offset="100%" stop-color="#3c6e54"/></linearGradient></defs><rect width="320" height="240" fill="url(#f)"/><circle cx="96" cy="94" r="44" fill="#6aa882" opacity="0.45"/><circle cx="220" cy="148" r="58" fill="#88c49e" opacity="0.35"/></svg>"##,
    r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 320 240"><defs><linearGradient id="d" x1="0" y1="0" x2="0" y2="1"><stop offset="0%" stop-color="#384967"/><stop offset="100%" stop-color="#9db1cc"/></linearGradient></defs><rect width="320" height="240" fill="url(#d)"/><rect x="38" y="130" width="244" height="110" rx="14" fill="#233044"/><circle cx="248" cy="72" r="24" fill="#e8eef7"/></svg>"##,
];

pub fn mock_gallery_thumbnail_for_path(path: &str) -> Option<String> {
    let mut hash: usize = 0;
    for b in path.as_bytes() {
        hash = hash.wrapping_mul(31).wrapping_add(*b as usize);
    }
    let svg = MOCK_ARTWORKS[hash % MOCK_ARTWORKS.len()];
    Some(svg_data_url(svg))
}

/// Generates a 136-item multi-page simulated gallery (with multi-GB 4K60 videos, screen recordings,
/// camera photos, and screenshots) so infinite scroll (40/page), 3-at-a-time lazy thumbnail loading,
/// and Largest / Newest / Oldest sorting work end-to-end in Demo Mode.
pub fn mock_device_gallery_for_serial(
    serial: &str,
    deleted_paths: Option<&HashSet<String>>,
) -> Vec<GalleryMediaItem> {
    let _ = serial;
    let scenes = [
        ("Sunset_Coast", "DCIM/Camera", "jpg", false),
        ("Stage_4K60", "DCIM/Camera", "mp4", true),
        ("MatchResult", "Pictures/Screenshots", "png", false),
        ("Morning_Coffee", "DCIM/Camera", "jpg", false),
        ("ScreenRecord_60fps", "Movies/ScreenRecorder", "mp4", true),
        ("Mountain_Ridge", "DCIM/Camera", "jpg", false),
        ("City_Neon", "DCIM/Camera", "jpg", false),
        ("Coast_Clip_HDR", "DCIM/Camera", "mp4", true),
        ("Forest_Trail", "DCIM/Camera", "jpg", false),
        ("Desk_Setup", "Pictures/Instagram", "jpg", false),
    ];

    let mut items = Vec::with_capacity(136);
    let base_epoch: u64 = 1_798_400_000;

    for idx in 0..136usize {
        let (label, folder, ext, is_video) = scenes[idx % scenes.len()];
        // Every 17th item is a multi-GB 4K60 raw video hog (1.2 GB .. 2.7 GB)
        let size_bytes = if idx % 17 == 1 {
            (1240 + ((idx as u64 * 193) % 1520)) * MB
        } else if is_video {
            (145 + ((idx as u64 * 83) % 620)) * MB
        } else if ext == "png" {
            2_100_000 + ((idx as u64 * 340_000) % 4_200_000)
        } else {
            3_800_000 + ((idx as u64 * 610_000) % 7_600_000)
        };

        let prefix = if is_video {
            "VID"
        } else if ext == "png" {
            "Screenshot"
        } else {
            "IMG"
        };
        let seq = 136 - idx;
        let file_name = format!("{prefix}_2026_{seq:04}_{label}.{ext}");
        let path = format!("/storage/emulated/0/{folder}/{file_name}");

        if deleted_paths.map(|s| s.contains(&path)).unwrap_or(false) {
            continue;
        }

        let modified_epoch = base_epoch.saturating_sub((idx as u64) * 38_400);

        items.push(GalleryMediaItem {
            id: format!("gal-{seq:04}"),
            file_name,
            path,
            media_kind: if is_video {
                "video".to_string()
            } else {
                "image".to_string()
            },
            size_bytes,
            modified_epoch,
            // Leave None on list scan so tiles lazy-load through the 3-concurrent thumbnail queue
            preview_data_url: None,
        });
    }

    items
}

pub fn mock_device_gallery_with_state(
    serial: &str,
    mock_state: &MockRuntimeState,
) -> Vec<GalleryMediaItem> {
    mock_device_gallery_for_serial(serial, mock_state.deleted_paths.get(serial))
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
                "5",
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
            Duration::from_secs(25),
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

    // Default initial ordering: newest first (frontend supports instant Largest / Newest / Oldest sorting without truncation)
    items.sort_by(|a, b| b.modified_epoch.cmp(&a.modified_epoch));

    Ok(items)
}

fn cache_file_for_thumb(
    app_data_dir: &Path,
    serial: &str,
    path: &str,
    max_dim: u32,
) -> std::path::PathBuf {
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

fn is_simple_ascii_filename(name: &str) -> bool {
    !name.is_empty()
        && name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-' || c == '.')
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
        let quoted_path = posix_shell_quote(path);
        // Stream image bytes safely (up to 18 MB cap so huge RAWs cannot exhaust memory)
        let raw = runner
            .run_raw_for_device(
                serial,
                &["exec-out", "head", "-c", "18874368", &quoted_path],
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

    // For video files: query MediaStore cached video thumbnail
    let file_name = path.rsplit('/').next().unwrap_or("");
    if !file_name.is_empty() {
        // Fast indexed query when filename is simple ASCII (`VID_20261225.mp4`); otherwise un-filtered scan
        let query_res = if is_simple_ascii_filename(file_name) {
            let where_arg = posix_shell_quote(&format!("_display_name='{file_name}'"));
            runner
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
                        "--where",
                        &where_arg,
                    ],
                    Duration::from_secs(5),
                )
                .await
        } else {
            runner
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
        };

        if let Ok(q_out) = query_res {
            let mut matched_id: Option<String> = None;
            for line in q_out.stdout.lines() {
                if line.contains(file_name) {
                    for tok in line.split(|c: char| c == ',' || c.is_whitespace()) {
                        if let Some(id_val) = tok.strip_prefix("_id=") {
                            if !id_val.is_empty() && id_val.chars().all(|c| c.is_ascii_digit()) {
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
                                let quoted_thumb = posix_shell_quote(thumb_path);
                                if let Ok(raw) = runner
                                    .run_raw_for_device(
                                        serial,
                                        &["exec-out", "head", "-c", "4194304", &quoted_thumb],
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn generates_multi_page_mock_gallery_and_filters_deletions() {
        let full = mock_device_gallery_for_serial("mock-poco-x6-pro", None);
        assert_eq!(full.len(), 136);
        assert!(full.iter().any(|i| i.size_bytes > 1024 * MB));

        let mut deleted = HashSet::new();
        deleted.insert(full[0].path.clone());
        let after = mock_device_gallery_for_serial("mock-poco-x6-pro", Some(&deleted));
        assert_eq!(after.len(), 135);
    }
}
