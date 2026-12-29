use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::HashMap;
use std::sync::{
    atomic::{AtomicBool, Ordering},
    Arc,
};
use std::time::Duration;

use crate::adb::actions::{is_safe_sdcard_delete_path, StorageChecklistItem};
use crate::adb::runner::AdbRunner;
use crate::providers::mock::MockRuntimeState;

pub const STORAGE_SCAN_PROGRESS_EVENT: &str = "storage://scan-progress";

const MB: u64 = 1024 * 1024;
const KB: u64 = 1024;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StorageScanProgressEvent {
    pub serial: String,
    pub stage: String,
    pub percent: u8,
    pub discovered_count: usize,
    pub discovered_bytes: u64,
    pub latest_items: Vec<StorageChecklistItem>,
    pub done: bool,
    pub cancelled: bool,
}

/// Safely single-quotes a verified path for Android's remote `/system/bin/sh` (`mksh`),
/// preserving spaces, parentheses, and unicode while preventing shell metacharacter expansion.
pub fn posix_shell_quote(input: &str) -> String {
    format!("'{}'", input.replace('\'', "'\\''"))
}

#[derive(Debug, Clone)]
pub struct RawScannedFile {
    pub path: String,
    pub file_name: String,
    pub size_bytes: u64,
    pub modified_epoch: u64,
}

pub fn parse_stat_file_lines(output: &str) -> Vec<RawScannedFile> {
    let mut files = Vec::new();
    for line in output.lines() {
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
        let Ok(size_bytes) = size_str.trim().parse::<u64>() else {
            continue;
        };
        let modified_epoch = mtime_str.trim().parse::<u64>().unwrap_or(0);
        let file_name = path.rsplit('/').next().unwrap_or(path).to_string();
        files.push(RawScannedFile {
            path: path.to_string(),
            file_name,
            size_bytes,
            modified_epoch,
        });
    }
    files
}

/// Strips duplicate copy suffixes like `Report (1).pdf`, `Report (2).pdf`, `IMG_001-copy.jpg`
/// down to a normalized stem + extension so identical-byte copies group reliably.
pub fn normalize_duplicate_stem(file_name: &str) -> String {
    let lower = file_name.trim().to_lowercase();
    let (stem, ext) = match lower.rsplit_once('.') {
        Some((s, e)) => (s.trim(), e.trim()),
        None => (lower.as_str(), ""),
    };

    let mut clean_stem = stem.to_string();
    // Strip trailing ` (1)`, ` (2)`, ` - copy`, `_copy`
    if let Some((prefix, suffix)) = clean_stem.rsplit_once('(') {
        if let Some(num_part) = suffix.strip_suffix(')') {
            if !num_part.is_empty() && num_part.chars().all(|c| c.is_ascii_digit()) {
                clean_stem = prefix.trim().to_string();
            }
        }
    }
    for marker in [" - copy", "_copy", "-copy"] {
        if let Some(stripped) = clean_stem.strip_suffix(marker) {
            clean_stem = stripped.trim().to_string();
        }
    }

    if ext.is_empty() {
        clean_stem
    } else {
        format!("{clean_stem}.{ext}")
    }
}

/// Identifies duplicate file candidates that share the exact byte size (>= 512 KB) and normalized filename stem,
/// keeping the oldest original untouched and surfacing newer redundant copies for review.
pub fn detect_duplicate_candidates(files: &[RawScannedFile]) -> Vec<StorageChecklistItem> {
    let mut groups: HashMap<(u64, String), Vec<&RawScannedFile>> = HashMap::new();
    for f in files {
        if f.size_bytes < 512 * KB {
            continue;
        }
        let key = (f.size_bytes, normalize_duplicate_stem(&f.file_name));
        groups.entry(key).or_default().push(f);
    }

    let mut out = Vec::new();
    for ((_size, _stem), mut group) in groups {
        if group.len() < 2 {
            continue;
        }
        // Keep earliest modified (or shortest path) as original; flag subsequent copies
        group.sort_by(|a, b| {
            a.modified_epoch
                .cmp(&b.modified_epoch)
                .then_with(|| a.path.len().cmp(&b.path.len()))
                .then_with(|| a.path.cmp(&b.path))
        });

        let original = group[0];
        for dup in group.iter().skip(1) {
            if dup.path == original.path {
                continue;
            }
            let path_hash = hex::encode(Sha256::digest(dup.path.as_bytes()));
            let match_label = if dup.file_name == original.file_name {
                original
                    .path
                    .trim_start_matches("/storage/emulated/0/")
                    .to_string()
            } else {
                original.file_name.clone()
            };
            out.push(StorageChecklistItem {
                id: format!("dup-{}", &path_hash[..16]),
                title: format!("Duplicate copy: {} (matches {})", dup.file_name, match_label),
                path: dup.path.clone(),
                category: "duplicate".to_string(),
                size_bytes: dup.size_bytes,
                safe_by_default: false,
                action_kind: "delete_path".to_string(),
            });
        }
    }

    out.sort_by(|a, b| b.size_bytes.cmp(&a.size_bytes));
    out.truncate(25);
    out
}

fn is_gallery_managed_media(path: &str) -> bool {
    let lower = path.to_ascii_lowercase();
    let in_gallery_root = lower.starts_with("/storage/emulated/0/dcim/")
        || lower.starts_with("/storage/emulated/0/pictures/")
        || lower.starts_with("/storage/emulated/0/movies/");
    if !in_gallery_root {
        return false;
    }
    lower.ends_with(".jpg")
        || lower.ends_with(".jpeg")
        || lower.ends_with(".png")
        || lower.ends_with(".webp")
        || lower.ends_with(".mp4")
        || lower.ends_with(".mov")
        || lower.ends_with(".mkv")
        || lower.ends_with(".webm")
        || lower.ends_with(".3gp")
}

pub fn mock_storage_stages(serial: &str, mock_state: &MockRuntimeState) -> Vec<(&'static str, u8, Vec<StorageChecklistItem>)> {
    let deleted = mock_state.deleted_paths.get(serial);
    let caches_already_trimmed = mock_state.caches_trimmed.contains(serial);
    let keep = |item: &StorageChecklistItem| -> bool {
        if item.action_kind == "trim_caches" {
            return !caches_already_trimmed;
        }
        !deleted.map(|s| s.contains(&item.path)).unwrap_or(false)
    };

    let stage1: Vec<StorageChecklistItem> = vec![
        StorageChecklistItem {
            id: "sys-trim-caches".to_string(),
            title: "System & app temporary caches".to_string(),
            path: "pm trim-caches (all user app cache directories)".to_string(),
            category: "cache".to_string(),
            size_bytes: 1420 * MB,
            safe_by_default: true,
            action_kind: "trim_caches".to_string(),
        },
        StorageChecklistItem {
            id: "dcim-thumbs".to_string(),
            title: "Camera & Gallery thumbnail cache".to_string(),
            path: "/storage/emulated/0/DCIM/.thumbnails".to_string(),
            category: "cache".to_string(),
            size_bytes: 640 * MB,
            safe_by_default: true,
            action_kind: "delete_path".to_string(),
        },
        StorageChecklistItem {
            id: "temp-logs".to_string(),
            title: "OEM crash dump & debug logs".to_string(),
            path: "/storage/emulated/0/MIUI/debug_log".to_string(),
            category: "temp".to_string(),
            size_bytes: 310 * MB,
            safe_by_default: true,
            action_kind: "delete_path".to_string(),
        },
    ]
    .into_iter()
    .filter(keep)
    .collect();

    let stage2: Vec<StorageChecklistItem> = vec![
        StorageChecklistItem {
            id: "tg-app-cache".to_string(),
            title: "Telegram temporary media cache".to_string(),
            path: "/storage/emulated/0/Android/data/org.telegram.messenger/cache".to_string(),
            category: "messenger".to_string(),
            size_bytes: 580 * MB,
            safe_by_default: true,
            action_kind: "delete_path".to_string(),
        },
        StorageChecklistItem {
            id: "wa-sent-vid".to_string(),
            title: "WhatsApp duplicated Sent videos".to_string(),
            path: "/storage/emulated/0/Android/media/com.whatsapp/WhatsApp/Media/WhatsApp Video/Sent".to_string(),
            category: "messenger".to_string(),
            size_bytes: 920 * MB,
            safe_by_default: false,
            action_kind: "delete_path".to_string(),
        },
        StorageChecklistItem {
            id: "wa-gifs".to_string(),
            title: "WhatsApp cached Animated GIFs".to_string(),
            path: "/storage/emulated/0/Android/media/com.whatsapp/WhatsApp/Media/WhatsApp Animated Gifs".to_string(),
            category: "messenger".to_string(),
            size_bytes: 215 * MB,
            safe_by_default: false,
            action_kind: "delete_path".to_string(),
        },
        StorageChecklistItem {
            id: "tg-dl-streams".to_string(),
            title: "Telegram downloaded video streams".to_string(),
            path: "/storage/emulated/0/Movies/Telegram".to_string(),
            category: "messenger".to_string(),
            size_bytes: 740 * MB,
            safe_by_default: false,
            action_kind: "delete_path".to_string(),
        },
    ]
    .into_iter()
    .filter(keep)
    .collect();

    let stage3: Vec<StorageChecklistItem> = vec![
        StorageChecklistItem {
            id: "apk-1".to_string(),
            title: "Leftover installer: GenshinImpact_Updater_v5.apk".to_string(),
            path: "/storage/emulated/0/Download/GenshinImpact_Updater_v5.apk".to_string(),
            category: "apk".to_string(),
            size_bytes: 385 * MB,
            safe_by_default: true,
            action_kind: "delete_path".to_string(),
        },
        StorageChecklistItem {
            id: "apk-2".to_string(),
            title: "Leftover installer: VLC-Android-arm64.apk".to_string(),
            path: "/storage/emulated/0/Download/VLC-Android-arm64.apk".to_string(),
            category: "apk".to_string(),
            size_bytes: 58 * MB,
            safe_by_default: true,
            action_kind: "delete_path".to_string(),
        },
        StorageChecklistItem {
            id: "large-ota-zip".to_string(),
            title: "Large archive: HyperOS_OTA_Manual_Package.zip".to_string(),
            path: "/storage/emulated/0/Download/HyperOS_OTA_Manual_Package.zip".to_string(),
            category: "large".to_string(),
            size_bytes: 1940 * MB,
            safe_by_default: false,
            action_kind: "delete_path".to_string(),
        },
        StorageChecklistItem {
            id: "large-export".to_string(),
            title: "Large file: CapCut_Draft_Export_4K.mp4".to_string(),
            path: "/storage/emulated/0/Download/CapCut_Draft_Export_4K.mp4".to_string(),
            category: "large".to_string(),
            size_bytes: 1120 * MB,
            safe_by_default: false,
            action_kind: "delete_path".to_string(),
        },
    ]
    .into_iter()
    .filter(keep)
    .collect();

    let stage4: Vec<StorageChecklistItem> = vec![
        StorageChecklistItem {
            id: "dup-1".to_string(),
            title: "Duplicate copy: GenshinImpact_Updater_v5 (1).apk (matches GenshinImpact_Updater_v5.apk)".to_string(),
            path: "/storage/emulated/0/Download/GenshinImpact_Updater_v5 (1).apk".to_string(),
            category: "duplicate".to_string(),
            size_bytes: 385 * MB,
            safe_by_default: false,
            action_kind: "delete_path".to_string(),
        },
        StorageChecklistItem {
            id: "dup-2".to_string(),
            title: "Duplicate copy: Trip_Itinerary_2026 (1).pdf (matches Trip_Itinerary_2026.pdf)".to_string(),
            path: "/storage/emulated/0/Documents/Trip_Itinerary_2026 (1).pdf".to_string(),
            category: "duplicate".to_string(),
            size_bytes: 24 * MB,
            safe_by_default: false,
            action_kind: "delete_path".to_string(),
        },
    ]
    .into_iter()
    .filter(keep)
    .collect();

    let stage5: Vec<StorageChecklistItem> = vec![
        StorageChecklistItem {
            id: "empty-1".to_string(),
            title: "Empty folder: Download/OldTempUnpack".to_string(),
            path: "/storage/emulated/0/Download/OldTempUnpack".to_string(),
            category: "empty".to_string(),
            size_bytes: 0,
            safe_by_default: true,
            action_kind: "delete_path".to_string(),
        },
        StorageChecklistItem {
            id: "empty-2".to_string(),
            title: "Empty folder: Documents/ExportStaging".to_string(),
            path: "/storage/emulated/0/Documents/ExportStaging".to_string(),
            category: "empty".to_string(),
            size_bytes: 0,
            safe_by_default: true,
            action_kind: "delete_path".to_string(),
        },
    ]
    .into_iter()
    .filter(keep)
    .collect();

    vec![
        ("Scanning system & thumbnail caches", 20, stage1),
        ("Checking WhatsApp & Telegram media caches", 45, stage2),
        ("Scanning shared folders for APKs & large files", 72, stage3),
        ("Detecting duplicate file candidates", 88, stage4),
        ("Checking abandoned empty folders", 100, stage5),
    ]
}

pub async fn scan_mock_storage_streaming<F>(
    serial: &str,
    mock_state: &MockRuntimeState,
    cancel_flag: &Arc<AtomicBool>,
    mut on_progress: F,
) -> Result<Vec<StorageChecklistItem>, String>
where
    F: FnMut(StorageScanProgressEvent),
{
    let stages = mock_storage_stages(serial, mock_state);
    let mut accumulated: Vec<StorageChecklistItem> = Vec::new();
    let mut total_bytes: u64 = 0;

    for (idx, (stage_label, pct, batch)) in stages.into_iter().enumerate() {
        if cancel_flag.load(Ordering::Relaxed) {
            on_progress(StorageScanProgressEvent {
                serial: serial.to_string(),
                stage: "Scan cancelled".to_string(),
                percent: pct,
                discovered_count: accumulated.len(),
                discovered_bytes: total_bytes,
                latest_items: Vec::new(),
                done: true,
                cancelled: true,
            });
            return Ok(accumulated);
        }

        tokio::time::sleep(Duration::from_millis(95)).await;

        for item in &batch {
            total_bytes = total_bytes.saturating_add(item.size_bytes);
        }
        accumulated.extend(batch.clone());

        let is_last = idx == 4;
        on_progress(StorageScanProgressEvent {
            serial: serial.to_string(),
            stage: if is_last {
                "Scan complete".to_string()
            } else {
                stage_label.to_string()
            },
            percent: pct,
            discovered_count: accumulated.len(),
            discovered_bytes: total_bytes,
            latest_items: batch,
            done: is_last,
            cancelled: false,
        });
    }

    Ok(accumulated)
}

async fn probe_folder_sizes_kb(
    runner: &AdbRunner,
    serial: &str,
    paths: &[&str],
) -> HashMap<String, u64> {
    let mut args: Vec<&str> = vec!["shell", "du", "-sk"];
    for p in paths {
        args.push(p);
    }

    // Wrap each path in single quotes via a safe array call so paths with spaces (e.g. `WhatsApp Video/Sent`) don't split in remote mksh
    let quoted: Vec<String> = paths.iter().map(|p| posix_shell_quote(p)).collect();
    let mut quoted_args: Vec<&str> = vec!["shell", "du", "-sk"];
    for q in &quoted {
        quoted_args.push(q.as_str());
    }

    let mut sizes = HashMap::new();
    if let Ok(out) = runner
        .run_for_device(serial, &quoted_args, Duration::from_secs(10))
        .await
    {
        for line in out.stdout.lines() {
            let trimmed = line.trim();
            let Some((kb_str, path_part)) = trimmed
                .split_once('\t')
                .or_else(|| trimmed.split_once(' '))
            else {
                continue;
            };
            if let Ok(kb) = kb_str.trim().parse::<u64>() {
                let clean_path = path_part.trim().to_string();
                sizes.insert(clean_path, kb);
            }
        }
    }
    let _ = args;
    sizes
}

pub async fn scan_real_storage_streaming<F>(
    runner: &AdbRunner,
    serial: &str,
    cancel_flag: &Arc<AtomicBool>,
    mut on_progress: F,
) -> Result<Vec<StorageChecklistItem>, String>
where
    F: FnMut(StorageScanProgressEvent),
{
    let mut accumulated: Vec<StorageChecklistItem> = Vec::new();
    let mut total_bytes: u64 = 0;

    let check_cancelled = |pct: u8,
                           acc: &Vec<StorageChecklistItem>,
                           bytes: u64,
                           emit: &mut F|
     -> bool {
        if cancel_flag.load(Ordering::Relaxed) {
            emit(StorageScanProgressEvent {
                serial: serial.to_string(),
                stage: "Scan cancelled".to_string(),
                percent: pct,
                discovered_count: acc.len(),
                discovered_bytes: bytes,
                latest_items: Vec::new(),
                done: true,
                cancelled: true,
            });
            true
        } else {
            false
        }
    };

    // ==================== STAGE 1: System, Thumbnail & OEM Debug Caches ====================
    on_progress(StorageScanProgressEvent {
        serial: serial.to_string(),
        stage: "Scanning system & thumbnail caches".to_string(),
        percent: 8,
        discovered_count: 0,
        discovered_bytes: 0,
        latest_items: Vec::new(),
        done: false,
        cancelled: false,
    });

    let mut stage1_batch = vec![StorageChecklistItem {
        id: "sys-trim-caches".to_string(),
        title: "System & app temporary caches".to_string(),
        path: "pm trim-caches (reclaims non-essential app caches)".to_string(),
        category: "cache".to_string(),
        size_bytes: 512 * MB,
        safe_by_default: true,
        action_kind: "trim_caches".to_string(),
    }];

    let cache_targets: &[(&str, &str, &str)] = &[
        (
            "/storage/emulated/0/DCIM/.thumbnails",
            "Camera & DCIM thumbnail cache",
            "cache",
        ),
        (
            "/storage/emulated/0/Pictures/.thumbnails",
            "Pictures thumbnail cache",
            "cache",
        ),
        (
            "/storage/emulated/0/Movies/.thumbnails",
            "Video thumbnail cache",
            "cache",
        ),
        (
            "/storage/emulated/0/MIUI/debug_log",
            "Xiaomi / HyperOS debug logs",
            "temp",
        ),
        (
            "/storage/emulated/0/ColorOS/Log",
            "ColorOS diagnostic logs",
            "temp",
        ),
        (
            "/storage/emulated/0/Android/data/com.miui.gallery/files/gallery_disk_cache",
            "Gallery disk preview cache",
            "cache",
        ),
    ];

    let cache_paths: Vec<&str> = cache_targets.iter().map(|(p, _, _)| *p).collect();
    let cache_sizes = probe_folder_sizes_kb(runner, serial, &cache_paths).await;
    for (idx, (path, label, cat)) in cache_targets.iter().enumerate() {
        if let Some(&kb) = cache_sizes.get(*path) {
            if kb >= 512 && is_safe_sdcard_delete_path(path) {
                stage1_batch.push(StorageChecklistItem {
                    id: format!("real-cache-{idx}"),
                    title: (*label).to_string(),
                    path: (*path).to_string(),
                    category: (*cat).to_string(),
                    size_bytes: kb * 1024,
                    safe_by_default: true,
                    action_kind: "delete_path".to_string(),
                });
            }
        }
    }

    for item in &stage1_batch {
        total_bytes = total_bytes.saturating_add(item.size_bytes);
    }
    accumulated.extend(stage1_batch.clone());
    on_progress(StorageScanProgressEvent {
        serial: serial.to_string(),
        stage: "Checking WhatsApp & Telegram media caches".to_string(),
        percent: 24,
        discovered_count: accumulated.len(),
        discovered_bytes: total_bytes,
        latest_items: stage1_batch,
        done: false,
        cancelled: false,
    });

    if check_cancelled(24, &accumulated, total_bytes, &mut on_progress) {
        return Ok(accumulated);
    }

    // ==================== STAGE 2: WhatsApp & Telegram Media Caches ====================
    let messenger_targets: &[(&str, &str, bool)] = &[
        (
            "/storage/emulated/0/Android/data/org.telegram.messenger/cache",
            "Telegram temporary media cache",
            true,
        ),
        (
            "/storage/emulated/0/Android/data/org.thunderdog.challegram/cache",
            "Telegram X temporary media cache",
            true,
        ),
        (
            "/storage/emulated/0/Android/media/com.whatsapp/WhatsApp/Media/WhatsApp Video/Sent",
            "WhatsApp duplicated Sent videos",
            false,
        ),
        (
            "/storage/emulated/0/WhatsApp/Media/WhatsApp Video/Sent",
            "WhatsApp duplicated Sent videos (legacy)",
            false,
        ),
        (
            "/storage/emulated/0/Android/media/com.whatsapp/WhatsApp/Media/WhatsApp Images/Sent",
            "WhatsApp duplicated Sent images",
            false,
        ),
        (
            "/storage/emulated/0/WhatsApp/Media/WhatsApp Images/Sent",
            "WhatsApp duplicated Sent images (legacy)",
            false,
        ),
        (
            "/storage/emulated/0/Android/media/com.whatsapp/WhatsApp/Media/WhatsApp Animated Gifs",
            "WhatsApp cached Animated GIFs",
            false,
        ),
        (
            "/storage/emulated/0/Android/media/com.whatsapp/WhatsApp/Media/WhatsApp Stickers",
            "WhatsApp saved sticker packs",
            false,
        ),
        (
            "/storage/emulated/0/Telegram/Telegram Video",
            "Telegram downloaded videos",
            false,
        ),
        (
            "/storage/emulated/0/Telegram/Telegram Images",
            "Telegram downloaded images",
            false,
        ),
        (
            "/storage/emulated/0/Movies/Telegram",
            "Telegram saved video streams",
            false,
        ),
        (
            "/storage/emulated/0/Pictures/Telegram",
            "Telegram saved image cache",
            false,
        ),
    ];

    let msg_paths: Vec<&str> = messenger_targets.iter().map(|(p, _, _)| *p).collect();
    let msg_sizes = probe_folder_sizes_kb(runner, serial, &msg_paths).await;
    let mut stage2_batch = Vec::new();
    for (idx, (path, label, safe_default)) in messenger_targets.iter().enumerate() {
        if let Some(&kb) = msg_sizes.get(*path) {
            if kb >= 1024 && is_safe_sdcard_delete_path(path) {
                stage2_batch.push(StorageChecklistItem {
                    id: format!("real-msg-{idx}"),
                    title: (*label).to_string(),
                    path: (*path).to_string(),
                    category: "messenger".to_string(),
                    size_bytes: kb * 1024,
                    safe_by_default: *safe_default,
                    action_kind: "delete_path".to_string(),
                });
            }
        }
    }

    for item in &stage2_batch {
        total_bytes = total_bytes.saturating_add(item.size_bytes);
    }
    accumulated.extend(stage2_batch.clone());
    on_progress(StorageScanProgressEvent {
        serial: serial.to_string(),
        stage: "Scanning shared folders for APKs & large files".to_string(),
        percent: 50,
        discovered_count: accumulated.len(),
        discovered_bytes: total_bytes,
        latest_items: stage2_batch,
        done: false,
        cancelled: false,
    });

    if check_cancelled(50, &accumulated, total_bytes, &mut on_progress) {
        return Ok(accumulated);
    }

    // ==================== STAGE 3 & 4: Shared Folders (APKs, Large Files & Duplicates) ====================
    let shared_find = runner
        .run_for_device(
            serial,
            &[
                "shell",
                "find",
                "/storage/emulated/0/Download",
                "/storage/emulated/0/Documents",
                "/storage/emulated/0/Movies",
                "/storage/emulated/0/Music",
                "/storage/emulated/0/Recordings",
                "/storage/emulated/0/Pictures",
                "-maxdepth",
                "4",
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
            Duration::from_secs(18),
        )
        .await;

    let scanned_files = match shared_find {
        Ok(out) => parse_stat_file_lines(&out.stdout),
        Err(_) => Vec::new(),
    };

    if check_cancelled(72, &accumulated, total_bytes, &mut on_progress) {
        return Ok(accumulated);
    }

    let duplicates = detect_duplicate_candidates(&scanned_files);
    let duplicate_paths: std::collections::HashSet<&str> =
        duplicates.iter().map(|d| d.path.as_str()).collect();

    let mut stage3_apks = Vec::new();
    let mut stage3_large = Vec::new();

    for (idx, file) in scanned_files.iter().enumerate() {
        if duplicate_paths.contains(file.path.as_str()) {
            continue;
        }
        let lower = file.file_name.to_ascii_lowercase();
        if lower.ends_with(".apk") || lower.ends_with(".xapk") || lower.ends_with(".apks") {
            stage3_apks.push(StorageChecklistItem {
                id: format!("real-apk-{idx}"),
                title: format!("Leftover installer: {}", file.file_name),
                path: file.path.clone(),
                category: "apk".to_string(),
                size_bytes: file.size_bytes,
                safe_by_default: true,
                action_kind: "delete_path".to_string(),
            });
        } else if file.size_bytes >= 50 * MB && !is_gallery_managed_media(&file.path) {
            stage3_large.push(StorageChecklistItem {
                id: format!("real-large-{idx}"),
                title: format!("Large file: {}", file.file_name),
                path: file.path.clone(),
                category: "large".to_string(),
                size_bytes: file.size_bytes,
                safe_by_default: false,
                action_kind: "delete_path".to_string(),
            });
        }
    }

    stage3_apks.sort_by(|a, b| b.size_bytes.cmp(&a.size_bytes));
    stage3_apks.truncate(30);
    stage3_large.sort_by(|a, b| b.size_bytes.cmp(&a.size_bytes));
    stage3_large.truncate(30);

    let mut stage3_batch = stage3_apks;
    stage3_batch.extend(stage3_large);

    for item in &stage3_batch {
        total_bytes = total_bytes.saturating_add(item.size_bytes);
    }
    accumulated.extend(stage3_batch.clone());
    on_progress(StorageScanProgressEvent {
        serial: serial.to_string(),
        stage: "Detecting duplicate file candidates".to_string(),
        percent: 78,
        discovered_count: accumulated.len(),
        discovered_bytes: total_bytes,
        latest_items: stage3_batch,
        done: false,
        cancelled: false,
    });

    if check_cancelled(78, &accumulated, total_bytes, &mut on_progress) {
        return Ok(accumulated);
    }

    for item in &duplicates {
        total_bytes = total_bytes.saturating_add(item.size_bytes);
    }
    accumulated.extend(duplicates.clone());
    on_progress(StorageScanProgressEvent {
        serial: serial.to_string(),
        stage: "Checking abandoned empty folders".to_string(),
        percent: 90,
        discovered_count: accumulated.len(),
        discovered_bytes: total_bytes,
        latest_items: duplicates,
        done: false,
        cancelled: false,
    });

    if check_cancelled(90, &accumulated, total_bytes, &mut on_progress) {
        return Ok(accumulated);
    }

    // ==================== STAGE 5: Empty Folders ====================
    let mut stage5_empty = Vec::new();
    if let Ok(empty_out) = runner
        .run_for_device(
            serial,
            &[
                "shell",
                "find",
                "/storage/emulated/0/Download",
                "/storage/emulated/0/Documents",
                "/storage/emulated/0/Pictures",
                "/storage/emulated/0/Movies",
                "/storage/emulated/0/Music",
                "-mindepth",
                "1",
                "-maxdepth",
                "3",
                "-not",
                "-path",
                "'*/.*'",
                "-type",
                "d",
                "-empty",
            ],
            Duration::from_secs(8),
        )
        .await
    {
        for (idx, line) in empty_out.stdout.lines().enumerate() {
            let path = line.trim();
            if !is_safe_sdcard_delete_path(path) {
                continue;
            }
            let rel = path.trim_start_matches("/storage/emulated/0/");
            stage5_empty.push(StorageChecklistItem {
                id: format!("real-empty-{idx}"),
                title: format!("Empty folder: {rel}"),
                path: path.to_string(),
                category: "empty".to_string(),
                size_bytes: 0,
                safe_by_default: true,
                action_kind: "delete_path".to_string(),
            });
            if stage5_empty.len() >= 15 {
                break;
            }
        }
    }

    accumulated.extend(stage5_empty.clone());
    on_progress(StorageScanProgressEvent {
        serial: serial.to_string(),
        stage: "Scan complete".to_string(),
        percent: 100,
        discovered_count: accumulated.len(),
        discovered_bytes: total_bytes,
        latest_items: stage5_empty,
        done: true,
        cancelled: false,
    });

    Ok(accumulated)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn quotes_posix_paths_safely_without_injection() {
        assert_eq!(
            posix_shell_quote("/storage/emulated/0/WhatsApp Video/Sent"),
            "'/storage/emulated/0/WhatsApp Video/Sent'"
        );
        assert_eq!(
            posix_shell_quote("/storage/emulated/0/Download/Refa's File (1).apk"),
            "'/storage/emulated/0/Download/Refa'\\''s File (1).apk'"
        );
    }

    #[test]
    fn normalizes_stems_and_detects_duplicate_copies() {
        assert_eq!(
            normalize_duplicate_stem("GenshinImpact_Updater (1).apk"),
            "genshinimpact_updater.apk"
        );
        assert_eq!(
            normalize_duplicate_stem("Invoice_2026 - Copy.pdf"),
            "invoice_2026.pdf"
        );

        let raw = "\
403701760|1798000000|/storage/emulated/0/Download/Updater.apk
403701760|1798050000|/storage/emulated/0/Download/Updater (1).apk
1048576|1798000000|/storage/emulated/0/Documents/Homework.pdf
1048576|1798060000|/storage/emulated/0/Download/Homework.pdf
4096|1798000000|/storage/emulated/0/Download/tiny.txt
4096|1798000100|/storage/emulated/0/Download/tiny (1).txt
";
        let parsed = parse_stat_file_lines(raw);
        assert_eq!(parsed.len(), 6);

        let dups = detect_duplicate_candidates(&parsed);
        assert_eq!(dups.len(), 2);
        assert_ne!(dups[0].id, dups[1].id);
        assert_eq!(dups[0].path, "/storage/emulated/0/Download/Updater (1).apk");
        assert_eq!(dups[0].category, "duplicate");
        assert!(!dups[0].safe_by_default);
    }

    #[tokio::test]
    async fn cancellable_mock_storage_scan_halts_early() {
        let mock_state = MockRuntimeState {
            enabled: true,
            ..Default::default()
        };
        let cancel = Arc::new(AtomicBool::new(false));
        let cancel_clone = cancel.clone();
        let mut events = Vec::new();

        let items = scan_mock_storage_streaming("mock-poco-x6-pro", &mock_state, &cancel, |evt| {
            if evt.percent >= 20 {
                cancel_clone.store(true, Ordering::Relaxed);
            }
            events.push(evt);
        })
        .await
        .unwrap();

        assert!(events.last().unwrap().cancelled);
        assert!(items.len() < 12);
    }
}
