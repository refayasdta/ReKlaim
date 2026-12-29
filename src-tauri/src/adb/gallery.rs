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
    #[serde(default)]
    pub media_id: Option<u64>,
    pub preview_data_url: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BatchThumbnailRequestItem {
    pub path: String,
    pub media_kind: String,
    #[serde(default)]
    pub media_id: Option<u64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BatchThumbnailResponseItem {
    pub path: String,
    pub data_url: Option<String>,
}

fn classify_media_ext(path: &str) -> Option<&'static str> {
    let lower = path.to_ascii_lowercase();
    if lower.ends_with(".jpg")
        || lower.ends_with(".jpeg")
        || lower.ends_with(".png")
        || lower.ends_with(".webp")
        || lower.ends_with(".heic")
        || lower.ends_with(".heif")
        || lower.ends_with(".gif")
        || lower.ends_with(".avif")
        || lower.ends_with(".dng")
    {
        Some("image")
    } else if lower.ends_with(".mp4")
        || lower.ends_with(".mov")
        || lower.ends_with(".mkv")
        || lower.ends_with(".webm")
        || lower.ends_with(".3gp")
        || lower.ends_with(".avi")
        || lower.ends_with(".m4v")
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
            media_id: None,
            // Leave None on list scan so tiles lazy-load through the thumbnail queue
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

fn parse_mediastore_query_rows(
    output: &str,
    media_kind: &str,
    seen_paths: &mut HashSet<String>,
    items: &mut Vec<GalleryMediaItem>,
) {
    let kind_prefix = if media_kind == "video" { "vid" } else { "img" };
    for line in output.lines() {
        let trimmed = line.trim();
        let Some(data_idx) = trimmed.find(", _data=") else {
            continue;
        };
        let path = trimmed[data_idx + 8..].trim();
        if !is_safe_sdcard_delete_path(path) {
            continue;
        }

        let meta_part = &trimmed[..data_idx];
        let mut media_id: Option<u64> = None;
        let mut size_bytes: Option<u64> = None;
        let mut modified_epoch: u64 = 0;

        for field in meta_part.split(',') {
            let token = field.trim();
            // First column begins with `Row: <n> _id=<digits>`
            if let Some(id_pos) = token.find("_id=") {
                media_id = token[id_pos + 4..].trim().parse::<u64>().ok();
            } else if let Some(sz_str) = token.strip_prefix("_size=") {
                size_bytes = sz_str.trim().parse::<u64>().ok();
            } else if let Some(mt_str) = token.strip_prefix("date_modified=") {
                modified_epoch = mt_str.trim().parse::<u64>().unwrap_or(0);
            }
        }

        let Some(sz) = size_bytes else {
            continue;
        };
        if sz == 0 {
            continue;
        }
        if !seen_paths.insert(path.to_string()) {
            continue;
        }

        let file_name = path.rsplit('/').next().unwrap_or(path).to_string();
        let id = match media_id {
            Some(mid) => format!("ms-{kind_prefix}-{mid}"),
            None => format!("ms-{kind_prefix}-{}", seen_paths.len()),
        };

        items.push(GalleryMediaItem {
            id,
            file_name,
            path: path.to_string(),
            media_kind: media_kind.to_string(),
            size_bytes: sz,
            modified_epoch,
            media_id,
            preview_data_url: None,
        });
    }
}

pub async fn scan_real_device_gallery(
    runner: &AdbRunner,
    serial: &str,
) -> Result<Vec<GalleryMediaItem>, String> {
    // Primary scan: query Android's indexed MediaStore (same source as the phone's native Gallery app),
    // covering DCIM, Pictures, Movies, Download, WhatsApp/Instagram under Android/media, HEIC/MOV/etc.
    let (img_res, vid_res) = tokio::join!(
        runner.run_for_device(
            serial,
            &[
                "shell",
                "content",
                "query",
                "--uri",
                "content://media/external/images/media",
                "--projection",
                "_id:_size:date_modified:_data",
            ],
            Duration::from_secs(20),
        ),
        runner.run_for_device(
            serial,
            &[
                "shell",
                "content",
                "query",
                "--uri",
                "content://media/external/video/media",
                "--projection",
                "_id:_size:date_modified:_data",
            ],
            Duration::from_secs(20),
        ),
    );

    let mut items = Vec::new();
    let mut seen_paths = HashSet::new();

    if let Ok(img_out) = img_res {
        parse_mediastore_query_rows(&img_out.stdout, "image", &mut seen_paths, &mut items);
    }
    if let Ok(vid_out) = vid_res {
        parse_mediastore_query_rows(&vid_out.stdout, "video", &mut seen_paths, &mut items);
    }

    // Fallback to filesystem `find` only if MediaStore returned nothing (e.g. stripped custom ROM)
    if items.is_empty() {
        let out = runner
            .run_for_device(
                serial,
                &[
                    "shell",
                    "find",
                    "/storage/emulated/0/DCIM",
                    "/storage/emulated/0/Pictures",
                    "/storage/emulated/0/Movies",
                    "/storage/emulated/0/Download",
                    "/storage/emulated/0/Android/media",
                    "/storage/emulated/0/Telegram",
                    "-maxdepth",
                    "6",
                    "-not",
                    "-path",
                    "'*/.*'",
                    "-type",
                    "f",
                    "-exec",
                    "stat",
                    "-c",
                    "'%s|%Y|%n'",
                    "{}",
                    "+",
                ],
                Duration::from_secs(25),
            )
            .await?;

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
            if size_bytes < 1024 || !seen_paths.insert(path.to_string()) {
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
                media_id: None,
                preview_data_url: None,
            });
        }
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

async fn try_fetch_mediaprovider_thumb_bytes(
    runner: &AdbRunner,
    serial: &str,
    media_kind: &str,
    media_id: u64,
) -> Option<Vec<u8>> {
    let candidates = if media_kind == "video" {
        format!(
            "/storage/emulated/0/Movies/.thumbnails/{media_id}.jpg /storage/emulated/0/DCIM/.thumbnails/{media_id}.jpg /storage/emulated/0/Pictures/.thumbnails/{media_id}.jpg"
        )
    } else {
        format!(
            "/storage/emulated/0/Pictures/.thumbnails/{media_id}.jpg /storage/emulated/0/DCIM/.thumbnails/{media_id}.jpg"
        )
    };
    let script = format!("for p in {candidates}; do if [ -s $p ]; then cat $p; break; fi; done");
    let raw = runner
        .run_raw_for_device(serial, &["exec-out", "sh", "-c", &script], Duration::from_secs(6))
        .await
        .ok()?;
    if raw.len() >= 64 && raw.starts_with(&[0xFF, 0xD8]) {
        Some(raw)
    } else {
        None
    }
}

async fn finalize_cached_thumb_bytes(
    raw_jpeg: Vec<u8>,
    max_dim: u32,
    cache_file: &Path,
) -> Option<String> {
    if raw_jpeg.len() < 64 || !raw_jpeg.starts_with(&[0xFF, 0xD8]) {
        return None;
    }
    let final_bytes = if raw_jpeg.len() <= 180 * 1024 {
        raw_jpeg
    } else {
        let dim = max_dim.clamp(160, 1080);
        let raw_clone = raw_jpeg.clone();
        match tokio::task::spawn_blocking(move || decode_and_resize_to_jpeg(&raw_clone, dim)).await
        {
            Ok(Ok(resized)) => resized,
            _ => raw_jpeg,
        }
    };
    if let Some(parent) = cache_file.parent() {
        let _ = fs::create_dir_all(parent);
    }
    let _ = fs::write(cache_file, &final_bytes);
    Some(format!(
        "data:image/jpeg;base64,{}",
        BASE64.encode(&final_bytes)
    ))
}

pub async fn fetch_real_gallery_thumbnail(
    runner: &AdbRunner,
    app_data_dir: &Path,
    serial: &str,
    path: &str,
    media_kind: &str,
    media_id: Option<u64>,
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
        // Fast path for grid thumbnails: use Android MediaProvider's pre-rendered EXIF-oriented .thumbnails/<id>.jpg
        if max_dim <= 400 {
            if let Some(mid) = media_id {
                if let Some(raw_thumb) =
                    try_fetch_mediaprovider_thumb_bytes(runner, serial, "image", mid).await
                {
                    if let Some(url) =
                        finalize_cached_thumb_bytes(raw_thumb, max_dim, &cache_file).await
                    {
                        return Ok(Some(url));
                    }
                }
            }
        }

        // Full-file stream for high-res Lightbox preview (or fallback if .thumbnails/<id>.jpg was missing)
        let raw = runner
            .run_raw_for_device(
                serial,
                &["exec-out", "head", "-c", "18874368", path],
                Duration::from_secs(10),
            )
            .await?;

        if raw.len() >= 64 {
            let dim = max_dim.clamp(160, 1080);
            if let Ok(Ok(jpeg)) =
                tokio::task::spawn_blocking(move || decode_and_resize_to_jpeg(&raw, dim)).await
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

        // Fallback for formats like HEIC/HEIF in high-res Lightbox: use Android's hardware-decoded .thumbnails JPEG
        if let Some(mid) = media_id {
            if let Some(raw_thumb) =
                try_fetch_mediaprovider_thumb_bytes(runner, serial, "image", mid).await
            {
                if let Some(url) =
                    finalize_cached_thumb_bytes(raw_thumb, max_dim, &cache_file).await
                {
                    return Ok(Some(url));
                }
            }
        }

        return Ok(None);
    }

    // Video fast path (Android 10+): read /storage/emulated/0/Movies/.thumbnails/<media_id>.jpg directly
    if let Some(mid) = media_id {
        if let Some(raw_thumb) =
            try_fetch_mediaprovider_thumb_bytes(runner, serial, "video", mid).await
        {
            if let Some(url) = finalize_cached_thumb_bytes(raw_thumb, max_dim, &cache_file).await {
                return Ok(Some(url));
            }
        }
    }

    // Fallback when media_id was not supplied: resolve _id from MediaStore video/media, then check Movies/.thumbnails/<id>.jpg and legacy video/thumbnails
    let file_name = path.rsplit('/').next().unwrap_or("");
    if !file_name.is_empty() {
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
            let mut matched_id: Option<u64> = None;
            for line in q_out.stdout.lines() {
                if line.contains(file_name) {
                    for tok in line.split(|c: char| c == ',' || c.is_whitespace()) {
                        if let Some(id_val) = tok.strip_prefix("_id=") {
                            if let Ok(parsed_id) = id_val.trim().parse::<u64>() {
                                matched_id = Some(parsed_id);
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
                if let Some(raw_thumb) =
                    try_fetch_mediaprovider_thumb_bytes(runner, serial, "video", vid_id).await
                {
                    if let Some(url) =
                        finalize_cached_thumb_bytes(raw_thumb, max_dim, &cache_file).await
                    {
                        return Ok(Some(url));
                    }
                }

                // Legacy Android 8/9 fallback via content://media/external/video/thumbnails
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
                                    if let Some(url) =
                                        finalize_cached_thumb_bytes(raw, 360, &cache_file).await
                                    {
                                        return Ok(Some(url));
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

/// Fetches a batch of grid thumbnails in a single `adb shell` roundtrip by reading Android
/// MediaProvider's pre-rendered `.thumbnails/<media_id>.jpg` files, falling back concurrently
/// for any uncached items without a pre-rendered thumbnail.
pub async fn fetch_real_gallery_thumbnails_batch(
    runner: &AdbRunner,
    app_data_dir: &Path,
    serial: &str,
    requests: &[BatchThumbnailRequestItem],
    max_dim: u32,
) -> Result<Vec<BatchThumbnailResponseItem>, String> {
    if requests.is_empty() {
        return Ok(Vec::new());
    }

    let mut results: Vec<Option<String>> = vec![None; requests.len()];
    let mut need_shell_batch: Vec<(usize, u64, bool)> = Vec::new();
    let mut need_fallback: Vec<usize> = Vec::new();

    for (idx, req) in requests.iter().enumerate() {
        if !is_safe_sdcard_delete_path(&req.path) {
            continue;
        }
        let cache_file = cache_file_for_thumb(app_data_dir, serial, &req.path, max_dim);
        if cache_file.is_file() {
            if let Ok(bytes) = fs::read(&cache_file) {
                results[idx] = Some(format!("data:image/jpeg;base64,{}", BASE64.encode(&bytes)));
                continue;
            }
        }
        if max_dim <= 400 || req.media_kind == "video" {
            if let Some(mid) = req.media_id {
                need_shell_batch.push((idx, mid, req.media_kind == "video"));
                continue;
            }
        }
        need_fallback.push(idx);
    }

    if !need_shell_batch.is_empty() {
        let mut script = String::new();
        for &(idx, mid, is_video) in &need_shell_batch {
            let candidates = if is_video {
                format!(
                    "/storage/emulated/0/Movies/.thumbnails/{mid}.jpg /storage/emulated/0/DCIM/.thumbnails/{mid}.jpg /storage/emulated/0/Pictures/.thumbnails/{mid}.jpg"
                )
            } else {
                format!(
                    "/storage/emulated/0/Pictures/.thumbnails/{mid}.jpg /storage/emulated/0/DCIM/.thumbnails/{mid}.jpg"
                )
            };
            script.push_str(&format!(
                "for p in {candidates}; do if [ -s $p ]; then echo __THB__:{idx}; base64 $p; echo __THE__; break; fi; done; "
            ));
        }

        if let Ok(out) = runner
            .run_for_device(serial, &["shell", &script], Duration::from_secs(12))
            .await
        {
            let mut active_idx: Option<usize> = None;
            let mut b64_buf = String::new();

            for line in out.stdout.lines() {
                let trimmed = line.trim();
                if let Some(idx_str) = trimmed.strip_prefix("__THB__:") {
                    active_idx = idx_str.parse::<usize>().ok();
                    b64_buf.clear();
                } else if trimmed == "__THE__" {
                    if let Some(r_idx) = active_idx.take() {
                        if r_idx < requests.len() {
                            if let Ok(raw_bytes) = BASE64.decode(b64_buf.as_bytes()) {
                                let cache_file = cache_file_for_thumb(
                                    app_data_dir,
                                    serial,
                                    &requests[r_idx].path,
                                    max_dim,
                                );
                                if let Some(data_url) =
                                    finalize_cached_thumb_bytes(raw_bytes, max_dim, &cache_file)
                                        .await
                                {
                                    results[r_idx] = Some(data_url);
                                }
                            }
                        }
                    }
                    b64_buf.clear();
                } else if active_idx.is_some() && !trimmed.is_empty() {
                    b64_buf.push_str(trimmed);
                }
            }
        }

        // Any item whose pre-rendered .thumbnails/<id>.jpg didn't exist on device falls back to direct stream
        for &(idx, _mid, is_video) in &need_shell_batch {
            if results[idx].is_none() && !is_video {
                need_fallback.push(idx);
            }
        }
    }

    // Resolve remaining fallback items in small concurrent chunks of 4
    for chunk in need_fallback.chunks(4) {
        let mut handles = Vec::with_capacity(chunk.len());
        for &idx in chunk {
            let runner_clone = runner.clone();
            let dir_buf = app_data_dir.to_path_buf();
            let serial_str = serial.to_string();
            let req_clone = requests[idx].clone();
            handles.push(tokio::spawn(async move {
                let res = fetch_real_gallery_thumbnail(
                    &runner_clone,
                    &dir_buf,
                    &serial_str,
                    &req_clone.path,
                    &req_clone.media_kind,
                    req_clone.media_id,
                    max_dim,
                )
                .await
                .ok()
                .flatten();
                (idx, res)
            }));
        }
        for h in handles {
            if let Ok((idx, val)) = h.await {
                results[idx] = val;
            }
        }
    }

    Ok(requests
        .iter()
        .enumerate()
        .map(|(idx, req)| BatchThumbnailResponseItem {
            path: req.path.clone(),
            data_url: results[idx].take(),
        })
        .collect())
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

    #[test]
    fn parses_mediastore_rows_with_spaces_and_commas() {
        let sample = "\
Row: 0 _id=1000000030, _size=7833471, date_modified=1740394768, _data=/storage/emulated/0/DCIM/Camera/IMG_20250224_175928.jpg
Row: 1 _id=1000000170, _size=162032, date_modified=1740474156, _data=/storage/emulated/0/Android/media/com.whatsapp/WhatsApp/Media/WhatsApp Images/Photo, 1 (copy).jpg
Row: 2 _id=1000000999, _size=0, date_modified=1740474156, _data=/storage/emulated/0/DCIM/CamScanner/empty.jpg
";
        let mut seen = HashSet::new();
        let mut items = Vec::new();
        parse_mediastore_query_rows(sample, "image", &mut seen, &mut items);
        assert_eq!(items.len(), 2);
        assert_eq!(items[0].media_id, Some(1000000030));
        assert_eq!(items[1].media_id, Some(1000000170));
        assert_eq!(items[1].file_name, "Photo, 1 (copy).jpg");
    }
}
