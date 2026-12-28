use serde::{Deserialize, Serialize};
use std::time::Duration;

use crate::adb::runner::AdbRunner;

const MB: u64 = 1024 * 1024;

/// Hard-blocked packages that must never be uninstalled via --user 0 to prevent OEM recovery bootloops.
const PROTECTED_SYSTEM_PACKAGES: &[&str] = &[
    "com.miui.securitycenter",
    "com.xiaomi.finddevice",
    "com.miui.home",
    "com.android.systemui",
    "com.android.settings",
    "com.android.phone",
    "com.google.android.gms",
    "com.google.android.gsf",
    "com.android.vending",
    "com.samsung.android.knox.containercore",
    "com.sec.android.app.launcher",
];

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BloatPresetItem {
    pub id: String,
    pub package_name: String,
    pub label: String,
    pub description: String,
    pub safety_tier: String,
    pub default_checked: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StorageChecklistItem {
    pub id: String,
    pub title: String,
    pub path: String,
    pub category: String, // "cache" | "apk" | "media" | "large" | "temp"
    pub size_bytes: u64,
    pub safe_by_default: bool,
    pub action_kind: String, // "trim_caches" | "delete_path"
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SecurityFinding {
    pub package_name: String,
    pub installer: String,
    pub risk_note: String,
    pub severity: String, // "review" | "info"
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SecurityOverview {
    pub total_user_apps: usize,
    pub sideloaded_count: usize,
    pub findings: Vec<SecurityFinding>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExecutePlanRequest {
    pub serial: String,
    pub debloat_packages: Vec<String>,
    pub enable_private_dns: bool,
    pub trim_system_caches: bool,
    pub delete_storage_paths: Vec<String>,
    pub run_security_audit: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExecutionStepLog {
    pub label: String,
    pub success: bool,
    pub detail: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExecutePlanReport {
    pub total_requested: usize,
    pub succeeded_count: usize,
    pub steps: Vec<ExecutionStepLog>,
}

pub fn is_valid_package_name(pkg: &str) -> bool {
    let trimmed = pkg.trim();
    if trimmed.len() < 5 || trimmed.len() > 160 || !trimmed.contains('.') {
        return false;
    }
    for segment in trimmed.split('.') {
        if segment.is_empty() {
            return false;
        }
        let mut chars = segment.chars();
        let Some(first) = chars.next() else {
            return false;
        };
        if !first.is_ascii_alphabetic() {
            return false;
        }
        if !chars.all(|c| c.is_ascii_alphanumeric() || c == '_') {
            return false;
        }
    }
    true
}

pub fn is_protected_package(pkg: &str) -> bool {
    let lower = pkg.trim().to_lowercase();
    PROTECTED_SYSTEM_PACKAGES.iter().any(|p| *p == lower)
}

pub fn is_safe_sdcard_delete_path(path: &str) -> bool {
    let trimmed = path.trim();
    let prefix = "/storage/emulated/0/";
    if !trimmed.starts_with(prefix) {
        return false;
    }
    if trimmed.contains("..")
        || trimmed.contains('\0')
        || trimmed.contains('\n')
        || trimmed.contains('\r')
    {
        return false;
    }
    let rel = trimmed[prefix.len()..].trim_matches('/');
    if rel.is_empty() {
        return false;
    }
    let segments: Vec<&str> = rel.split('/').filter(|s| !s.is_empty()).collect();
    // Require at least 2 path segments below /storage/emulated/0 so top-level DCIM, Download, Pictures etc. are never wiped
    if segments.len() < 2 {
        return false;
    }
    if segments[0].eq_ignore_ascii_case("Android")
        && segments.get(1).map(|s| s.eq_ignore_ascii_case("obb")).unwrap_or(false)
    {
        return false;
    }
    true
}

pub fn presets_for_catalog(catalog_key: &str) -> Vec<BloatPresetItem> {
    match catalog_key {
        "xiaomi" => vec![
            BloatPresetItem {
                id: "msa".to_string(),
                package_name: "com.miui.msa.global".to_string(),
                label: "MIUI / HyperOS System Ads (MSA)".to_string(),
                description: "Removes system-wide banner and splash ad delivery service".to_string(),
                safety_tier: "Recommended".to_string(),
                default_checked: true,
            },
            BloatPresetItem {
                id: "analytics".to_string(),
                package_name: "com.miui.analytics".to_string(),
                label: "Xiaomi Analytics Tracker".to_string(),
                description: "Stops background usage telemetry and ad-targeting wakeups".to_string(),
                safety_tier: "Recommended".to_string(),
                default_checked: true,
            },
            BloatPresetItem {
                id: "carousel".to_string(),
                package_name: "com.miui.android.fashiongallery".to_string(),
                label: "Wallpaper Carousel / Glance Ads".to_string(),
                description: "Removes lock-screen sponsored stories and background image fetches".to_string(),
                safety_tier: "Recommended".to_string(),
                default_checked: true,
            },
            BloatPresetItem {
                id: "daemon".to_string(),
                package_name: "com.miui.daemon".to_string(),
                label: "MIUI Diagnostic Daemon".to_string(),
                description: "Reduces idle CPU logging and battery drain".to_string(),
                safety_tier: "Recommended".to_string(),
                default_checked: false,
            },
        ],
        "samsung" => vec![
            BloatPresetItem {
                id: "smax".to_string(),
                package_name: "com.samsung.android.smax".to_string(),
                label: "Samsung Free / News Feed".to_string(),
                description: "Disables sponsored home-screen content feed".to_string(),
                safety_tier: "Recommended".to_string(),
                default_checked: true,
            },
            BloatPresetItem {
                id: "appcloud".to_string(),
                package_name: "com.aura.oobe.samsung".to_string(),
                label: "AppCloud Promo Installer".to_string(),
                description: "Prevents suggested game/app prompts after One UI updates".to_string(),
                safety_tier: "Recommended".to_string(),
                default_checked: true,
            },
            BloatPresetItem {
                id: "marketing".to_string(),
                package_name: "com.samsung.android.rubin.app".to_string(),
                label: "Customization Service Ads".to_string(),
                description: "Stops background profile tracking for promotional notifications".to_string(),
                safety_tier: "Recommended".to_string(),
                default_checked: true,
            },
            BloatPresetItem {
                id: "fbstub".to_string(),
                package_name: "com.facebook.system".to_string(),
                label: "Meta App Installer Stub".to_string(),
                description: "Removes preinstalled background Meta updater service".to_string(),
                safety_tier: "Recommended".to_string(),
                default_checked: false,
            },
        ],
        "oplus" => vec![
            BloatPresetItem {
                id: "hotapps".to_string(),
                package_name: "com.nearme.gamecenter".to_string(),
                label: "Hot Apps & Game Center Promos".to_string(),
                description: "Removes promotional home-screen folder pushes".to_string(),
                safety_tier: "Recommended".to_string(),
                default_checked: true,
            },
            BloatPresetItem {
                id: "glance".to_string(),
                package_name: "com.glance.internet".to_string(),
                label: "Lock-Screen Glance Feed".to_string(),
                description: "Disables lock-screen ad cards and data wakeups".to_string(),
                safety_tier: "Recommended".to_string(),
                default_checked: true,
            },
            BloatPresetItem {
                id: "analytics_oplus".to_string(),
                package_name: "com.oplus.statistics.rom".to_string(),
                label: "ColorOS / Realme Telemetry".to_string(),
                description: "Stops background diagnostic event uploads".to_string(),
                safety_tier: "Recommended".to_string(),
                default_checked: true,
            },
        ],
        _ => vec![
            BloatPresetItem {
                id: "fbservices".to_string(),
                package_name: "com.facebook.services".to_string(),
                label: "Preinstalled Meta Background Service".to_string(),
                description: "Removes factory background Meta stub if present".to_string(),
                safety_tier: "Recommended".to_string(),
                default_checked: true,
            },
            BloatPresetItem {
                id: "partnerbookmarks".to_string(),
                package_name: "com.android.BookmarkProvider".to_string(),
                label: "Carrier Partner Bookmarks".to_string(),
                description: "Removes preloaded sponsor browser bookmarks".to_string(),
                safety_tier: "Recommended".to_string(),
                default_checked: true,
            },
            BloatPresetItem {
                id: "feedback".to_string(),
                package_name: "com.google.android.feedback".to_string(),
                label: "Market Feedback Agent".to_string(),
                description: "Stops background crash telemetry reporting service".to_string(),
                safety_tier: "Recommended".to_string(),
                default_checked: false,
            },
        ],
    }
}

pub fn mock_storage_checklist() -> Vec<StorageChecklistItem> {
    vec![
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
            title: "Gallery regenerate-able thumbnail cache".to_string(),
            path: "/storage/emulated/0/DCIM/.thumbnails".to_string(),
            category: "cache".to_string(),
            size_bytes: 640 * MB,
            safe_by_default: true,
            action_kind: "delete_path".to_string(),
        },
        StorageChecklistItem {
            id: "apk-1".to_string(),
            title: "Leftover game installer package (.apk)".to_string(),
            path: "/storage/emulated/0/Download/GenshinImpact_Updater_v5.apk".to_string(),
            category: "apk".to_string(),
            size_bytes: 385 * MB,
            safe_by_default: true,
            action_kind: "delete_path".to_string(),
        },
        StorageChecklistItem {
            id: "apk-2".to_string(),
            title: "Old sideloaded utility installer (.apk)".to_string(),
            path: "/storage/emulated/0/Download/VLC-Android-arm64-old.apk".to_string(),
            category: "apk".to_string(),
            size_bytes: 58 * MB,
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
        StorageChecklistItem {
            id: "wa-sent".to_string(),
            title: "WhatsApp duplicated Sent videos folder".to_string(),
            path: "/storage/emulated/0/Android/media/com.whatsapp/WhatsApp/Media/WhatsApp Video/Sent".to_string(),
            category: "media".to_string(),
            size_bytes: 920 * MB,
            safe_by_default: false,
            action_kind: "delete_path".to_string(),
        },
        StorageChecklistItem {
            id: "tg-cache".to_string(),
            title: "Telegram downloaded video stream cache".to_string(),
            path: "/storage/emulated/0/Download/Telegram/cache_streams".to_string(),
            category: "media".to_string(),
            size_bytes: 515 * MB,
            safe_by_default: false,
            action_kind: "delete_path".to_string(),
        },
        StorageChecklistItem {
            id: "large-rec".to_string(),
            title: "Old 60fps screen recording (verify before deleting)".to_string(),
            path: "/storage/emulated/0/Movies/ScreenRecorder/Screenrecord-2026-10-14.mp4".to_string(),
            category: "large".to_string(),
            size_bytes: 1840 * MB,
            safe_by_default: false,
            action_kind: "delete_path".to_string(),
        },
    ]
}

pub async fn scan_real_storage_checklist(
    runner: &AdbRunner,
    serial: &str,
) -> Result<Vec<StorageChecklistItem>, String> {
    let mut items = vec![StorageChecklistItem {
        id: "sys-trim-caches".to_string(),
        title: "System & app temporary caches".to_string(),
        path: "pm trim-caches (reclaims non-essential app caches)".to_string(),
        category: "cache".to_string(),
        size_bytes: 512 * MB,
        safe_by_default: true,
        action_kind: "trim_caches".to_string(),
    }];

    // Check DCIM/.thumbnails size if present
    if let Ok(out) = runner
        .run_for_device(
            serial,
            &["shell", "du", "-sk", "/storage/emulated/0/DCIM/.thumbnails"],
            Duration::from_secs(6),
        )
        .await
    {
        if out.exit_code == 0 {
            if let Some(kb_str) = out.stdout.split_whitespace().next() {
                if let Ok(kb) = kb_str.parse::<u64>() {
                    if kb > 1024 {
                        items.push(StorageChecklistItem {
                            id: "dcim-thumbs".to_string(),
                            title: "Gallery regenerate-able thumbnail cache".to_string(),
                            path: "/storage/emulated/0/DCIM/.thumbnails".to_string(),
                            category: "cache".to_string(),
                            size_bytes: kb * 1024,
                            safe_by_default: true,
                            action_kind: "delete_path".to_string(),
                        });
                    }
                }
            }
        }
    }

    // Scan Download folder for leftover .apk / .xapk files and large files (> 40 MB)
    if let Ok(out) = runner
        .run_for_device(
            serial,
            &[
                "shell",
                "find",
                "/storage/emulated/0/Download",
                "-maxdepth",
                "3",
                "-type",
                "f",
                "-exec",
                "du",
                "-k",
                "{}",
                "+",
            ],
            Duration::from_secs(10),
        )
        .await
    {
        for (idx, line) in out.stdout.lines().take(60).enumerate() {
            let trimmed = line.trim();
            let Some((kb_part, path_part)) = trimmed.split_once('\t').or_else(|| trimmed.split_once(' ')) else {
                continue;
            };
            let path = path_part.trim();
            if !is_safe_sdcard_delete_path(path) {
                continue;
            }
            let Ok(kb) = kb_part.trim().parse::<u64>() else {
                continue;
            };
            let bytes = kb * 1024;
            let lower = path.to_lowercase();
            let file_name = path.rsplit('/').next().unwrap_or(path);

            if lower.ends_with(".apk") || lower.ends_with(".xapk") {
                items.push(StorageChecklistItem {
                    id: format!("real-apk-{idx}"),
                    title: format!("Leftover installer: {file_name}"),
                    path: path.to_string(),
                    category: "apk".to_string(),
                    size_bytes: bytes,
                    safe_by_default: true,
                    action_kind: "delete_path".to_string(),
                });
            } else if bytes >= 40 * MB {
                items.push(StorageChecklistItem {
                    id: format!("real-large-{idx}"),
                    title: format!("Large download: {file_name}"),
                    path: path.to_string(),
                    category: "large".to_string(),
                    size_bytes: bytes,
                    safe_by_default: false,
                    action_kind: "delete_path".to_string(),
                });
            }
        }
    }

    Ok(items)
}

pub fn mock_security_overview() -> SecurityOverview {
    SecurityOverview {
        total_user_apps: 58,
        sideloaded_count: 2,
        findings: vec![
            SecurityFinding {
                package_name: "com.ext. quickscreen.assist".replace(' ', ""),
                installer: "com.google.android.packageinstaller (Sideloaded APK)".to_string(),
                risk_note: "Installed outside Play Store; holds Overlay permission".to_string(),
                severity: "review".to_string(),
            },
            SecurityFinding {
                package_name: "org.videolan.vlc".to_string(),
                installer: "com.google.android.packageinstaller (Sideloaded APK)".to_string(),
                risk_note: "Known open-source media player; standard media storage permissions".to_string(),
                severity: "info".to_string(),
            },
        ],
    }
}

pub async fn scan_real_security_overview(
    runner: &AdbRunner,
    serial: &str,
) -> Result<SecurityOverview, String> {
    let out = runner
        .run_for_device(
            serial,
            &["shell", "pm", "list", "packages", "-i", "-3"],
            Duration::from_secs(10),
        )
        .await?;

    let mut total_user_apps = 0usize;
    let mut findings = Vec::new();

    let trusted_stores = [
        "com.android.vending",
        "com.sec.android.app.samsungapps",
        "com.xiaomi.mipicks",
        "com.heytap.market",
    ];

    for line in out.stdout.lines() {
        // Example: package:org.videolan.vlc  installer=com.android.vending
        let trimmed = line.trim();
        if !trimmed.starts_with("package:") {
            continue;
        }
        total_user_apps += 1;
        let rest = &trimmed["package:".len()..];
        let mut parts = rest.split_whitespace();
        let Some(pkg) = parts.next() else {
            continue;
        };
        let installer = parts
            .find_map(|p| p.strip_prefix("installer="))
            .unwrap_or("null");

        let is_trusted = trusted_stores.iter().any(|s| *s == installer);
        if !is_trusted {
            findings.push(SecurityFinding {
                package_name: pkg.to_string(),
                installer: if installer == "null" {
                    "Unknown / Direct APK sideload".to_string()
                } else {
                    installer.to_string()
                },
                risk_note: "Installed outside verified app store — verify permissions".to_string(),
                severity: "review".to_string(),
            });
        }
    }

    let sideloaded_count = findings.len();
    findings.truncate(12);

    Ok(SecurityOverview {
        total_user_apps,
        sideloaded_count,
        findings,
    })
}

pub async fn execute_plan_on_mock(req: &ExecutePlanRequest) -> ExecutePlanReport {
    let mut steps = Vec::new();
    let mut succeeded_count = 0usize;

    for pkg in &req.debloat_packages {
        if is_protected_package(pkg) {
            steps.push(ExecutionStepLog {
                label: format!("Remove {pkg}"),
                success: false,
                detail: "Blocked by OEM bootloop guardrail".to_string(),
            });
        } else {
            succeeded_count += 1;
            steps.push(ExecutionStepLog {
                label: format!("Debloat {pkg}"),
                success: true,
                detail: "Success (--user 0 removed; factory base preserved for restore)".to_string(),
            });
        }
    }

    if req.enable_private_dns {
        succeeded_count += 1;
        steps.push(ExecutionStepLog {
            label: "Configure system-wide Private DNS".to_string(),
            success: true,
            detail: "Set private_dns_specifier → dns.adguard-dns.com".to_string(),
        });
    }

    if req.trim_system_caches {
        succeeded_count += 1;
        steps.push(ExecutionStepLog {
            label: "Trim system & app caches".to_string(),
            success: true,
            detail: "Executed pm trim-caches (reclaimed temporary cache blocks)".to_string(),
        });
    }

    for path in &req.delete_storage_paths {
        if is_safe_sdcard_delete_path(path) {
            succeeded_count += 1;
            steps.push(ExecutionStepLog {
                label: format!("Clean {path}"),
                success: true,
                detail: "Removed verified path in simulated device".to_string(),
            });
        } else {
            steps.push(ExecutionStepLog {
                label: format!("Clean {path}"),
                success: false,
                detail: "Rejected by /storage/emulated/0 path allowlist".to_string(),
            });
        }
    }

    if req.run_security_audit {
        succeeded_count += 1;
        steps.push(ExecutionStepLog {
            label: "Offline sideload & permission audit".to_string(),
            success: true,
            detail: "Scanned 58 user apps · 2 sideloaded packages flagged for review".to_string(),
        });
    }

    ExecutePlanReport {
        total_requested: steps.len(),
        succeeded_count,
        steps,
    }
}

pub async fn execute_plan_on_android(
    runner: &AdbRunner,
    req: &ExecutePlanRequest,
) -> Result<ExecutePlanReport, String> {
    let mut steps = Vec::new();
    let mut succeeded_count = 0usize;

    for pkg in &req.debloat_packages {
        if !is_valid_package_name(pkg) {
            steps.push(ExecutionStepLog {
                label: format!("Debloat {pkg}"),
                success: false,
                detail: "Invalid Android package identifier".to_string(),
            });
            continue;
        }
        if is_protected_package(pkg) {
            steps.push(ExecutionStepLog {
                label: format!("Debloat {pkg}"),
                success: false,
                detail: "Protected core OEM package — skipped to prevent bootloop".to_string(),
            });
            continue;
        }

        let res = runner
            .run_for_device(
                &req.serial,
                &["shell", "pm", "uninstall", "-k", "--user", "0", pkg],
                Duration::from_secs(12),
            )
            .await;

        match res {
            Ok(out) if out.stdout.to_lowercase().contains("success") => {
                succeeded_count += 1;
                steps.push(ExecutionStepLog {
                    label: format!("Debloat {pkg}"),
                    success: true,
                    detail: "Removed for user 0".to_string(),
                });
            }
            Ok(out) => {
                let msg = out.combined();
                steps.push(ExecutionStepLog {
                    label: format!("Debloat {pkg}"),
                    success: false,
                    detail: if msg.is_empty() {
                        "Package not installed on this device".to_string()
                    } else {
                        msg
                    },
                });
            }
            Err(e) => {
                steps.push(ExecutionStepLog {
                    label: format!("Debloat {pkg}"),
                    success: false,
                    detail: e,
                });
            }
        }
    }

    if req.enable_private_dns {
        let r1 = runner
            .run_for_device(
                &req.serial,
                &["shell", "settings", "put", "global", "private_dns_mode", "hostname"],
                Duration::from_secs(8),
            )
            .await;
        let r2 = runner
            .run_for_device(
                &req.serial,
                &[
                    "shell",
                    "settings",
                    "put",
                    "global",
                    "private_dns_specifier",
                    "dns.adguard-dns.com",
                ],
                Duration::from_secs(8),
            )
            .await;

        match (r1, r2) {
            (Ok(o1), Ok(o2)) if o1.exit_code == 0 && o2.exit_code == 0 => {
                succeeded_count += 1;
                steps.push(ExecutionStepLog {
                    label: "Configure system-wide Private DNS".to_string(),
                    success: true,
                    detail: "Active: dns.adguard-dns.com".to_string(),
                });
            }
            _ => {
                steps.push(ExecutionStepLog {
                    label: "Configure system-wide Private DNS".to_string(),
                    success: false,
                    detail: "Could not update global Private DNS setting".to_string(),
                });
            }
        }
    }

    if req.trim_system_caches {
        let res = runner
            .run_for_device(
                &req.serial,
                &["shell", "pm", "trim-caches", "999G"],
                Duration::from_secs(15),
            )
            .await;
        match res {
            Ok(out) if out.exit_code == 0 => {
                succeeded_count += 1;
                steps.push(ExecutionStepLog {
                    label: "Trim system & app caches".to_string(),
                    success: true,
                    detail: "Completed pm trim-caches".to_string(),
                });
            }
            Ok(out) => {
                steps.push(ExecutionStepLog {
                    label: "Trim system & app caches".to_string(),
                    success: false,
                    detail: out.combined(),
                });
            }
            Err(e) => {
                steps.push(ExecutionStepLog {
                    label: "Trim system & app caches".to_string(),
                    success: false,
                    detail: e,
                });
            }
        }
    }

    for path in &req.delete_storage_paths {
        if !is_safe_sdcard_delete_path(path) {
            steps.push(ExecutionStepLog {
                label: format!("Clean {path}"),
                success: false,
                detail: "Blocked by /storage/emulated/0 safety allowlist".to_string(),
            });
            continue;
        }
        let res = runner
            .run_for_device(
                &req.serial,
                &["shell", "rm", "-rf", "--", path],
                Duration::from_secs(15),
            )
            .await;
        match res {
            Ok(out) if out.exit_code == 0 => {
                succeeded_count += 1;
                steps.push(ExecutionStepLog {
                    label: format!("Clean {path}"),
                    success: true,
                    detail: "Deleted verified item".to_string(),
                });
            }
            Ok(out) => {
                steps.push(ExecutionStepLog {
                    label: format!("Clean {path}"),
                    success: false,
                    detail: out.combined(),
                });
            }
            Err(e) => {
                steps.push(ExecutionStepLog {
                    label: format!("Clean {path}"),
                    success: false,
                    detail: e,
                });
            }
        }
    }

    if req.run_security_audit {
        match scan_real_security_overview(runner, &req.serial).await {
            Ok(overview) => {
                succeeded_count += 1;
                steps.push(ExecutionStepLog {
                    label: "Offline sideload & permission audit".to_string(),
                    success: true,
                    detail: format!(
                        "Audited {} user apps · {} non-store installs found",
                        overview.total_user_apps, overview.sideloaded_count
                    ),
                });
            }
            Err(e) => {
                steps.push(ExecutionStepLog {
                    label: "Offline sideload & permission audit".to_string(),
                    success: false,
                    detail: e,
                });
            }
        }
    }

    Ok(ExecutePlanReport {
        total_requested: steps.len(),
        succeeded_count,
        steps,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn enforces_sdcard_path_guardrails() {
        assert!(is_safe_sdcard_delete_path(
            "/storage/emulated/0/Download/old_installer.apk"
        ));
        assert!(is_safe_sdcard_delete_path(
            "/storage/emulated/0/DCIM/.thumbnails"
        ));
        assert!(!is_safe_sdcard_delete_path("/storage/emulated/0"));
        assert!(!is_safe_sdcard_delete_path("/storage/emulated/0/"));
        assert!(!is_safe_sdcard_delete_path("/storage/emulated/0/DCIM"));
        assert!(!is_safe_sdcard_delete_path(
            "/storage/emulated/0/Download/../../system"
        ));
        assert!(!is_safe_sdcard_delete_path("/system/app/Chrome.apk"));
    }

    #[test]
    fn blocks_bootloop_critical_packages() {
        assert!(is_protected_package("com.miui.securitycenter"));
        assert!(is_protected_package("com.xiaomi.finddevice"));
        assert!(!is_protected_package("com.miui.msa.global"));
        assert!(is_valid_package_name("com.miui.msa.global"));
        assert!(!is_valid_package_name("com.miui;rm -rf /"));
    }
}
