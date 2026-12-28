use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::time::Duration;

use crate::adb::connection::ConnectionTransport;
use crate::adb::runner::AdbRunner;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StorageStats {
    pub total_bytes: u64,
    pub used_bytes: u64,
    pub free_bytes: u64,
    pub used_percent: f32,
    pub mount_point: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MemoryStats {
    pub total_bytes: u64,
    pub available_bytes: u64,
    pub used_bytes: u64,
    pub used_percent: f32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BatteryStats {
    pub level_percent: u8,
    pub status_label: String,
    pub temperature_celsius: Option<f32>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OemProfileInfo {
    pub catalog_key: String,
    pub skin_name: String,
    pub skin_version: Option<String>,
    pub critical_packages_note: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DeviceTelemetry {
    pub serial: String,
    pub transport: ConnectionTransport,
    pub is_mock: bool,
    pub manufacturer: String,
    pub brand: String,
    pub model: String,
    pub marketing_name: String,
    pub device_codename: String,
    pub android_version: String,
    pub sdk_int: u32,
    pub security_patch: String,
    pub build_display: String,
    pub cpu_abi: String,
    pub oem_profile: OemProfileInfo,
    pub storage: StorageStats,
    pub memory: MemoryStats,
    pub battery: BatteryStats,
}

pub fn parse_getprop(output: &str) -> HashMap<String, String> {
    let mut map = HashMap::new();
    for line in output.lines() {
        let trimmed = line.trim();
        // Format: [ro.product.model]: [2311DRK48G]
        if let Some((left, right)) = trimmed.split_once("]: [") {
            let key = left.trim_start_matches('[').trim();
            let val = right.trim_end_matches(']').trim();
            if !key.is_empty() {
                map.insert(key.to_string(), val.to_string());
            }
        }
    }
    map
}

pub fn detect_oem_profile(props: &HashMap<String, String>) -> OemProfileInfo {
    let manufacturer = props
        .get("ro.product.manufacturer")
        .or_else(|| props.get("ro.product.vendor.manufacturer"))
        .map(|s| s.to_lowercase())
        .unwrap_or_default();
    let brand = props
        .get("ro.product.brand")
        .map(|s| s.to_lowercase())
        .unwrap_or_default();

    // Xiaomi / Redmi / POCO (HyperOS vs MIUI)
    let hyperos_ver = props
        .get("ro.mi.os.version.name")
        .filter(|v| !v.is_empty())
        .cloned()
        .or_else(|| {
            props
                .get("ro.build.version.incremental")
                .filter(|v| v.starts_with("OS1.") || v.starts_with("OS2."))
                .cloned()
        });
    if hyperos_ver.is_some()
        || props.contains_key("ro.miui.ui.version.name")
        || manufacturer.contains("xiaomi")
        || brand == "xiaomi"
        || brand == "redmi"
        || brand == "poco"
    {
        let (skin_name, skin_version) = if let Some(hv) = hyperos_ver {
            ("Xiaomi HyperOS".to_string(), Some(hv))
        } else {
            let miui = props
                .get("ro.miui.ui.version.name")
                .filter(|v| !v.is_empty())
                .cloned();
            ("Xiaomi MIUI".to_string(), miui)
        };
        return OemProfileInfo {
            catalog_key: "xiaomi".to_string(),
            skin_name,
            skin_version,
            critical_packages_note:
                "Protects com.miui.securitycenter and com.xiaomi.finddevice to prevent HyperOS/MIUI recovery bootloops"
                    .to_string(),
        };
    }

    // Samsung One UI
    if props.contains_key("ro.build.version.oneui")
        || manufacturer.contains("samsung")
        || brand == "samsung"
    {
        let oneui_ver = props.get("ro.build.version.oneui").and_then(|raw| {
            let num: u32 = raw.parse().ok()?;
            let major = num / 10000;
            let minor = (num % 10000) / 100;
            if major > 0 {
                Some(format!("{major}.{minor}"))
            } else {
                None
            }
        });
        return OemProfileInfo {
            catalog_key: "samsung".to_string(),
            skin_name: "Samsung One UI".to_string(),
            skin_version: oneui_ver,
            critical_packages_note:
                "Protects Knox core, SystemUI, and Samsung dialer/IMS packages required by One UI"
                    .to_string(),
        };
    }

    // Oppo / OnePlus / Realme (ColorOS / OxygenOS / Realme UI)
    if props.contains_key("ro.build.version.oplusrom")
        || manufacturer.contains("oppo")
        || manufacturer.contains("oneplus")
        || manufacturer.contains("realme")
        || brand == "oppo"
        || brand == "oneplus"
        || brand == "realme"
    {
        let skin_name = if brand == "oneplus" || manufacturer.contains("oneplus") {
            "OxygenOS / ColorOS"
        } else if brand == "realme" || manufacturer.contains("realme") {
            "Realme UI"
        } else {
            "Oppo ColorOS"
        };
        let skin_version = props
            .get("ro.oxygen.version")
            .or_else(|| props.get("ro.build.version.oplusrom"))
            .filter(|v| !v.is_empty())
            .cloned();
        return OemProfileInfo {
            catalog_key: "oplus".to_string(),
            skin_name: skin_name.to_string(),
            skin_version,
            critical_packages_note:
                "Protects Oplus core framework, Athena guardrails, and permission controller services"
                    .to_string(),
        };
    }

    // Vivo / iQOO
    if props.contains_key("ro.vivo.os.build.display.id")
        || manufacturer.contains("vivo")
        || brand == "vivo"
        || brand == "iqoo"
    {
        let skin_version = props
            .get("ro.vivo.os.build.display.id")
            .filter(|v| !v.is_empty())
            .cloned();
        return OemProfileInfo {
            catalog_key: "vivo".to_string(),
            skin_name: "Funtouch OS / OriginOS".to_string(),
            skin_version,
            critical_packages_note:
                "Protects Vivo system manager and Abe core power services".to_string(),
        };
    }

    // Google Pixel
    if manufacturer.contains("google") || brand == "google" {
        return OemProfileInfo {
            catalog_key: "google".to_string(),
            skin_name: "Pixel UI (Google Android)".to_string(),
            skin_version: props.get("ro.build.version.release").cloned(),
            critical_packages_note:
                "Protects Google Play Services core, Pixel Launcher dependencies, and carrier provisioning"
                    .to_string(),
        };
    }

    OemProfileInfo {
        catalog_key: "aosp".to_string(),
        skin_name: "AOSP / Standard Android".to_string(),
        skin_version: props.get("ro.build.version.release").cloned(),
        critical_packages_note:
            "Protects core AOSP telephony, PackageInstaller, and SystemUI services".to_string(),
    }
}

pub fn parse_df_storage(output: &str) -> StorageStats {
    // Handles toybox `df -k /data`:
    // Filesystem     1K-blocks     Used Available Use% Mounted on
    // /dev/block/dm-9 235124736 148212400  86781264  64% /data
    let mut tokens_lines: Vec<Vec<&str>> = Vec::new();
    for line in output.lines() {
        let t = line.trim();
        if t.is_empty() || t.to_lowercase().starts_with("filesystem") {
            continue;
        }
        tokens_lines.push(t.split_whitespace().collect());
    }

    // Handle wrapped 2-line df output if filesystem path is very long
    let flat: Vec<&str> = if tokens_lines.len() >= 2 && tokens_lines[0].len() == 1 {
        let mut combined = vec![tokens_lines[0][0]];
        combined.extend_from_slice(&tokens_lines[1]);
        combined
    } else if let Some(last) = tokens_lines.last() {
        last.clone()
    } else {
        Vec::new()
    };

    if flat.len() >= 5 {
        let total_kb = flat[1].parse::<u64>().unwrap_or(0);
        let used_kb = flat[2].parse::<u64>().unwrap_or(0);
        let avail_kb = flat[3].parse::<u64>().unwrap_or(0);
        let mount = flat.get(5).copied().unwrap_or("/data").to_string();

        let total_bytes = total_kb.saturating_mul(1024);
        let used_bytes = used_kb.saturating_mul(1024);
        let free_bytes = avail_kb.saturating_mul(1024);
        let used_percent = if total_bytes > 0 {
            ((used_bytes as f64 / total_bytes as f64) * 100.0) as f32
        } else {
            0.0
        };

        return StorageStats {
            total_bytes,
            used_bytes,
            free_bytes,
            used_percent,
            mount_point: mount,
        };
    }

    StorageStats {
        total_bytes: 0,
        used_bytes: 0,
        free_bytes: 0,
        used_percent: 0.0,
        mount_point: "/data".to_string(),
    }
}

pub fn parse_meminfo(output: &str) -> MemoryStats {
    let mut total_kb: u64 = 0;
    let mut avail_kb: u64 = 0;
    let mut free_kb: u64 = 0;

    for line in output.lines() {
        let mut parts = line.split_whitespace();
        let Some(key) = parts.next() else {
            continue;
        };
        let Some(val_str) = parts.next() else {
            continue;
        };
        let Ok(val) = val_str.parse::<u64>() else {
            continue;
        };
        match key {
            "MemTotal:" => total_kb = val,
            "MemAvailable:" => avail_kb = val,
            "MemFree:" => free_kb = val,
            _ => {}
        }
    }

    let effective_avail_kb = if avail_kb > 0 { avail_kb } else { free_kb };
    let total_bytes = total_kb.saturating_mul(1024);
    let available_bytes = effective_avail_kb.min(total_kb).saturating_mul(1024);
    let used_bytes = total_bytes.saturating_sub(available_bytes);
    let used_percent = if total_bytes > 0 {
        ((used_bytes as f64 / total_bytes as f64) * 100.0) as f32
    } else {
        0.0
    };

    MemoryStats {
        total_bytes,
        available_bytes,
        used_bytes,
        used_percent,
    }
}

pub fn parse_battery(output: &str) -> BatteryStats {
    let mut level: u8 = 0;
    let mut scale: u32 = 100;
    let mut status_code: u8 = 0;
    let mut temp_tenths: Option<i32> = None;

    for line in output.lines() {
        let trimmed = line.trim();
        if let Some((k, v)) = trimmed.split_once(':') {
            let key = k.trim();
            let val = v.trim();
            match key {
                "level" => {
                    if let Ok(n) = val.parse::<u32>() {
                        level = n.min(100) as u8;
                    }
                }
                "scale" => {
                    if let Ok(n) = val.parse::<u32>() {
                        if n > 0 {
                            scale = n;
                        }
                    }
                }
                "status" => {
                    if let Ok(n) = val.parse::<u8>() {
                        status_code = n;
                    }
                }
                "temperature" => {
                    if let Ok(n) = val.parse::<i32>() {
                        temp_tenths = Some(n);
                    }
                }
                _ => {}
            }
        }
    }

    let normalized_level = if scale != 100 && scale > 0 {
        (((level as u32) * 100) / scale).min(100) as u8
    } else {
        level
    };

    // Android BatteryManager constants: 2=CHARGING, 3=DISCHARGING, 4=NOT_CHARGING, 5=FULL
    let status_label = match status_code {
        2 => "Charging",
        3 => "Discharging",
        4 => "Not charging",
        5 => "Full",
        _ => "Connected",
    }
    .to_string();

    BatteryStats {
        level_percent: normalized_level,
        status_label,
        temperature_celsius: temp_tenths.map(|t| (t as f32) / 10.0),
    }
}

pub async fn fetch_device_telemetry(
    runner: &AdbRunner,
    serial: &str,
    transport: ConnectionTransport,
) -> Result<DeviceTelemetry, String> {
    let (prop_res, df_res, mem_res, bat_res) = tokio::join!(
        runner.run_for_device(serial, &["shell", "getprop"], Duration::from_secs(8)),
        runner.run_for_device(serial, &["shell", "df", "-k", "/data"], Duration::from_secs(6)),
        runner.run_for_device(serial, &["shell", "cat", "/proc/meminfo"], Duration::from_secs(6)),
        runner.run_for_device(serial, &["shell", "dumpsys", "battery"], Duration::from_secs(6)),
    );

    let prop_out = prop_res?;
    if prop_out.exit_code != 0 {
        return Err(format!(
            "Could not read properties from device {serial}: {}",
            prop_out.combined()
        ));
    }

    let props = parse_getprop(&prop_out.stdout);
    let oem_profile = detect_oem_profile(&props);

    let manufacturer = props
        .get("ro.product.manufacturer")
        .cloned()
        .unwrap_or_else(|| "Unknown".to_string());
    let brand = props
        .get("ro.product.brand")
        .cloned()
        .unwrap_or_else(|| manufacturer.clone());
    let model = props
        .get("ro.product.model")
        .cloned()
        .unwrap_or_else(|| serial.to_string());
    let marketing_name = props
        .get("ro.product.marketname")
        .or_else(|| props.get("ro.vendor.oplus.market.name"))
        .or_else(|| props.get("ro.config.marketing_name"))
        .filter(|s| !s.trim().is_empty())
        .cloned()
        .unwrap_or_else(|| model.clone());
    let device_codename = props
        .get("ro.product.device")
        .cloned()
        .unwrap_or_else(|| "android".to_string());
    let android_version = props
        .get("ro.build.version.release")
        .cloned()
        .unwrap_or_else(|| "Unknown".to_string());
    let sdk_int = props
        .get("ro.build.version.sdk")
        .and_then(|s| s.parse::<u32>().ok())
        .unwrap_or(0);
    let security_patch = props
        .get("ro.build.version.security_patch")
        .cloned()
        .unwrap_or_else(|| "Unknown".to_string());
    let build_display = props
        .get("ro.build.display.id")
        .cloned()
        .unwrap_or_else(|| "Unknown".to_string());
    let cpu_abi = props
        .get("ro.product.cpu.abi")
        .cloned()
        .unwrap_or_else(|| "arm64-v8a".to_string());

    let storage = df_res
        .ok()
        .filter(|o| o.exit_code == 0)
        .map(|o| parse_df_storage(&o.stdout))
        .unwrap_or(StorageStats {
            total_bytes: 0,
            used_bytes: 0,
            free_bytes: 0,
            used_percent: 0.0,
            mount_point: "/data".to_string(),
        });

    let memory = mem_res
        .ok()
        .filter(|o| o.exit_code == 0)
        .map(|o| parse_meminfo(&o.stdout))
        .unwrap_or(MemoryStats {
            total_bytes: 0,
            available_bytes: 0,
            used_bytes: 0,
            used_percent: 0.0,
        });

    let battery = bat_res
        .ok()
        .filter(|o| o.exit_code == 0)
        .map(|o| parse_battery(&o.stdout))
        .unwrap_or(BatteryStats {
            level_percent: 0,
            status_label: "Unknown".to_string(),
            temperature_celsius: None,
        });

    Ok(DeviceTelemetry {
        serial: serial.to_string(),
        transport,
        is_mock: false,
        manufacturer,
        brand,
        model,
        marketing_name,
        device_codename,
        android_version,
        sdk_int,
        security_patch,
        build_display,
        cpu_abi,
        oem_profile,
        storage,
        memory,
        battery,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_xiaomi_hyperos_and_samsung_oneui() {
        let raw_hyperos = "\
[ro.product.manufacturer]: [Xiaomi]
[ro.product.brand]: [POCO]
[ro.product.model]: [2311DRK48G]
[ro.product.marketname]: [POCO X6 Pro 5G]
[ro.mi.os.version.name]: [OS1.0.14.0.UNLMIXM]
";
        let props = parse_getprop(raw_hyperos);
        let profile = detect_oem_profile(&props);
        assert_eq!(profile.catalog_key, "xiaomi");
        assert_eq!(profile.skin_name, "Xiaomi HyperOS");
        assert_eq!(
            profile.skin_version.as_deref(),
            Some("OS1.0.14.0.UNLMIXM")
        );

        let raw_samsung = "\
[ro.product.manufacturer]: [samsung]
[ro.product.brand]: [samsung]
[ro.build.version.oneui]: [60100]
";
        let props_sam = parse_getprop(raw_samsung);
        let profile_sam = detect_oem_profile(&props_sam);
        assert_eq!(profile_sam.catalog_key, "samsung");
        assert_eq!(profile_sam.skin_name, "Samsung One UI");
        assert_eq!(profile_sam.skin_version.as_deref(), Some("6.1"));
    }

    #[test]
    fn parses_df_meminfo_and_battery() {
        let df = "\
Filesystem     1K-blocks      Used Available Use% Mounted on
/dev/block/dm-9 115343360  89128960  26214400  78% /data
";
        let stor = parse_df_storage(df);
        assert_eq!(stor.total_bytes, 115343360 * 1024);
        assert_eq!(stor.used_bytes, 89128960 * 1024);
        assert_eq!(stor.free_bytes, 26214400 * 1024);
        assert_eq!(stor.mount_point, "/data");

        let mem = "\
MemTotal:        7824100 kB
MemFree:          312000 kB
MemAvailable:    2910400 kB
";
        let m = parse_meminfo(mem);
        assert_eq!(m.total_bytes, 7824100 * 1024);
        assert_eq!(m.available_bytes, 2910400 * 1024);

        let bat = "\
Current Battery Service state:
  AC powered: false
  USB powered: true
  status: 2
  level: 84
  scale: 100
  temperature: 335
";
        let b = parse_battery(bat);
        assert_eq!(b.level_percent, 84);
        assert_eq!(b.status_label, "Charging");
        assert_eq!(b.temperature_celsius, Some(33.5));
    }
}
