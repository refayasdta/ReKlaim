use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use std::time::Duration;

use crate::adb::actions::{is_protected_package, is_valid_package_name, BloatPresetItem};
use crate::adb::runner::AdbRunner;
use crate::providers::mock::MockRuntimeState;

const EMBEDDED_CATALOGS: &[(&str, &str)] = &[
    ("xiaomi", include_str!("../../../data/packages/xiaomi.json")),
    (
        "samsung",
        include_str!("../../../data/packages/samsung.json"),
    ),
    ("oplus", include_str!("../../../data/packages/oplus.json")),
    ("google", include_str!("../../../data/packages/google.json")),
    ("aosp", include_str!("../../../data/packages/aosp.json")),
    (
        "carriers",
        include_str!("../../../data/packages/carriers.json"),
    ),
];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum BloatSafetyTier {
    Recommended,
    Advanced,
    Expert,
    Unsafe,
}

impl BloatSafetyTier {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Recommended => "Recommended",
            Self::Advanced => "Advanced",
            Self::Expert => "Expert",
            Self::Unsafe => "Unsafe",
        }
    }

    fn sort_rank(self) -> u8 {
        match self {
            Self::Recommended => 0,
            Self::Advanced => 1,
            Self::Expert => 2,
            Self::Unsafe => 3,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CatalogPackageEntry {
    pub package_name: String,
    pub label: String,
    pub category: String,
    pub safety_tier: BloatSafetyTier,
    pub default_checked: bool,
    pub description: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CatalogFile {
    pub catalog: String,
    pub name: String,
    pub updated: String,
    pub packages: Vec<CatalogPackageEntry>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum DevicePackageState {
    Installed,
    Disabled,
    Uninstalled,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ScannedBloatPackage {
    pub package_name: String,
    pub label: String,
    pub description: String,
    pub catalog: String,
    pub category: String,
    pub safety_tier: BloatSafetyTier,
    pub default_checked: bool,
    pub state: DevicePackageState,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BloatwareScanResult {
    pub active_oem_catalog: String,
    pub total_device_packages: usize,
    pub matched_installed_count: usize,
    pub restorable_count: usize,
    pub packages: Vec<ScannedBloatPackage>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RestorePackagesRequest {
    pub serial: String,
    pub packages: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RestorePackageResult {
    pub package_name: String,
    pub success: bool,
    pub detail: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RestorePackagesReport {
    pub total_requested: usize,
    pub succeeded_count: usize,
    pub results: Vec<RestorePackageResult>,
}

fn embedded_catalogs() -> &'static Vec<CatalogFile> {
    static CACHE: OnceLock<Vec<CatalogFile>> = OnceLock::new();
    CACHE.get_or_init(|| {
        EMBEDDED_CATALOGS
            .iter()
            .filter_map(|(key, raw)| {
                serde_json::from_str::<CatalogFile>(raw)
                    .map(|mut parsed| {
                        sanitize_catalog(&mut parsed);
                        parsed
                    })
                    .map_err(|e| {
                        eprintln!("Failed to parse embedded catalog '{key}': {e}");
                        e
                    })
                    .ok()
            })
            .collect()
    })
}

fn sanitize_catalog(cat: &mut CatalogFile) {
    cat.packages
        .retain(|entry| is_valid_package_name(&entry.package_name));
    for entry in &mut cat.packages {
        entry.package_name = entry.package_name.trim().to_string();
        if entry.safety_tier != BloatSafetyTier::Recommended {
            entry.default_checked = false;
        }
    }
}

fn candidate_override_paths(key: &str, app_data_dir: Option<&Path>) -> Vec<PathBuf> {
    let file_name = format!("{key}.json");
    let mut dirs = Vec::new();
    if let Some(app_dir) = app_data_dir {
        dirs.push(app_dir.join("packages").join(&file_name));
    }
    dirs.push(PathBuf::from("data").join("packages").join(&file_name));
    dirs.push(
        PathBuf::from("..")
            .join("data")
            .join("packages")
            .join(&file_name),
    );
    dirs
}

/// Loads all 6 OEM/Carrier/Google/AOSP catalogs, preferring community-edited JSON overrides on disk
/// when valid and falling back to compile-time embedded JSON inside standalone `reklaim.exe`.
pub fn load_all_catalogs(app_data_dir: Option<&Path>) -> Vec<CatalogFile> {
    EMBEDDED_CATALOGS
        .iter()
        .filter_map(|(key, raw)| {
            for candidate in candidate_override_paths(key, app_data_dir) {
                if candidate.is_file() {
                    if let Ok(content) = std::fs::read_to_string(&candidate) {
                        if let Ok(mut parsed) = serde_json::from_str::<CatalogFile>(&content) {
                            if parsed.catalog == *key && !parsed.packages.is_empty() {
                                sanitize_catalog(&mut parsed);
                                return Some(parsed);
                            }
                        }
                    }
                }
            }
            serde_json::from_str::<CatalogFile>(raw)
                .ok()
                .map(|mut parsed| {
                    sanitize_catalog(&mut parsed);
                    parsed
                })
        })
        .collect()
}

pub fn is_catalog_unsafe_package(pkg: &str) -> bool {
    let lower = pkg.trim().to_lowercase();
    embedded_catalogs().iter().any(|cat| {
        cat.packages.iter().any(|entry| {
            entry.safety_tier == BloatSafetyTier::Unsafe
                && entry.package_name.to_lowercase() == lower
        })
    })
}

pub fn catalog_presets_for_oem(catalog_key: &str) -> Vec<BloatPresetItem> {
    let catalogs = load_all_catalogs(None);
    let target_key = match catalog_key {
        "xiaomi" | "samsung" | "oplus" | "google" => catalog_key,
        _ => "aosp",
    };

    let mut items = Vec::new();
    for cat in &catalogs {
        if cat.catalog == target_key
            || (target_key == "aosp" && (cat.catalog == "aosp" || cat.catalog == "google"))
        {
            for entry in &cat.packages {
                if entry.safety_tier == BloatSafetyTier::Recommended {
                    items.push(BloatPresetItem {
                        id: entry.package_name.replace('.', "_"),
                        package_name: entry.package_name.clone(),
                        label: entry.label.clone(),
                        description: entry.description.clone(),
                        safety_tier: entry.safety_tier.as_str().to_string(),
                        default_checked: entry.default_checked,
                    });
                }
            }
        }
    }
    items.sort_by(|a, b| {
        b.default_checked
            .cmp(&a.default_checked)
            .then_with(|| a.label.cmp(&b.label))
    });
    items.truncate(8);
    items
}

pub fn parse_pm_package_list(output: &str) -> HashSet<String> {
    let mut set = HashSet::new();
    for line in output.lines() {
        let trimmed = line.trim();
        let Some(rest) = trimmed.strip_prefix("package:") else {
            continue;
        };
        // Supports both `package:com.foo.bar` and `package:/system/app/Bar.apk=com.foo.bar`
        let pkg = match rest.rsplit_once('=') {
            Some((_, right)) => right.trim(),
            None => rest.split_whitespace().next().unwrap_or("").trim(),
        };
        if is_valid_package_name(pkg) {
            set.insert(pkg.to_string());
        }
    }
    set
}

fn humanize_unlisted_package(pkg: &str) -> String {
    let tail = pkg.rsplit('.').next().unwrap_or(pkg);
    let mut chars = tail.chars();
    match chars.next() {
        Some(first) => format!("{}{} ({})", first.to_ascii_uppercase(), chars.as_str(), pkg),
        None => pkg.to_string(),
    }
}

fn catalog_priority(pkg_catalog: &str, active_oem: &str) -> u8 {
    if pkg_catalog == active_oem {
        0
    } else if pkg_catalog == "carriers" {
        1
    } else if pkg_catalog == "aosp" {
        2
    } else if pkg_catalog == "google" {
        3
    } else {
        4
    }
}

pub fn match_device_packages(
    active_oem_catalog: &str,
    installed_set: &HashSet<String>,
    all_with_uninstalled_set: &HashSet<String>,
    disabled_set: &HashSet<String>,
    system_with_uninstalled_set: &HashSet<String>,
    catalogs: &[CatalogFile],
) -> BloatwareScanResult {
    let mut catalog_lookup: HashMap<String, (&str, &CatalogPackageEntry)> = HashMap::new();
    for cat in catalogs {
        for entry in &cat.packages {
            catalog_lookup
                .entry(entry.package_name.to_lowercase())
                .or_insert((cat.catalog.as_str(), entry));
        }
    }

    let mut universe: HashSet<&str> = HashSet::new();
    for p in installed_set {
        universe.insert(p.as_str());
    }
    for p in all_with_uninstalled_set {
        universe.insert(p.as_str());
    }
    for p in disabled_set {
        universe.insert(p.as_str());
    }
    for p in system_with_uninstalled_set {
        universe.insert(p.as_str());
    }

    let mut matched_packages = Vec::new();

    for &device_pkg in &universe {
        let state = if disabled_set.contains(device_pkg) {
            DevicePackageState::Disabled
        } else if installed_set.contains(device_pkg) {
            DevicePackageState::Installed
        } else {
            DevicePackageState::Uninstalled
        };

        let lower = device_pkg.to_lowercase();
        if let Some((cat_key, entry)) = catalog_lookup.get(&lower) {
            let effective_tier = if is_protected_package(device_pkg) {
                BloatSafetyTier::Unsafe
            } else {
                entry.safety_tier
            };
            let default_checked =
                effective_tier == BloatSafetyTier::Recommended && entry.default_checked;

            matched_packages.push(ScannedBloatPackage {
                package_name: device_pkg.to_string(),
                label: entry.label.clone(),
                description: entry.description.clone(),
                catalog: (*cat_key).to_string(),
                category: entry.category.clone(),
                safety_tier: effective_tier,
                default_checked,
                state,
            });
        } else if state == DevicePackageState::Uninstalled
            && (system_with_uninstalled_set.is_empty()
                || system_with_uninstalled_set.contains(device_pkg))
        {
            // Surface any unlisted factory system package previously removed for --user 0 so the user can restore it.
            matched_packages.push(ScannedBloatPackage {
                package_name: device_pkg.to_string(),
                label: humanize_unlisted_package(device_pkg),
                description:
                    "System package previously removed for user 0; factory APK available for restore."
                        .to_string(),
                catalog: "system".to_string(),
                category: "system".to_string(),
                safety_tier: BloatSafetyTier::Advanced,
                default_checked: false,
                state,
            });
        }
    }

    matched_packages.sort_by(|a, b| {
        a.safety_tier
            .sort_rank()
            .cmp(&b.safety_tier.sort_rank())
            .then_with(|| b.default_checked.cmp(&a.default_checked))
            .then_with(|| {
                catalog_priority(&a.catalog, active_oem_catalog)
                    .cmp(&catalog_priority(&b.catalog, active_oem_catalog))
            })
            .then_with(|| a.label.to_lowercase().cmp(&b.label.to_lowercase()))
    });

    let matched_installed_count = matched_packages
        .iter()
        .filter(|p| p.state != DevicePackageState::Uninstalled)
        .count();

    let restorable_count = matched_packages
        .iter()
        .filter(|p| {
            p.state == DevicePackageState::Uninstalled || p.state == DevicePackageState::Disabled
        })
        .count();

    BloatwareScanResult {
        active_oem_catalog: active_oem_catalog.to_string(),
        total_device_packages: universe.len(),
        matched_installed_count,
        restorable_count,
        packages: matched_packages,
    }
}

async fn run_pm_list_with_user0_fallback(
    runner: &AdbRunner,
    serial: &str,
    extra_flags: &[&str],
) -> Result<HashSet<String>, String> {
    let mut args_user0 = vec!["shell", "pm", "list", "packages"];
    args_user0.extend_from_slice(extra_flags);
    args_user0.extend_from_slice(&["--user", "0"]);

    let out = runner
        .run_for_device(serial, &args_user0, Duration::from_secs(10))
        .await?;

    if out.exit_code == 0 && (out.stdout.contains("package:") || out.stderr.trim().is_empty()) {
        return Ok(parse_pm_package_list(&out.stdout));
    }

    // Fallback for older or custom OEM `pm` implementations that reject `--user 0` on `list packages`
    let mut args_plain = vec!["shell", "pm", "list", "packages"];
    args_plain.extend_from_slice(extra_flags);
    let fallback = runner
        .run_for_device(serial, &args_plain, Duration::from_secs(10))
        .await?;

    if fallback.exit_code != 0 && !fallback.stdout.contains("package:") {
        return Err(format!(
            "Failed to query packages on {serial}: {}",
            fallback.combined()
        ));
    }

    Ok(parse_pm_package_list(&fallback.stdout))
}

pub async fn query_real_device_package_sets(
    runner: &AdbRunner,
    serial: &str,
) -> Result<(HashSet<String>, HashSet<String>, HashSet<String>, HashSet<String>), String> {
    let (installed_res, all_u_res, disabled_res, system_u_res) = tokio::join!(
        run_pm_list_with_user0_fallback(runner, serial, &[]),
        run_pm_list_with_user0_fallback(runner, serial, &["-u"]),
        run_pm_list_with_user0_fallback(runner, serial, &["-d"]),
        run_pm_list_with_user0_fallback(runner, serial, &["-s", "-u"]),
    );

    let installed_set = installed_res?;
    let all_with_uninstalled_set = all_u_res.unwrap_or_else(|_| installed_set.clone());
    let disabled_set = disabled_res.unwrap_or_default();
    let system_with_uninstalled_set = system_u_res.unwrap_or_default();
    Ok((
        installed_set,
        all_with_uninstalled_set,
        disabled_set,
        system_with_uninstalled_set,
    ))
}

pub async fn scan_real_device_bloatware(
    runner: &AdbRunner,
    app_data_dir: Option<&Path>,
    serial: &str,
    active_oem_catalog: &str,
) -> Result<BloatwareScanResult, String> {
    let (installed_set, all_with_uninstalled_set, disabled_set, system_with_uninstalled_set) =
        query_real_device_package_sets(runner, serial).await?;

    let catalogs = load_all_catalogs(app_data_dir);
    Ok(match_device_packages(
        active_oem_catalog,
        &installed_set,
        &all_with_uninstalled_set,
        &disabled_set,
        &system_with_uninstalled_set,
        &catalogs,
    ))
}

pub async fn restore_real_packages(
    runner: &AdbRunner,
    req: &RestorePackagesRequest,
) -> Result<RestorePackagesReport, String> {
    let mut results = Vec::new();
    let mut succeeded_count = 0usize;

    for raw_pkg in &req.packages {
        let pkg = raw_pkg.trim();
        if !is_valid_package_name(pkg) {
            results.push(RestorePackageResult {
                package_name: pkg.to_string(),
                success: false,
                detail: "Invalid Android package identifier".to_string(),
            });
            continue;
        }

        // 1. Re-attach factory system APK to user 0 via `cmd package install-existing`
        let primary = runner
            .run_for_device(
                &req.serial,
                &["shell", "cmd", "package", "install-existing", "--user", "0", pkg],
                Duration::from_secs(12),
            )
            .await;

        let mut restored = false;
        let mut detail_msg = String::new();

        match primary {
            Ok(out) if out.combined().to_lowercase().contains("installed for user") => {
                restored = true;
                detail_msg = "Restored factory package for user 0".to_string();
            }
            _ => {
                // Fallback without `--user 0` or via `pm install-existing`
                if let Ok(out2) = runner
                    .run_for_device(
                        &req.serial,
                        &["shell", "cmd", "package", "install-existing", pkg],
                        Duration::from_secs(12),
                    )
                    .await
                {
                    let combined = out2.combined();
                    if combined.to_lowercase().contains("installed for user") {
                        restored = true;
                        detail_msg = "Restored factory package".to_string();
                    } else {
                        detail_msg = combined;
                    }
                }

                if !restored {
                    if let Ok(out3) = runner
                        .run_for_device(
                            &req.serial,
                            &["shell", "pm", "install-existing", pkg],
                            Duration::from_secs(12),
                        )
                        .await
                    {
                        let combined = out3.combined();
                        if combined.to_lowercase().contains("installed for user") {
                            restored = true;
                            detail_msg = "Restored via pm install-existing".to_string();
                        } else if detail_msg.is_empty() {
                            detail_msg = combined;
                        }
                    }
                }
            }
        }

        // 2. Ensure package is enabled in case it was disabled (`pm disable-user --user 0`)
        if let Ok(enable_out) = runner
            .run_for_device(
                &req.serial,
                &["shell", "pm", "enable", "--user", "0", pkg],
                Duration::from_secs(8),
            )
            .await
        {
            if enable_out.combined().to_lowercase().contains("new state: enabled") {
                restored = true;
                if detail_msg.is_empty() {
                    detail_msg = "Re-enabled package for user 0".to_string();
                }
            }
        }

        if restored {
            succeeded_count += 1;
            results.push(RestorePackageResult {
                package_name: pkg.to_string(),
                success: true,
                detail: detail_msg,
            });
        } else {
            results.push(RestorePackageResult {
                package_name: pkg.to_string(),
                success: false,
                detail: if detail_msg.is_empty() {
                    "Factory image not found on /system for this package".to_string()
                } else {
                    detail_msg
                },
            });
        }
    }

    Ok(RestorePackagesReport {
        total_requested: results.len(),
        succeeded_count,
        results,
    })
}

fn mock_device_seed_packages(
    serial: &str,
) -> (
    &'static str,
    Vec<&'static str>,
    Vec<&'static str>,
    Vec<&'static str>,
) {
    // Returns (oem_catalog, initially_installed, initially_disabled, initially_uninstalled_for_user0)
    match serial {
        "mock-galaxy-a54" => (
            "samsung",
            vec![
                "com.samsung.android.smax",
                "com.samsung.android.rubin.app",
                "com.samsung.sree",
                "com.samsung.android.DynamicLock",
                "com.samsung.android.app.tips",
                "com.samsung.android.game.gamehome",
                "com.samsung.android.voc",
                "com.aura.oobe.samsung",
                "com.dti.samsung",
                "com.facebook.services",
                "com.facebook.system",
                "com.facebook.appmanager",
                "com.microsoft.appmanager",
                "com.onedrive.android",
                "com.google.android.feedback",
                "com.google.android.apps.youtube.music",
                "com.google.android.apps.wellbeing",
                "com.sec.android.app.sbrowser",
                "com.samsung.android.arzone",
                "com.samsung.android.bixby.agent",
                "com.samsung.android.oneconnect",
                "com.sec.android.app.samsungapps",
                "com.samsung.android.scloud",
                "com.samsung.android.game.gos",
                "com.samsung.android.knox.containercore",
                "com.sec.android.app.launcher",
                "com.samsung.android.incallui",
                "com.google.android.gms",
                "com.android.vending",
                "com.android.systemui",
                "com.android.settings",
            ],
            vec!["com.netflix.partner.activation"],
            vec![
                "com.samsung.android.kidsinstaller",
                "com.linkedin.android",
            ],
        ),
        "192.168.1.48:41553" => (
            "oplus",
            vec![
                "com.nearme.gamecenter",
                "com.oplus.statistics.rom",
                "com.nearme.statistics.rom",
                "com.heytap.habit.analysis",
                "com.oplus.commercial",
                "com.heytap.pictorial",
                "com.glance.internet",
                "com.facebook.services",
                "com.facebook.appmanager",
                "com.google.android.feedback",
                "com.google.android.videos",
                "com.heytap.browser",
                "com.heytap.market",
                "com.heytap.music",
                "com.coloros.backuprestore",
                "com.oplus.games",
                "com.google.android.apps.wellbeing",
                "com.heytap.cloud",
                "com.heytap.themestore",
                "com.coloros.smartsidebar",
                "com.coloros.safecenter",
                "com.oplus.athena",
                "com.android.launcher",
                "com.google.android.gms",
                "com.android.vending",
                "com.android.systemui",
            ],
            vec!["com.coloros.operationManual"],
            vec!["com.finshell.fin", "com.booking"],
        ),
        "mock-moto-g54-lowram" => (
            "aosp",
            vec![
                "com.aura.oobe.motorola",
                "com.dti.motorola",
                "com.facebook.services",
                "com.facebook.system",
                "com.facebook.appmanager",
                "com.android.BookmarkProvider",
                "com.android.partnerbrowsercustomizations",
                "com.android.dreams.basic",
                "com.google.android.feedback",
                "com.google.android.apps.subscriptions.red",
                "com.google.android.videos",
                "com.google.android.apps.tachyon",
                "com.google.android.apps.youtube.music",
                "com.google.android.projection.gearhead",
                "com.google.android.apps.wellbeing",
                "com.android.bips",
                "com.android.printspooler",
                "com.google.android.googlequicksearchbox",
                "com.android.stk",
                "com.google.android.gms",
                "com.android.vending",
                "com.android.systemui",
                "com.android.settings",
                "com.android.phone",
            ],
            vec!["com.android.traceur"],
            vec!["com.booking", "com.zhiliaoapp.musically"],
        ),
        _ => (
            // POCO X6 Pro 5G & Redmi Note 12 (Xiaomi HyperOS)
            "xiaomi",
            vec![
                "com.miui.msa.global",
                "com.miui.systemAdSolution",
                "com.miui.analytics",
                "com.miui.android.fashiongallery",
                "com.miui.daemon",
                "com.miui.hybrid",
                "com.xiaomi.glgm",
                "com.mi.globalminusscreen",
                "com.miui.miservice",
                "com.miui.bugreport",
                "com.glance.internet",
                "com.facebook.services",
                "com.facebook.system",
                "com.facebook.appmanager",
                "com.netflix.partner.activation",
                "com.google.android.feedback",
                "com.google.android.apps.subscriptions.red",
                "com.mi.globalbrowser",
                "com.xiaomi.mipicks",
                "com.miui.videoplayer",
                "com.miui.player",
                "com.xiaomi.midrop",
                "com.miui.cleanmaster",
                "com.google.android.apps.youtube.music",
                "com.google.android.apps.wellbeing",
                "com.miui.cloudservice",
                "com.miui.cloudbackup",
                "com.xiaomi.joyose",
                "com.miui.securitycenter",
                "com.xiaomi.finddevice",
                "com.miui.home",
                "com.lbe.security.miui",
                "com.miui.powerkeeper",
                "com.google.android.gms",
                "com.android.vending",
                "com.android.systemui",
                "com.android.settings",
            ],
            vec!["com.miui.yellowpage"],
            vec!["com.mipay.wallet.in", "com.booking"],
        ),
    }
}

pub fn mock_device_package_sets(
    serial: &str,
    mock_state: &MockRuntimeState,
) -> (&'static str, HashSet<String>, HashSet<String>, HashSet<String>) {
    let (default_oem, seed_installed, seed_disabled, seed_uninstalled) =
        mock_device_seed_packages(serial);

    let session_removed = mock_state.removed_packages.get(serial);
    let session_restored = mock_state.restored_packages.get(serial);

    let mut installed_set = HashSet::new();
    let mut disabled_set = HashSet::new();
    let mut all_u_set = HashSet::new();

    for idx in 0..145 {
        let core_pkg = format!("com.android.internal.framework.module_{idx}");
        installed_set.insert(core_pkg.clone());
        all_u_set.insert(core_pkg);
    }

    for pkg in seed_installed {
        all_u_set.insert(pkg.to_string());
        let is_removed = session_removed.map(|s| s.contains(pkg)).unwrap_or(false);
        if !is_removed {
            installed_set.insert(pkg.to_string());
        }
    }

    for pkg in seed_disabled {
        all_u_set.insert(pkg.to_string());
        let is_removed = session_removed.map(|s| s.contains(pkg)).unwrap_or(false);
        let is_restored = session_restored.map(|s| s.contains(pkg)).unwrap_or(false);
        if !is_removed {
            installed_set.insert(pkg.to_string());
            if !is_restored {
                disabled_set.insert(pkg.to_string());
            }
        }
    }

    for pkg in seed_uninstalled {
        all_u_set.insert(pkg.to_string());
        let is_restored = session_restored.map(|s| s.contains(pkg)).unwrap_or(false);
        let is_removed = session_removed.map(|s| s.contains(pkg)).unwrap_or(false);
        if is_restored && !is_removed {
            installed_set.insert(pkg.to_string());
        }
    }

    (default_oem, installed_set, all_u_set, disabled_set)
}

pub fn scan_mock_device_bloatware(
    serial: &str,
    catalog_override: Option<&str>,
    mock_state: &MockRuntimeState,
    app_data_dir: Option<&Path>,
) -> BloatwareScanResult {
    let (default_oem, installed_set, all_u_set, disabled_set) =
        mock_device_package_sets(serial, mock_state);
    let active_oem = catalog_override.unwrap_or(default_oem);
    let system_u_set = all_u_set.clone();
    let catalogs = load_all_catalogs(app_data_dir);
    match_device_packages(
        active_oem,
        &installed_set,
        &all_u_set,
        &disabled_set,
        &system_u_set,
        &catalogs,
    )
}

pub fn restore_mock_packages(
    mock_state: &mut MockRuntimeState,
    req: &RestorePackagesRequest,
) -> RestorePackagesReport {
    let mut results = Vec::new();
    let mut succeeded_count = 0usize;

    for raw_pkg in &req.packages {
        let pkg = raw_pkg.trim();
        if !is_valid_package_name(pkg) {
            results.push(RestorePackageResult {
                package_name: pkg.to_string(),
                success: false,
                detail: "Invalid Android package identifier".to_string(),
            });
            continue;
        }
        mock_state.record_restore(&req.serial, pkg);
        succeeded_count += 1;
        results.push(RestorePackageResult {
            package_name: pkg.to_string(),
            success: true,
            detail: "Restored factory package for user 0 (simulated)".to_string(),
        });
    }

    RestorePackagesReport {
        total_requested: results.len(),
        succeeded_count,
        results,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validates_all_embedded_json_catalogs() {
        let catalogs = load_all_catalogs(None);
        assert_eq!(catalogs.len(), 6);

        let mut seen_packages = HashSet::new();
        for cat in &catalogs {
            assert!(!cat.packages.is_empty(), "catalog {} is empty", cat.catalog);
            for entry in &cat.packages {
                assert!(
                    is_valid_package_name(&entry.package_name),
                    "invalid package name '{}' in {}",
                    entry.package_name,
                    cat.catalog
                );
                let lower = entry.package_name.to_lowercase();
                assert!(
                    seen_packages.insert(lower),
                    "duplicate package '{}' across catalogs",
                    entry.package_name
                );
                if entry.safety_tier != BloatSafetyTier::Recommended {
                    assert!(
                        !entry.default_checked,
                        "non-Recommended package '{}' must not be defaultChecked",
                        entry.package_name
                    );
                }
            }
        }

        assert!(is_catalog_unsafe_package("com.miui.securitycenter"));
        assert!(is_catalog_unsafe_package("com.google.android.gms"));
        assert!(!is_catalog_unsafe_package("com.miui.msa.global"));
    }

    #[test]
    fn parses_pm_package_lists_and_matches_states() {
        let raw_installed = "\
package:com.miui.msa.global
package:com.miui.yellowpage
package:com.miui.securitycenter
package:/system/app/Chrome/Chrome.apk=com.android.chrome
";
        let raw_all_u = "\
package:com.miui.msa.global
package:com.miui.yellowpage
package:com.miui.securitycenter
package:com.android.chrome
package:com.miui.analytics
package:com.oem.custom.removedapp
";
        let raw_disabled = "package:com.miui.yellowpage\n";

        let installed = parse_pm_package_list(raw_installed);
        let all_u = parse_pm_package_list(raw_all_u);
        let disabled = parse_pm_package_list(raw_disabled);
        let catalogs = load_all_catalogs(None);

        let scan = match_device_packages("xiaomi", &installed, &all_u, &disabled, &all_u, &catalogs);
        assert_eq!(scan.total_device_packages, 6);
        // Installed or disabled catalog items: msa, yellowpage, securitycenter, chrome = 4
        assert_eq!(scan.matched_installed_count, 4);
        // Restorable: yellowpage (disabled) + analytics (uninstalled) + custom.removedapp (uninstalled) = 3
        assert_eq!(scan.restorable_count, 3);

        let msa = scan
            .packages
            .iter()
            .find(|p| p.package_name == "com.miui.msa.global")
            .unwrap();
        assert_eq!(msa.state, DevicePackageState::Installed);
        assert_eq!(msa.safety_tier, BloatSafetyTier::Recommended);
        assert!(msa.default_checked);

        let yp = scan
            .packages
            .iter()
            .find(|p| p.package_name == "com.miui.yellowpage")
            .unwrap();
        assert_eq!(yp.state, DevicePackageState::Disabled);

        let analytics = scan
            .packages
            .iter()
            .find(|p| p.package_name == "com.miui.analytics")
            .unwrap();
        assert_eq!(analytics.state, DevicePackageState::Uninstalled);

        let sec = scan
            .packages
            .iter()
            .find(|p| p.package_name == "com.miui.securitycenter")
            .unwrap();
        assert_eq!(sec.safety_tier, BloatSafetyTier::Unsafe);
        assert!(!sec.default_checked);
    }

    #[test]
    fn mock_debloat_and_restore_lifecycle_updates_scan() {
        let mut mock_state = MockRuntimeState {
            enabled: true,
            ..Default::default()
        };

        let initial = scan_mock_device_bloatware("mock-poco-x6-pro", None, &mock_state, None);
        let initial_msa = initial
            .packages
            .iter()
            .find(|p| p.package_name == "com.miui.msa.global")
            .unwrap();
        assert_eq!(initial_msa.state, DevicePackageState::Installed);

        mock_state.record_debloat("mock-poco-x6-pro", "com.miui.msa.global");
        let after_remove = scan_mock_device_bloatware("mock-poco-x6-pro", None, &mock_state, None);
        let removed_msa = after_remove
            .packages
            .iter()
            .find(|p| p.package_name == "com.miui.msa.global")
            .unwrap();
        assert_eq!(removed_msa.state, DevicePackageState::Uninstalled);

        let restore_report = restore_mock_packages(
            &mut mock_state,
            &RestorePackagesRequest {
                serial: "mock-poco-x6-pro".to_string(),
                packages: vec!["com.miui.msa.global".to_string()],
            },
        );
        assert_eq!(restore_report.succeeded_count, 1);

        let after_restore = scan_mock_device_bloatware("mock-poco-x6-pro", None, &mock_state, None);
        let restored_msa = after_restore
            .packages
            .iter()
            .find(|p| p.package_name == "com.miui.msa.global")
            .unwrap();
        assert_eq!(restored_msa.state, DevicePackageState::Installed);
    }
}
