use std::collections::{HashMap, HashSet};

use crate::adb::connection::{
    ConnectedDeviceItem, ConnectionTransport, DeviceAuthState, MdnsServiceItem, MdnsServiceKind,
};
use crate::adb::telemetry::{
    BatteryStats, DeviceTelemetry, MemoryStats, OemProfileInfo, StorageStats,
};
use crate::providers::DeviceProvider;

#[derive(Debug, Clone)]
pub struct MockRuntimeState {
    pub enabled: bool,
    pub redmi_authorized: bool,
    pub wireless_paired: bool,
    pub wireless_connected: bool,
    pub removed_packages: HashMap<String, HashSet<String>>,
    pub restored_packages: HashMap<String, HashSet<String>>,
    pub deleted_paths: HashMap<String, HashSet<String>>,
    pub reclaimed_bytes: HashMap<String, u64>,
    pub caches_trimmed: HashSet<String>,
}

impl Default for MockRuntimeState {
    fn default() -> Self {
        Self {
            enabled: false,
            redmi_authorized: false,
            wireless_paired: false,
            wireless_connected: false,
            removed_packages: HashMap::new(),
            restored_packages: HashMap::new(),
            deleted_paths: HashMap::new(),
            reclaimed_bytes: HashMap::new(),
            caches_trimmed: HashSet::new(),
        }
    }
}

impl MockRuntimeState {
    pub fn reset_session(&mut self) {
        self.redmi_authorized = false;
        self.wireless_paired = false;
        self.wireless_connected = false;
        self.removed_packages.clear();
        self.restored_packages.clear();
        self.deleted_paths.clear();
        self.reclaimed_bytes.clear();
        self.caches_trimmed.clear();
    }

    pub fn record_debloat(&mut self, serial: &str, pkg: &str) {
        let trimmed = pkg.trim().to_string();
        if let Some(restored) = self.restored_packages.get_mut(serial) {
            restored.remove(&trimmed);
        }
        self.removed_packages
            .entry(serial.to_string())
            .or_default()
            .insert(trimmed);
    }

    pub fn record_restore(&mut self, serial: &str, pkg: &str) {
        let trimmed = pkg.trim().to_string();
        if let Some(removed) = self.removed_packages.get_mut(serial) {
            removed.remove(&trimmed);
        }
        self.restored_packages
            .entry(serial.to_string())
            .or_default()
            .insert(trimmed);
    }

    pub fn record_deleted_path(&mut self, serial: &str, path: &str, size_bytes: u64) {
        let clean = path.trim().to_string();
        let inserted = self
            .deleted_paths
            .entry(serial.to_string())
            .or_default()
            .insert(clean);
        if inserted && size_bytes > 0 {
            let entry = self.reclaimed_bytes.entry(serial.to_string()).or_insert(0);
            *entry = entry.saturating_add(size_bytes);
        }
    }

    pub fn record_trim_caches(&mut self, serial: &str, trim_bytes: u64) {
        if self.caches_trimmed.insert(serial.to_string()) && trim_bytes > 0 {
            let entry = self.reclaimed_bytes.entry(serial.to_string()).or_insert(0);
            *entry = entry.saturating_add(trim_bytes);
        }
    }

    /// Replays persisted simulated device debloat/restore history from disk so testing Undo
    /// across `reklaim.exe` restarts works seamlessly on Demo Phones too.
    pub fn hydrate_from_history(
        &mut self,
        history: &[crate::adb::profiles::ActionHistoryEntry],
    ) {
        for entry in history.iter().rev() {
            if !entry.is_mock {
                continue;
            }
            for pkg in &entry.removed_packages {
                self.record_debloat(&entry.device_serial, pkg);
            }
            for pkg in &entry.restored_packages {
                self.record_restore(&entry.device_serial, pkg);
            }
        }
    }
}

pub struct MockDeviceProvider {
    state: MockRuntimeState,
}

impl MockDeviceProvider {
    pub fn new(state: MockRuntimeState) -> Self {
        Self { state }
    }
}

const GB: u64 = 1024 * 1024 * 1024;
const MB: u64 = 1024 * 1024;

impl MockDeviceProvider {
    fn adjust_telemetry(&self, mut telemetry: DeviceTelemetry) -> DeviceTelemetry {
        let reclaimed = self
            .state
            .reclaimed_bytes
            .get(&telemetry.serial)
            .copied()
            .unwrap_or(0);

        if reclaimed > 0 && telemetry.storage.total_bytes > 0 {
            let min_os_floor = (6 * GB).min(telemetry.storage.used_bytes);
            let new_used = telemetry
                .storage
                .used_bytes
                .saturating_sub(reclaimed)
                .max(min_os_floor);
            let new_free = telemetry.storage.total_bytes.saturating_sub(new_used);
            let new_pct =
                ((new_used as f64 / telemetry.storage.total_bytes as f64) * 100.0) as f32;

            telemetry.storage.used_bytes = new_used;
            telemetry.storage.free_bytes = new_free;
            telemetry.storage.used_percent = (new_pct * 10.0).round() / 10.0;
        }

        let removed_count = self
            .state
            .removed_packages
            .get(&telemetry.serial)
            .map(|s| s.len() as u64)
            .unwrap_or(0);

        if removed_count > 0 && telemetry.memory.total_bytes > 0 {
            let freed_ram = removed_count.saturating_mul(36 * MB);
            let min_ram_used = (1024 * MB).min(telemetry.memory.used_bytes);
            let new_ram_used = telemetry
                .memory
                .used_bytes
                .saturating_sub(freed_ram)
                .max(min_ram_used);
            let new_ram_avail = telemetry.memory.total_bytes.saturating_sub(new_ram_used);
            let new_ram_pct =
                ((new_ram_used as f64 / telemetry.memory.total_bytes as f64) * 100.0) as f32;

            telemetry.memory.used_bytes = new_ram_used;
            telemetry.memory.available_bytes = new_ram_avail;
            telemetry.memory.used_percent = (new_ram_pct * 10.0).round() / 10.0;
        }

        telemetry
    }
}

impl DeviceProvider for MockDeviceProvider {
    async fn list_devices(&self) -> Result<Vec<ConnectedDeviceItem>, String> {
        let mut list = vec![
            ConnectedDeviceItem {
                serial: "mock-poco-x6-pro".to_string(),
                state: DeviceAuthState::Ready,
                raw_state: "device".to_string(),
                transport: ConnectionTransport::Mock,
                model_hint: Some("POCO X6 Pro 5G".to_string()),
                device_codename: Some("duchamp".to_string()),
                product_hint: Some("duchamp_global".to_string()),
                transport_id: Some("mock-1".to_string()),
                is_mock: true,
            },
            ConnectedDeviceItem {
                serial: "mock-galaxy-a54".to_string(),
                state: DeviceAuthState::Ready,
                raw_state: "device".to_string(),
                transport: ConnectionTransport::Mock,
                model_hint: Some("Samsung Galaxy A54 5G".to_string()),
                device_codename: Some("a54x".to_string()),
                product_hint: Some("a54xnsxx".to_string()),
                transport_id: Some("mock-2".to_string()),
                is_mock: true,
            },
            ConnectedDeviceItem {
                serial: "mock-moto-g54-lowram".to_string(),
                state: DeviceAuthState::Ready,
                raw_state: "device".to_string(),
                transport: ConnectionTransport::Mock,
                model_hint: Some("Moto G54 5G (64 GB Budget)".to_string()),
                device_codename: Some("cancunf".to_string()),
                product_hint: Some("cancunf_g".to_string()),
                transport_id: Some("mock-3".to_string()),
                is_mock: true,
            },
            ConnectedDeviceItem {
                serial: "mock-redmi-note12".to_string(),
                state: if self.state.redmi_authorized {
                    DeviceAuthState::Ready
                } else {
                    DeviceAuthState::Unauthorized
                },
                raw_state: if self.state.redmi_authorized {
                    "device".to_string()
                } else {
                    "unauthorized".to_string()
                },
                transport: ConnectionTransport::Mock,
                model_hint: Some("Redmi Note 12".to_string()),
                device_codename: Some("tapas".to_string()),
                product_hint: Some("tapas_global".to_string()),
                transport_id: Some("mock-4".to_string()),
                is_mock: true,
            },
        ];

        if self.state.wireless_connected {
            list.push(ConnectedDeviceItem {
                serial: "192.168.1.48:41553".to_string(),
                state: DeviceAuthState::Ready,
                raw_state: "device".to_string(),
                transport: ConnectionTransport::Wireless,
                model_hint: Some("Realme 12 Pro+ 5G (Sim Wi-Fi)".to_string()),
                device_codename: Some("RMX3840".to_string()),
                product_hint: Some("RMX3840".to_string()),
                transport_id: Some("mock-wifi".to_string()),
                is_mock: true,
            });
        }

        Ok(list)
    }

    async fn discover_mdns(&self) -> Result<Vec<MdnsServiceItem>, String> {
        Ok(vec![
            MdnsServiceItem {
                instance_name: "adb-RMX3840-sim".to_string(),
                service_type: "_adb-tls-pairing._tcp.".to_string(),
                address: "192.168.1.48:37829".to_string(),
                kind: MdnsServiceKind::Pairing,
            },
            MdnsServiceItem {
                instance_name: "adb-RMX3840-sim".to_string(),
                service_type: "_adb-tls-connect._tcp.".to_string(),
                address: "192.168.1.48:41553".to_string(),
                kind: MdnsServiceKind::Connect,
            },
        ])
    }

    async fn get_telemetry(&self, serial: &str) -> Result<DeviceTelemetry, String> {
        let base = match serial {
            "mock-poco-x6-pro" => Ok(DeviceTelemetry {
                serial: serial.to_string(),
                transport: ConnectionTransport::Mock,
                is_mock: true,
                manufacturer: "Xiaomi".to_string(),
                brand: "POCO".to_string(),
                model: "2311DRK48G".to_string(),
                marketing_name: "POCO X6 Pro 5G".to_string(),
                device_codename: "duchamp".to_string(),
                android_version: "14".to_string(),
                sdk_int: 34,
                security_patch: "2026-11-01".to_string(),
                build_display: "UP1A.230905.011 / OS1.0.14.0.UNLMIXM".to_string(),
                cpu_abi: "arm64-v8a".to_string(),
                oem_profile: OemProfileInfo {
                    catalog_key: "xiaomi".to_string(),
                    skin_name: "Xiaomi HyperOS".to_string(),
                    skin_version: Some("OS1.0.14.0.UNLMIXM".to_string()),
                    critical_packages_note: "Protects com.miui.securitycenter and com.xiaomi.finddevice to prevent HyperOS/MIUI recovery bootloops".to_string(),
                },
                storage: StorageStats {
                    total_bytes: 228 * GB,
                    used_bytes: 179 * GB,
                    free_bytes: 49 * GB,
                    used_percent: 78.5,
                    mount_point: "/data".to_string(),
                },
                memory: MemoryStats {
                    total_bytes: 7824 * MB,
                    available_bytes: 2740 * MB,
                    used_bytes: 5084 * MB,
                    used_percent: 65.0,
                },
                battery: BatteryStats {
                    level_percent: 82,
                    status_label: "Charging".to_string(),
                    temperature_celsius: Some(33.4),
                },
            }),
            "mock-galaxy-a54" => Ok(DeviceTelemetry {
                serial: serial.to_string(),
                transport: ConnectionTransport::Mock,
                is_mock: true,
                manufacturer: "samsung".to_string(),
                brand: "samsung".to_string(),
                model: "SM-A546E".to_string(),
                marketing_name: "Samsung Galaxy A54 5G".to_string(),
                device_codename: "a54x".to_string(),
                android_version: "14".to_string(),
                sdk_int: 34,
                security_patch: "2026-10-01".to_string(),
                build_display: "UP1A.231005.007.A546EXXU9CXJ1".to_string(),
                cpu_abi: "arm64-v8a".to_string(),
                oem_profile: OemProfileInfo {
                    catalog_key: "samsung".to_string(),
                    skin_name: "Samsung One UI".to_string(),
                    skin_version: Some("6.1".to_string()),
                    critical_packages_note: "Protects Knox core, SystemUI, and Samsung dialer/IMS packages required by One UI".to_string(),
                },
                storage: StorageStats {
                    total_bytes: 112 * GB,
                    used_bytes: 96 * GB,
                    free_bytes: 16 * GB,
                    used_percent: 85.7,
                    mount_point: "/data".to_string(),
                },
                memory: MemoryStats {
                    total_bytes: 7680 * MB,
                    available_bytes: 1980 * MB,
                    used_bytes: 5700 * MB,
                    used_percent: 74.2,
                },
                battery: BatteryStats {
                    level_percent: 64,
                    status_label: "Discharging".to_string(),
                    temperature_celsius: Some(31.8),
                },
            }),
            "mock-moto-g54-lowram" => Ok(DeviceTelemetry {
                serial: serial.to_string(),
                transport: ConnectionTransport::Mock,
                is_mock: true,
                manufacturer: "motorola".to_string(),
                brand: "motorola".to_string(),
                model: "moto g54 5G".to_string(),
                marketing_name: "Motorola Moto G54 5G".to_string(),
                device_codename: "cancunf".to_string(),
                android_version: "14".to_string(),
                sdk_int: 34,
                security_patch: "2026-09-05".to_string(),
                build_display: "U1TDS34.94-12-7".to_string(),
                cpu_abi: "arm64-v8a".to_string(),
                oem_profile: OemProfileInfo {
                    catalog_key: "aosp".to_string(),
                    skin_name: "MyUX (Near-AOSP Android)".to_string(),
                    skin_version: Some("14".to_string()),
                    critical_packages_note: "Protects core AOSP telephony, PackageInstaller, and SystemUI services".to_string(),
                },
                storage: StorageStats {
                    total_bytes: 53 * GB,
                    used_bytes: 49 * GB,
                    free_bytes: 4 * GB,
                    used_percent: 92.4,
                    mount_point: "/data".to_string(),
                },
                memory: MemoryStats {
                    total_bytes: 3840 * MB,
                    available_bytes: 540 * MB,
                    used_bytes: 3300 * MB,
                    used_percent: 85.9,
                },
                battery: BatteryStats {
                    level_percent: 41,
                    status_label: "Charging".to_string(),
                    temperature_celsius: Some(35.2),
                },
            }),
            "mock-redmi-note12" => {
                if !self.state.redmi_authorized {
                    return Err("Device is unauthorized. Simulate tapping 'Allow USB debugging' first.".to_string());
                }
                Ok(DeviceTelemetry {
                    serial: serial.to_string(),
                    transport: ConnectionTransport::Mock,
                    is_mock: true,
                    manufacturer: "Xiaomi".to_string(),
                    brand: "Redmi".to_string(),
                    model: "23021RAA2Y".to_string(),
                    marketing_name: "Redmi Note 12".to_string(),
                    device_codename: "tapas".to_string(),
                    android_version: "14".to_string(),
                    sdk_int: 34,
                    security_patch: "2026-08-01".to_string(),
                    build_display: "UKQ1.230917.001 / OS1.0.8.0.UMTMIXM".to_string(),
                    cpu_abi: "arm64-v8a".to_string(),
                    oem_profile: OemProfileInfo {
                        catalog_key: "xiaomi".to_string(),
                        skin_name: "Xiaomi HyperOS".to_string(),
                        skin_version: Some("OS1.0.8.0.UMTMIXM".to_string()),
                        critical_packages_note: "Protects com.miui.securitycenter and com.xiaomi.finddevice to prevent HyperOS/MIUI recovery bootloops".to_string(),
                    },
                    storage: StorageStats {
                        total_bytes: 110 * GB,
                        used_bytes: 94 * GB,
                        free_bytes: 16 * GB,
                        used_percent: 85.4,
                        mount_point: "/data".to_string(),
                    },
                    memory: MemoryStats {
                        total_bytes: 5760 * MB,
                        available_bytes: 1210 * MB,
                        used_bytes: 4550 * MB,
                        used_percent: 79.0,
                    },
                    battery: BatteryStats {
                        level_percent: 73,
                        status_label: "Charging".to_string(),
                        temperature_celsius: Some(32.0),
                    },
                })
            }
            "192.168.1.48:41553" => Ok(DeviceTelemetry {
                serial: serial.to_string(),
                transport: ConnectionTransport::Wireless,
                is_mock: true,
                manufacturer: "realme".to_string(),
                brand: "realme".to_string(),
                model: "RMX3840".to_string(),
                marketing_name: "Realme 12 Pro+ 5G".to_string(),
                device_codename: "RMX3840".to_string(),
                android_version: "14".to_string(),
                sdk_int: 34,
                security_patch: "2026-11-05".to_string(),
                build_display: "RMX3840_14.0.0.805(EX01)".to_string(),
                cpu_abi: "arm64-v8a".to_string(),
                oem_profile: OemProfileInfo {
                    catalog_key: "oplus".to_string(),
                    skin_name: "Realme UI".to_string(),
                    skin_version: Some("5.0 (ColorOS 14)".to_string()),
                    critical_packages_note: "Protects Oplus core framework, Athena guardrails, and permission controller services".to_string(),
                },
                storage: StorageStats {
                    total_bytes: 232 * GB,
                    used_bytes: 164 * GB,
                    free_bytes: 68 * GB,
                    used_percent: 70.7,
                    mount_point: "/data".to_string(),
                },
                memory: MemoryStats {
                    total_bytes: 11776 * MB,
                    available_bytes: 4920 * MB,
                    used_bytes: 6856 * MB,
                    used_percent: 58.2,
                },
                battery: BatteryStats {
                    level_percent: 91,
                    status_label: "Discharging".to_string(),
                    temperature_celsius: Some(30.1),
                },
            }),
            _ => Err(format!("Unknown mock device serial '{serial}'")),
        }?;

        Ok(self.adjust_telemetry(base))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn updates_mock_storage_and_ram_telemetry_after_cleanup() {
        let mut state = MockRuntimeState {
            enabled: true,
            ..Default::default()
        };
        let before = MockDeviceProvider::new(state.clone())
            .get_telemetry("mock-moto-g54-lowram")
            .await
            .unwrap();
        assert_eq!(before.storage.used_bytes, 49 * GB);

        state.record_deleted_path(
            "mock-moto-g54-lowram",
            "/storage/emulated/0/DCIM/Camera/VID_2026_0135_Stage_4K60.mp4",
            20 * GB,
        );
        state.record_trim_caches("mock-moto-g54-lowram", 2 * GB);
        state.record_debloat("mock-moto-g54-lowram", "com.facebook.services");

        let after = MockDeviceProvider::new(state)
            .get_telemetry("mock-moto-g54-lowram")
            .await
            .unwrap();
        assert_eq!(after.storage.used_bytes, 27 * GB);
        assert_eq!(after.storage.free_bytes, 26 * GB);
        assert!(after.storage.used_percent < before.storage.used_percent);
        assert!(after.memory.available_bytes > before.memory.available_bytes);
    }
}
