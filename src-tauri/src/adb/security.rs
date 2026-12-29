use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::time::Duration;

use crate::adb::actions::{is_protected_package, is_valid_package_name, SecurityFinding, SecurityOverview};
use crate::adb::runner::AdbRunner;
use crate::adb::storage::posix_shell_quote;
use crate::providers::mock::MockRuntimeState;

const TRUSTED_INSTALLERS: &[&str] = &[
    "com.android.vending",
    "com.sec.android.app.samsungapps",
    "com.xiaomi.mipicks",
    "com.heytap.market",
    "com.oppo.market",
    "com.vivo.appstore",
];

const RISKY_DROPPER_INSTALLERS: &[&str] = &[
    "org.telegram.messenger",
    "org.thunderdog.challegram",
    "com.whatsapp",
    "com.android.chrome",
    "org.mozilla.firefox",
    "com.brave.browser",
    "com.mi.globalbrowser",
    "com.sec.android.app.sbrowser",
];

// Demo-only sentinel hashes so users can test clean vs malicious reputation UI offline in Demo Mode
const DEMO_TROJAN_SHA256: &str =
    "d4f8c9a120b74e93c8a056e1f29d4b3789c6a1b2c3d4e5f60718293a4b5c6d7e";
const DEMO_DROPPER_SHA256: &str =
    "8e31b5c092a4f6d817263544536271809a8b7c6d5e4f3a2b1c0d9e8f7a6b5c4d";
const DEMO_CLEAN_VLC_SHA256: &str =
    "3a7f9e1c4b8d2056718293a4b5c6d7e8f90123456789abcdef0123456789abcd";

#[derive(Debug, Clone)]
pub struct InstalledUserAppRecord {
    pub package_name: String,
    pub apk_path: Option<String>,
    pub raw_installer: String,
}

#[derive(Debug, Clone, Default)]
pub struct ExtractedPermissionSignals {
    pub active_accessibility: bool,
    pub declared_accessibility: bool,
    pub active_device_admin: bool,
    pub declared_device_admin: bool,
    pub sms_access: bool,
    pub overlay_window: bool,
    pub install_packages: bool,
    pub notification_listener: bool,
    pub call_log_or_mic: bool,
    pub all_files_access: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ApkHashResult {
    pub package_name: String,
    pub apk_path: String,
    pub sha256: String,
    pub size_bytes: Option<u64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HashLookupRequest {
    pub sha256: String,
    pub provider: String, // "malwarebazaar" | "virustotal"
    pub api_key: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HashReputationResult {
    pub sha256: String,
    pub provider: String,
    pub verdict: String, // "malicious" | "suspicious" | "clean" | "not_listed" | "error"
    pub detections: Option<u32>,
    pub total_engines: Option<u32>,
    pub signature: Option<String>,
    pub summary: String,
}

pub fn is_valid_sha256_hex(input: &str) -> bool {
    let trimmed = input.trim();
    trimmed.len() == 64 && trimmed.chars().all(|c| c.is_ascii_hexdigit())
}

pub fn is_safe_device_apk_path(path: &str) -> bool {
    let trimmed = path.trim();
    if trimmed.is_empty()
        || trimmed.contains("..")
        || trimmed.contains('\0')
        || trimmed.contains('\n')
        || trimmed.contains('\r')
    {
        return false;
    }
    let allowed_roots = [
        "/data/app/",
        "/system/",
        "/product/",
        "/system_ext/",
        "/vendor/",
        "/apex/",
    ];
    allowed_roots.iter().any(|root| trimmed.starts_with(root)) && trimmed.ends_with(".apk")
}

pub fn humanize_package_title(pkg: &str) -> String {
    let segments: Vec<&str> = pkg.split('.').collect();
    let meaningful = segments
        .iter()
        .rev()
        .find(|&&s| {
            !matches!(
                s.to_ascii_lowercase().as_str(),
                "android" | "app" | "apps" | "client" | "global" | "mobile" | "release"
            )
        })
        .copied()
        .or_else(|| segments.last().copied())
        .unwrap_or(pkg);

    let mut out = String::new();
    for (idx, part) in meaningful.split('_').enumerate() {
        if part.is_empty() {
            continue;
        }
        if idx > 0 {
            out.push(' ');
        }
        let mut chars = part.chars();
        if let Some(first) = chars.next() {
            out.push(first.to_ascii_uppercase());
            out.push_str(chars.as_str());
        }
    }
    if out.is_empty() {
        pkg.to_string()
    } else {
        out
    }
}

/// Parses `pm list packages -f -i -3` output safely, handling Android 11+ scrambled `/data/app/~~...==/`
/// directories that contain `=` characters inside folder names via `rsplit_once('=')`.
pub fn parse_pm_packages_f_i(output: &str) -> Vec<InstalledUserAppRecord> {
    let mut records = Vec::new();
    for line in output.lines() {
        let trimmed = line.trim();
        let Some(rest) = trimmed.strip_prefix("package:") else {
            continue;
        };

        // Split off trailing `installer=...` token if present
        let (path_and_pkg, installer) = if let Some(idx) = rest.rfind("installer=") {
            let left = rest[..idx].trim();
            let right = rest[idx + "installer=".len()..]
                .split_whitespace()
                .next()
                .unwrap_or("null")
                .trim();
            (left, right)
        } else {
            let first = rest.split_whitespace().next().unwrap_or("").trim();
            (first, "null")
        };

        let (apk_path, pkg) = match path_and_pkg.rsplit_once('=') {
            Some((left_path, right_pkg)) => {
                let p = left_path.trim();
                let opt_path = if is_safe_device_apk_path(p) {
                    Some(p.to_string())
                } else {
                    None
                };
                (opt_path, right_pkg.trim())
            }
            None => (None, path_and_pkg),
        };

        if is_valid_package_name(pkg) {
            records.push(InstalledUserAppRecord {
                package_name: pkg.to_string(),
                apk_path,
                raw_installer: installer.to_string(),
            });
        }
    }
    records
}

/// Parses `settings get secure enabled_accessibility_services` colon-separated component names
/// (e.g. `com.ext.assist/.AssistService:com.other.app/com.other.Svc`).
pub fn parse_enabled_accessibility_packages(output: &str) -> HashSet<String> {
    let mut set = HashSet::new();
    let trimmed = output.trim();
    if trimmed.is_empty() || trimmed.eq_ignore_ascii_case("null") {
        return set;
    }
    for entry in trimmed.split(':') {
        if let Some((pkg, _cls)) = entry.trim().split_once('/') {
            let clean = pkg.trim();
            if is_valid_package_name(clean) {
                set.insert(clean.to_string());
            }
        }
    }
    set
}

/// Parses `dumpsys device_policy` for active Device Admin component owners (`ComponentInfo{pkg/cls}` or `AdminInfo{pkg/cls}` or `pkg/cls`).
pub fn parse_active_device_admins(output: &str) -> HashSet<String> {
    let mut set = HashSet::new();
    for line in output.lines() {
        let t = line.trim();
        // Match lines like `AdminInfo{com.corp.mdm/com.corp.mdm.AdminReceiver}` or `com.ext.locker/.DeviceAdmin:`
        if t.contains("Admin") || t.contains("Owner") || t.contains('/') {
            for token in t.split(|c: char| {
                c.is_whitespace() || c == '{' || c == '}' || c == '[' || c == ']' || c == ','
            }) {
                if let Some((left, right)) = token.split_once('/') {
                    let pkg = left.trim_end_matches(':').trim();
                    if !right.is_empty() && is_valid_package_name(pkg) {
                        set.insert(pkg.to_string());
                    }
                }
            }
        }
    }
    set
}

/// Offline parser for `dumpsys package <pkg>` extracting granted high-risk runtime permissions,
/// special appops permissions (`SYSTEM_ALERT_WINDOW`, `REQUEST_INSTALL_PACKAGES`, `MANAGE_EXTERNAL_STORAGE`),
/// and privileged service bindings (`BIND_ACCESSIBILITY_SERVICE`, `BIND_DEVICE_ADMIN`, `BIND_NOTIFICATION_LISTENER_SERVICE`).
pub fn parse_dumpsys_package_signals(
    dumpsys_output: &str,
    active_accessibility: bool,
    active_device_admin: bool,
) -> ExtractedPermissionSignals {
    let mut signals = ExtractedPermissionSignals {
        active_accessibility,
        active_device_admin,
        ..Default::default()
    };

    let mut in_requested_section = false;

    for raw_line in dumpsys_output.lines() {
        let line = raw_line.trim();
        if line.starts_with("requested permissions:") {
            in_requested_section = true;
            continue;
        }
        if line.starts_with("install permissions:")
            || line.starts_with("runtime permissions:")
            || line.starts_with("User 0:")
            || line.starts_with("Queries:")
        {
            in_requested_section = false;
        }

        if line.contains("android.permission.BIND_ACCESSIBILITY_SERVICE") {
            signals.declared_accessibility = true;
        }
        if line.contains("android.permission.BIND_DEVICE_ADMIN") {
            signals.declared_device_admin = true;
        }
        if line.contains("android.permission.BIND_NOTIFICATION_LISTENER_SERVICE") {
            signals.notification_listener = true;
        }

        // Special permissions appear either in requested permissions or install/appops sections
        if line.contains("android.permission.SYSTEM_ALERT_WINDOW") {
            if in_requested_section || line.contains("granted=true") {
                signals.overlay_window = true;
            }
        }
        if line.contains("android.permission.REQUEST_INSTALL_PACKAGES") {
            if in_requested_section || line.contains("granted=true") {
                signals.install_packages = true;
            }
        }
        if line.contains("android.permission.MANAGE_EXTERNAL_STORAGE") {
            if in_requested_section || line.contains("granted=true") {
                signals.all_files_access = true;
            }
        }

        // Runtime permissions: prefer `granted=true` when present; if ROM lists under install/runtime with granted=true
        let is_granted = line.contains("granted=true");
        if is_granted
            && (line.contains("android.permission.READ_SMS")
                || line.contains("android.permission.RECEIVE_SMS")
                || line.contains("android.permission.SEND_SMS"))
        {
            signals.sms_access = true;
        }

        if is_granted
            && (line.contains("android.permission.READ_CALL_LOG")
                || line.contains("android.permission.PROCESS_OUTGOING_CALLS"))
        {
            signals.call_log_or_mic = true;
        }
    }

    signals
}

pub fn format_installer_display(raw_installer: &str) -> (bool, bool, String) {
    // Returns (is_sideloaded, is_risky_dropper_source, display_label)
    let clean = raw_installer.trim();
    if TRUSTED_INSTALLERS.iter().any(|t| *t == clean) {
        let store_name = match clean {
            "com.android.vending" => "Google Play Store",
            "com.sec.android.app.samsungapps" => "Samsung Galaxy Store",
            "com.xiaomi.mipicks" => "Xiaomi GetApps",
            "com.heytap.market" | "com.oppo.market" => "ColorOS App Market",
            "com.vivo.appstore" => "Vivo App Store",
            _ => clean,
        };
        return (false, false, store_name.to_string());
    }

    let is_dropper_src = RISKY_DROPPER_INSTALLERS.iter().any(|r| *r == clean);
    let label = match clean {
        "" | "null" => "Direct ADB / Unknown APK sideload".to_string(),
        "com.google.android.packageinstaller" | "com.android.packageinstaller" | "com.miui.packageinstaller" => {
            "Manual APK Sideload (Package Installer)".to_string()
        }
        "org.telegram.messenger" | "org.thunderdog.challegram" => {
            "Sideloaded from Telegram".to_string()
        }
        "com.whatsapp" => "Sideloaded from WhatsApp".to_string(),
        "com.android.chrome" | "com.mi.globalbrowser" | "com.sec.android.app.sbrowser" | "org.mozilla.firefox" | "com.brave.browser" => {
            format!("Sideloaded via Browser ({clean})")
        }
        other => format!("Unverified installer ({other})"),
    };

    (true, is_dropper_src, label)
}

/// Offline risk scorer combining installer provenance and dangerous Android capability combinations.
pub fn score_app_security_finding(
    record: &InstalledUserAppRecord,
    signals: &ExtractedPermissionSignals,
) -> Option<SecurityFinding> {
    let (is_sideloaded, is_dropper_source, installer_label) =
        format_installer_display(&record.raw_installer);

    let mut score: u16 = 0;
    let mut tags: Vec<String> = Vec::new();
    let mut reasons: Vec<&'static str> = Vec::new();

    if is_sideloaded {
        tags.push("Sideloaded".to_string());
        if is_dropper_source {
            score += 34;
            reasons.push("installed directly from messenger/browser");
        } else {
            score += 24;
            reasons.push("installed outside verified app store");
        }
    }

    if signals.active_accessibility {
        score += 38;
        tags.push("Accessibility (Active)".to_string());
        reasons.push("active Accessibility screen control");
    } else if signals.declared_accessibility && is_sideloaded {
        score += 18;
        tags.push("Accessibility".to_string());
        reasons.push("requests Accessibility service binding");
    }

    if signals.active_device_admin {
        score += 38;
        tags.push("Device Admin (Active)".to_string());
        reasons.push("active Device Admin uninstall lock");
    } else if signals.declared_device_admin && is_sideloaded {
        score += 18;
        tags.push("Device Admin".to_string());
        reasons.push("declares Device Admin receiver");
    }

    if signals.sms_access {
        score += 26;
        tags.push("SMS / OTP".to_string());
        reasons.push("granted SMS read/intercept");
    }

    if signals.notification_listener {
        score += 20;
        tags.push("Notification Read".to_string());
        reasons.push("notification listener service");
    }

    if signals.overlay_window {
        score += 18;
        tags.push("Overlay".to_string());
        reasons.push("draw over other apps");
    }

    if signals.install_packages {
        score += 18;
        tags.push("Install APKs".to_string());
        reasons.push("can silently prompt APK installs");
    }

    if signals.call_log_or_mic {
        score += 12;
        tags.push("Call Log".to_string());
        reasons.push("call log access");
    }

    if signals.all_files_access && is_sideloaded {
        score += 10;
        tags.push("All Files".to_string());
    }

    // Toxic combination floors (banking overlay / OTP stealer / persistent dropper patterns)
    if is_sideloaded && (signals.active_accessibility || signals.active_device_admin) {
        score = score.max(86);
    }
    if is_sideloaded
        && (signals.sms_access || signals.notification_listener)
        && signals.overlay_window
    {
        score = score.max(88);
    }
    if is_sideloaded && signals.install_packages && is_dropper_source {
        score = score.max(72);
    }

    let clamped_score = score.min(100) as u8;

    // Only surface store-installed apps if they hold active Accessibility, active Device Admin, or toxic SMS+Overlay combo
    if !is_sideloaded
        && !signals.active_accessibility
        && !signals.active_device_admin
        && clamped_score < 42
    {
        return None;
    }

    let severity = if clamped_score >= 68 {
        "high"
    } else if clamped_score >= 38 {
        "review"
    } else {
        "info"
    };

    let risk_note = if reasons.is_empty() {
        "Standard permissions; verify installer trust".to_string()
    } else if !is_sideloaded {
        format!("Store-verified app holding {}", reasons.join(" + "))
    } else if reasons.len() == 1 && clamped_score <= 26 {
        "Sideloaded APK with no high-risk permission combinations".to_string()
    } else {
        let joined = reasons.join(", ");
        let mut chars = joined.chars();
        match chars.next() {
            Some(f) => format!("{}{}", f.to_ascii_uppercase(), chars.as_str()),
            None => joined,
        }
    };

    Some(SecurityFinding {
        package_name: record.package_name.clone(),
        label: humanize_package_title(&record.package_name),
        apk_path: record.apk_path.clone(),
        installer: installer_label,
        is_sideloaded,
        risk_score: clamped_score,
        risk_tags: tags,
        risk_note,
        severity: severity.to_string(),
    })
}

pub fn build_security_overview(
    total_user_apps: usize,
    sideloaded_count: usize,
    mut findings: Vec<SecurityFinding>,
) -> SecurityOverview {
    findings.sort_by(|a, b| {
        b.risk_score
            .cmp(&a.risk_score)
            .then_with(|| a.package_name.cmp(&b.package_name))
    });

    let high_risk_count = findings.iter().filter(|f| f.severity == "high").count();
    let review_count = findings.iter().filter(|f| f.severity == "review").count();
    let verified_store_count = total_user_apps.saturating_sub(sideloaded_count);

    SecurityOverview {
        total_user_apps,
        sideloaded_count,
        high_risk_count,
        review_count,
        verified_store_count,
        findings,
    }
}

pub fn mock_security_overview_for_serial(
    serial: &str,
    mock_state: &MockRuntimeState,
) -> SecurityOverview {
    let removed = mock_state.removed_packages.get(serial);
    let is_removed = |pkg: &str| removed.map(|s| s.contains(pkg)).unwrap_or(false);

    let mut findings = Vec::new();

    if !is_removed("com.ext.quickscreen.assist") {
        findings.push(SecurityFinding {
            package_name: "com.ext.quickscreen.assist".to_string(),
            label: "QuickScreen Assist".to_string(),
            apk_path: Some(
                "/data/app/~~qS91mK2==/com.ext.quickscreen.assist-xR44p==/base.apk".to_string(),
            ),
            installer: "Sideloaded from Telegram".to_string(),
            is_sideloaded: true,
            risk_score: 92,
            risk_tags: vec![
                "Sideloaded".to_string(),
                "Accessibility (Active)".to_string(),
                "Overlay".to_string(),
                "SMS / OTP".to_string(),
            ],
            risk_note:
                "Installed directly from messenger/browser, active Accessibility screen control, draw over other apps, granted SMS read/intercept"
                    .to_string(),
            severity: "high".to_string(),
        });
    }

    if !is_removed("com.apkmod.updater.dropper") {
        findings.push(SecurityFinding {
            package_name: "com.apkmod.updater.dropper".to_string(),
            label: "Updater Dropper".to_string(),
            apk_path: Some(
                "/data/app/~~dP18zL0==/com.apkmod.updater.dropper-mN72a==/base.apk".to_string(),
            ),
            installer: "Sideloaded via Browser (com.android.chrome)".to_string(),
            is_sideloaded: true,
            risk_score: 74,
            risk_tags: vec![
                "Sideloaded".to_string(),
                "Install APKs".to_string(),
                "Notification Read".to_string(),
            ],
            risk_note:
                "Installed directly from messenger/browser, notification listener service, can silently prompt APK installs"
                    .to_string(),
            severity: "high".to_string(),
        });
    }

    if !is_removed("com.utility.floating.clipboard") {
        findings.push(SecurityFinding {
            package_name: "com.utility.floating.clipboard".to_string(),
            label: "Floating Clipboard".to_string(),
            apk_path: Some(
                "/data/app/~~fC63wQ1==/com.utility.floating.clipboard-bT19e==/base.apk"
                    .to_string(),
            ),
            installer: "Manual APK Sideload (Package Installer)".to_string(),
            is_sideloaded: true,
            risk_score: 44,
            risk_tags: vec!["Sideloaded".to_string(), "Overlay".to_string()],
            risk_note: "Installed outside verified app store, draw over other apps".to_string(),
            severity: "review".to_string(),
        });
    }

    if !is_removed("org.videolan.vlc") {
        findings.push(SecurityFinding {
            package_name: "org.videolan.vlc".to_string(),
            label: "Vlc".to_string(),
            apk_path: Some(
                "/data/app/~~vL04nP8==/org.videolan.vlc-kW51c==/base.apk".to_string(),
            ),
            installer: "Manual APK Sideload (Package Installer)".to_string(),
            is_sideloaded: true,
            risk_score: 24,
            risk_tags: vec!["Sideloaded".to_string()],
            risk_note: "Sideloaded APK with no high-risk permission combinations".to_string(),
            severity: "info".to_string(),
        });
    }

    let sideloaded_count = findings.iter().filter(|f| f.is_sideloaded).count();
    let total_user_apps = 54 + sideloaded_count;
    build_security_overview(total_user_apps, sideloaded_count, findings)
}

pub async fn scan_real_security_auditor(
    runner: &AdbRunner,
    serial: &str,
) -> Result<SecurityOverview, String> {
    let (pm_res, acc_res, admin_res) = tokio::join!(
        runner.run_for_device(
            serial,
            &["shell", "pm", "list", "packages", "-f", "-i", "-3"],
            Duration::from_secs(12),
        ),
        runner.run_for_device(
            serial,
            &[
                "shell",
                "settings",
                "get",
                "secure",
                "enabled_accessibility_services",
            ],
            Duration::from_secs(6),
        ),
        runner.run_for_device(
            serial,
            &["shell", "dumpsys", "device_policy"],
            Duration::from_secs(8),
        ),
    );

    let pm_out = pm_res?;
    let records = parse_pm_packages_f_i(&pm_out.stdout);
    let total_user_apps = records.len();

    let active_acc = acc_res
        .ok()
        .map(|o| parse_enabled_accessibility_packages(&o.stdout))
        .unwrap_or_default();
    let active_admins = admin_res
        .ok()
        .map(|o| parse_active_device_admins(&o.stdout))
        .unwrap_or_default();

    let mut sideloaded_count = 0usize;
    let mut candidates_to_inspect: Vec<&InstalledUserAppRecord> = Vec::new();

    for rec in &records {
        let (is_sideloaded, _, _) = format_installer_display(&rec.raw_installer);
        if is_sideloaded {
            sideloaded_count += 1;
            candidates_to_inspect.push(rec);
        } else if active_acc.contains(&rec.package_name)
            || active_admins.contains(&rec.package_name)
        {
            candidates_to_inspect.push(rec);
        }
    }

    // Inspect dumpsys package offline in small concurrent batches of 4 so USB stays fast (~250-500ms)
    let mut signals_by_pkg: HashMap<String, ExtractedPermissionSignals> = HashMap::new();
    for chunk in candidates_to_inspect.iter().take(40).collect::<Vec<_>>().chunks(4) {
        let mut futs = Vec::with_capacity(chunk.len());
        for rec in chunk {
            let pkg = rec.package_name.as_str();
            futs.push(async move {
                let res = runner
                    .run_for_device(
                        serial,
                        &["shell", "dumpsys", "package", pkg],
                        Duration::from_secs(8),
                    )
                    .await;
                (pkg.to_string(), res)
            });
        }
        let batch_results = futures_util::future::join_all(futs).await;
        for (pkg, res) in batch_results {
            let is_acc = active_acc.contains(&pkg);
            let is_adm = active_admins.contains(&pkg);
            let sig = match res {
                Ok(out) if out.exit_code == 0 => {
                    parse_dumpsys_package_signals(&out.stdout, is_acc, is_adm)
                }
                _ => ExtractedPermissionSignals {
                    active_accessibility: is_acc,
                    active_device_admin: is_adm,
                    ..Default::default()
                },
            };
            signals_by_pkg.insert(pkg, sig);
        }
    }

    let mut findings = Vec::new();
    for rec in &records {
        let default_sig = ExtractedPermissionSignals {
            active_accessibility: active_acc.contains(&rec.package_name),
            active_device_admin: active_admins.contains(&rec.package_name),
            ..Default::default()
        };
        let sig = signals_by_pkg.get(&rec.package_name).unwrap_or(&default_sig);
        if let Some(finding) = score_app_security_finding(rec, sig) {
            if !is_protected_package(&finding.package_name) {
                findings.push(finding);
            }
        }
    }

    Ok(build_security_overview(
        total_user_apps,
        sideloaded_count,
        findings,
    ))
}

pub fn mock_hash_device_apk(package_name: &str) -> Result<ApkHashResult, String> {
    let clean = package_name.trim();
    if !is_valid_package_name(clean) {
        return Err("Invalid Android package identifier".to_string());
    }
    let (apk_path, sha256, size) = match clean {
        "com.ext.quickscreen.assist" => (
            "/data/app/~~qS91mK2==/com.ext.quickscreen.assist-xR44p==/base.apk".to_string(),
            DEMO_TROJAN_SHA256.to_string(),
            14_820_416,
        ),
        "com.apkmod.updater.dropper" => (
            "/data/app/~~dP18zL0==/com.apkmod.updater.dropper-mN72a==/base.apk".to_string(),
            DEMO_DROPPER_SHA256.to_string(),
            8_310_272,
        ),
        "org.videolan.vlc" => (
            "/data/app/~~vL04nP8==/org.videolan.vlc-kW51c==/base.apk".to_string(),
            DEMO_CLEAN_VLC_SHA256.to_string(),
            42_914_816,
        ),
        other => {
            use sha2::{Digest, Sha256};
            let mut hasher = Sha256::new();
            hasher.update(format!("reklaim-mock-apk:{other}").as_bytes());
            let hex_digest = hex::encode(hasher.finalize());
            (
                format!("/data/app/~~sim==/{other}-1==/base.apk"),
                hex_digest,
                19_402_112,
            )
        }
    };

    Ok(ApkHashResult {
        package_name: clean.to_string(),
        apk_path,
        sha256,
        size_bytes: Some(size),
    })
}

/// Computes on-device `sha256sum` of a package's `base.apk` directly on the Android phone
/// without transferring any APK bytes to the PC.
pub async fn hash_real_device_apk(
    runner: &AdbRunner,
    serial: &str,
    package_name: &str,
    known_apk_path: Option<&str>,
) -> Result<ApkHashResult, String> {
    let pkg = package_name.trim();
    if !is_valid_package_name(pkg) {
        return Err("Invalid Android package identifier".to_string());
    }

    let resolved_path = if let Some(p) = known_apk_path.filter(|p| is_safe_device_apk_path(p)) {
        p.to_string()
    } else {
        let pm_out = runner
            .run_for_device(serial, &["shell", "pm", "path", pkg], Duration::from_secs(8))
            .await?;
        let found = pm_out
            .stdout
            .lines()
            .filter_map(|l| l.trim().strip_prefix("package:"))
            .map(|p| p.trim())
            .find(|p| p.ends_with("/base.apk") && is_safe_device_apk_path(p))
            .or_else(|| {
                pm_out
                    .stdout
                    .lines()
                    .filter_map(|l| l.trim().strip_prefix("package:"))
                    .map(|p| p.trim())
                    .find(|p| is_safe_device_apk_path(p))
            })
            .ok_or_else(|| format!("Could not resolve APK path on device for {pkg}"))?;
        found.to_string()
    };

    let quoted = posix_shell_quote(&resolved_path);
    let hash_args = ["shell", "sha256sum", quoted.as_str()];
    let stat_args = ["shell", "stat", "-c", "%s", quoted.as_str()];
    let (hash_res, stat_res) = tokio::join!(
        runner.run_for_device(serial, &hash_args, Duration::from_secs(20)),
        runner.run_for_device(serial, &stat_args, Duration::from_secs(6)),
    );

    let hash_out = hash_res?;
    let digest = hash_out
        .stdout
        .split_whitespace()
        .next()
        .unwrap_or("")
        .trim()
        .to_ascii_lowercase();

    if !is_valid_sha256_hex(&digest) {
        return Err(format!(
            "Device sha256sum did not return a valid 64-hex digest: {}",
            hash_out.combined()
        ));
    }

    let size_bytes = stat_res
        .ok()
        .and_then(|o| o.stdout.trim().parse::<u64>().ok());

    Ok(ApkHashResult {
        package_name: pkg.to_string(),
        apk_path: resolved_path,
        sha256: digest,
        size_bytes,
    })
}

/// Opt-in hash-only reputation lookup. Transmits ONLY the validated 64-char SHA-256 hex string—
/// never APK files, package names, or device serials.
pub async fn lookup_sha256_reputation(
    req: &HashLookupRequest,
) -> Result<HashReputationResult, String> {
    let sha256 = req.sha256.trim().to_ascii_lowercase();
    if !is_valid_sha256_hex(&sha256) {
        return Err("Invalid SHA-256 digest (expected 64 hexadecimal characters)".to_string());
    }

    let provider = req.provider.trim().to_ascii_lowercase();

    // Instant deterministic offline responses for ReKlaim's 3 built-in simulated demo hashes
    if sha256 == DEMO_TROJAN_SHA256 {
        return Ok(HashReputationResult {
            sha256,
            provider: provider.clone(),
            verdict: "malicious".to_string(),
            detections: Some(34),
            total_engines: Some(66),
            signature: Some("Android.Trojan.Banker.Overlay (Demo Sample)".to_string()),
            summary: "Known Android Accessibility + SMS overlay trojan signature (simulated)"
                .to_string(),
        });
    }
    if sha256 == DEMO_DROPPER_SHA256 {
        return Ok(HashReputationResult {
            sha256,
            provider: provider.clone(),
            verdict: "suspicious".to_string(),
            detections: Some(9),
            total_engines: Some(66),
            signature: Some("Android.Riskware.Dropper (Demo Sample)".to_string()),
            summary: "Flagged as sideloaded APK dropper installer (simulated)".to_string(),
        });
    }
    if sha256 == DEMO_CLEAN_VLC_SHA256 {
        return Ok(HashReputationResult {
            sha256,
            provider: provider.clone(),
            verdict: "clean".to_string(),
            detections: Some(0),
            total_engines: Some(66),
            signature: None,
            summary: "0/66 engines flagged · known clean VideoLAN release (simulated)".to_string(),
        });
    }

    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(12))
        .user_agent("ReKlaim-Desktop-SecurityAuditor/1.0")
        .build()
        .map_err(|e| format!("Failed building HTTPS client: {e}"))?;

    if provider == "virustotal" {
        let key = req
            .api_key
            .as_deref()
            .map(|k| k.trim())
            .filter(|k| !k.is_empty())
            .ok_or_else(|| {
                "Enter your VirusTotal API key first (or switch provider to MalwareBazaar)"
                    .to_string()
            })?;

        let url = format!("https://www.virustotal.com/api/v3/files/{sha256}");
        let resp = client
            .get(&url)
            .header("x-apikey", key)
            .send()
            .await
            .map_err(|e| format!("VirusTotal HTTPS request failed: {e}"))?;

        if resp.status().as_u16() == 404 {
            return Ok(HashReputationResult {
                sha256,
                provider: "virustotal".to_string(),
                verdict: "not_listed".to_string(),
                detections: Some(0),
                total_engines: None,
                signature: None,
                summary: "Hash not previously submitted to VirusTotal".to_string(),
            });
        }
        if !resp.status().is_success() {
            return Err(format!(
                "VirusTotal API returned HTTP {}",
                resp.status().as_u16()
            ));
        }

        let json: serde_json::Value = resp
            .json()
            .await
            .map_err(|e| format!("Invalid JSON from VirusTotal: {e}"))?;

        let stats = &json["data"]["attributes"]["last_analysis_stats"];
        let malicious = stats["malicious"].as_u64().unwrap_or(0) as u32;
        let suspicious = stats["suspicious"].as_u64().unwrap_or(0) as u32;
        let harmless = stats["harmless"].as_u64().unwrap_or(0) as u32;
        let undetected = stats["undetected"].as_u64().unwrap_or(0) as u32;
        let total = malicious + suspicious + harmless + undetected;

        let threat_label = json["data"]["attributes"]["popular_threat_classification"]
            ["suggested_threat_label"]
            .as_str()
            .map(|s| s.to_string());

        let (verdict, summary) = if malicious > 0 {
            (
                "malicious",
                format!("{malicious}/{total} security engines flagged this APK hash"),
            )
        } else if suspicious > 0 {
            (
                "suspicious",
                format!("{suspicious}/{total} engines marked this APK hash suspicious"),
            )
        } else {
            (
                "clean",
                format!("0/{total} security engines flagged · clean on VirusTotal"),
            )
        };

        return Ok(HashReputationResult {
            sha256,
            provider: "virustotal".to_string(),
            verdict: verdict.to_string(),
            detections: Some(malicious + suspicious),
            total_engines: Some(total),
            signature: threat_label,
            summary,
        });
    }

    // Default provider: MalwareBazaar (abuse.ch) hash-only POST `query=get_info&hash=<sha256>`
    let mut req_builder = client
        .post("https://mb-api.abuse.ch/api/v1/")
        .header("Content-Type", "application/x-www-form-urlencoded")
        .body(format!("query=get_info&hash={sha256}"));

    if let Some(auth_key) = req
        .api_key
        .as_deref()
        .map(|k| k.trim())
        .filter(|k| !k.is_empty())
    {
        req_builder = req_builder.header("Auth-Key", auth_key);
    }

    let resp = req_builder
        .send()
        .await
        .map_err(|e| format!("MalwareBazaar HTTPS request failed: {e}"))?;

    if resp.status().as_u16() == 401 || resp.status().as_u16() == 403 {
        return Err(
            "MalwareBazaar requested an abuse.ch Auth-Key header (paste your free Auth-Key or VirusTotal key)"
                .to_string(),
        );
    }
    if !resp.status().is_success() {
        return Err(format!(
            "MalwareBazaar API returned HTTP {}",
            resp.status().as_u16()
        ));
    }

    let json: serde_json::Value = resp
        .json()
        .await
        .map_err(|e| format!("Invalid JSON from MalwareBazaar: {e}"))?;

    let status = json["query_status"].as_str().unwrap_or("");
    match status {
        "hash_not_found" => Ok(HashReputationResult {
            sha256,
            provider: "malwarebazaar".to_string(),
            verdict: "not_listed".to_string(),
            detections: Some(0),
            total_engines: None,
            signature: None,
            summary: "Not listed in MalwareBazaar malware corpus".to_string(),
        }),
        "ok" => {
            let first = &json["data"][0];
            let sig = first["signature"]
                .as_str()
                .map(|s| s.to_string())
                .or_else(|| first["file_type"].as_str().map(|s| s.to_string()));
            let summary = match &sig {
                Some(s) => format!("Known malware hash in MalwareBazaar ({s})"),
                None => "Known malware sample reported in MalwareBazaar".to_string(),
            };
            Ok(HashReputationResult {
                sha256,
                provider: "malwarebazaar".to_string(),
                verdict: "malicious".to_string(),
                detections: Some(1),
                total_engines: None,
                signature: sig,
                summary,
            })
        }
        other => Err(format!("MalwareBazaar query status: {other}")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_android14_scrambled_apk_paths_and_installers() {
        let raw = "\
package:/data/app/~~qS91mK2==/com.ext.quickscreen.assist-xR44p==/base.apk=com.ext.quickscreen.assist  installer=org.telegram.messenger
package:/data/app/~~vL04nP8==/org.videolan.vlc-kW51c==/base.apk=org.videolan.vlc  installer=null
package:/data/app/~~gM22aB1==/com.spotify.music-zP10d==/base.apk=com.spotify.music  installer=com.android.vending
";
        let parsed = parse_pm_packages_f_i(raw);
        assert_eq!(parsed.len(), 3);
        assert_eq!(parsed[0].package_name, "com.ext.quickscreen.assist");
        assert_eq!(
            parsed[0].apk_path.as_deref(),
            Some("/data/app/~~qS91mK2==/com.ext.quickscreen.assist-xR44p==/base.apk")
        );
        assert_eq!(parsed[0].raw_installer, "org.telegram.messenger");
        assert_eq!(parsed[1].raw_installer, "null");
        assert_eq!(parsed[2].raw_installer, "com.android.vending");
    }

    #[test]
    fn scores_toxic_sideload_permission_combos_accurately() {
        let dumpsys_trojan = "\
  Packages:
    Package [com.ext.quickscreen.assist] (1a2b3c):
      requested permissions:
        android.permission.SYSTEM_ALERT_WINDOW
        android.permission.REQUEST_INSTALL_PACKAGES
        android.permission.READ_SMS
        android.permission.BIND_ACCESSIBILITY_SERVICE
      runtime permissions:
        android.permission.READ_SMS: granted=true, flags=[ USER_SENSITIVE_WHEN_GRANTED ]
";
        let acc = parse_enabled_accessibility_packages(
            "com.ext.quickscreen.assist/com.ext.quickscreen.assist.AssistSvc",
        );
        assert!(acc.contains("com.ext.quickscreen.assist"));

        let sig = parse_dumpsys_package_signals(dumpsys_trojan, true, false);
        assert!(sig.active_accessibility);
        assert!(sig.sms_access);
        assert!(sig.overlay_window);
        assert!(sig.install_packages);

        let rec_trojan = InstalledUserAppRecord {
            package_name: "com.ext.quickscreen.assist".to_string(),
            apk_path: Some("/data/app/~~a==/com.ext.quickscreen.assist-b==/base.apk".to_string()),
            raw_installer: "org.telegram.messenger".to_string(),
        };
        let finding = score_app_security_finding(&rec_trojan, &sig).unwrap();
        assert_eq!(finding.severity, "high");
        assert!(finding.risk_score >= 88);
        assert!(finding.is_sideloaded);

        // Clean sideloaded app (VLC) stays low-risk `info`
        let rec_vlc = InstalledUserAppRecord {
            package_name: "org.videolan.vlc".to_string(),
            apk_path: Some("/data/app/~~v==/org.videolan.vlc-c==/base.apk".to_string()),
            raw_installer: "com.google.android.packageinstaller".to_string(),
        };
        let vlc_finding =
            score_app_security_finding(&rec_vlc, &ExtractedPermissionSignals::default()).unwrap();
        assert_eq!(vlc_finding.severity, "info");
        assert!(vlc_finding.risk_score < 35);

        // Normal Play Store app without Accessibility or Device Admin is omitted from findings
        let rec_store = InstalledUserAppRecord {
            package_name: "com.spotify.music".to_string(),
            apk_path: None,
            raw_installer: "com.android.vending".to_string(),
        };
        assert!(score_app_security_finding(&rec_store, &ExtractedPermissionSignals::default()).is_none());
    }

    #[tokio::test]
    async fn validates_sha256_before_reputation_lookup() {
        assert!(is_valid_sha256_hex(DEMO_TROJAN_SHA256));
        assert!(!is_valid_sha256_hex("not-a-sha256"));

        let bad = lookup_sha256_reputation(&HashLookupRequest {
            sha256: "/storage/emulated/0/secret.apk".to_string(),
            provider: "malwarebazaar".to_string(),
            api_key: None,
        })
        .await;
        assert!(bad.is_err());

        let demo_hit = lookup_sha256_reputation(&HashLookupRequest {
            sha256: DEMO_TROJAN_SHA256.to_string(),
            provider: "malwarebazaar".to_string(),
            api_key: None,
        })
        .await
        .unwrap();
        assert_eq!(demo_hit.verdict, "malicious");
    }
}
