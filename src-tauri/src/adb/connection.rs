use serde::{Deserialize, Serialize};
use std::time::Duration;

use crate::adb::runner::AdbRunner;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ConnectionTransport {
    Usb,
    Wireless,
    Mock,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DeviceAuthState {
    Ready,
    Unauthorized,
    Offline,
    Unknown,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ConnectedDeviceItem {
    pub serial: String,
    pub state: DeviceAuthState,
    pub raw_state: String,
    pub transport: ConnectionTransport,
    pub model_hint: Option<String>,
    pub device_codename: Option<String>,
    pub product_hint: Option<String>,
    pub transport_id: Option<String>,
    pub is_mock: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MdnsServiceKind {
    Pairing,
    Connect,
    Other,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MdnsServiceItem {
    pub instance_name: String,
    pub service_type: String,
    pub address: String,
    pub kind: MdnsServiceKind,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WirelessActionResult {
    pub success: bool,
    pub address: String,
    pub message: String,
}

pub fn parse_adb_devices(output: &str) -> Vec<ConnectedDeviceItem> {
    let mut devices = Vec::new();

    for line in output.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty()
            || trimmed.starts_with("List of devices attached")
            || trimmed.starts_with('*')
        {
            continue;
        }

        let mut parts = trimmed.split_whitespace();
        let Some(serial) = parts.next() else {
            continue;
        };
        let Some(raw_state) = parts.next() else {
            continue;
        };

        let state = match raw_state {
            "device" => DeviceAuthState::Ready,
            "unauthorized" | "authorizing" => DeviceAuthState::Unauthorized,
            "offline" => DeviceAuthState::Offline,
            _ => DeviceAuthState::Unknown,
        };

        let transport = if serial.contains(':') || serial.contains("_adb-tls-") {
            ConnectionTransport::Wireless
        } else {
            ConnectionTransport::Usb
        };

        let mut model_hint = None;
        let mut device_codename = None;
        let mut product_hint = None;
        let mut transport_id = None;

        for token in parts {
            if let Some((k, v)) = token.split_once(':') {
                match k {
                    "model" => model_hint = Some(v.replace('_', " ")),
                    "device" => device_codename = Some(v.to_string()),
                    "product" => product_hint = Some(v.to_string()),
                    "transport_id" => transport_id = Some(v.to_string()),
                    _ => {}
                }
            }
        }

        devices.push(ConnectedDeviceItem {
            serial: serial.to_string(),
            state,
            raw_state: raw_state.to_string(),
            transport,
            model_hint,
            device_codename,
            product_hint,
            transport_id,
            is_mock: false,
        });
    }

    devices
}

pub fn parse_mdns_services(output: &str) -> Vec<MdnsServiceItem> {
    let mut services = Vec::new();

    for line in output.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty()
            || trimmed.starts_with("List of discovered mdns services")
            || trimmed.starts_with('*')
        {
            continue;
        }

        let parts: Vec<&str> = trimmed.split_whitespace().collect();
        if parts.len() < 3 {
            continue;
        }

        let instance_name = parts[0].to_string();
        let service_type = parts[1].to_string();
        let address = parts[2].to_string();

        let kind = if service_type.contains("_adb-tls-pairing") {
            MdnsServiceKind::Pairing
        } else if service_type.contains("_adb-tls-connect") || service_type.contains("_adb._tcp") {
            MdnsServiceKind::Connect
        } else {
            MdnsServiceKind::Other
        };

        services.push(MdnsServiceItem {
            instance_name,
            service_type,
            address,
            kind,
        });
    }

    services
}

pub fn validate_endpoint(address: &str) -> Result<String, String> {
    let cleaned = address.trim();
    if cleaned.is_empty() {
        return Err("Enter an IP address and port (for example 192.168.1.42:37829)".to_string());
    }
    let Some((host, port_str)) = cleaned.rsplit_once(':') else {
        return Err("Include both IP address and port separated by ':' (for example 192.168.1.42:37829)".to_string());
    };
    if host.trim().is_empty()
        || host
            .chars()
            .any(|c| !(c.is_ascii_alphanumeric() || c == '.' || c == '-' || c == ':' || c == '[' || c == ']'))
    {
        return Err("Invalid host or IP address format".to_string());
    }
    let port: u16 = port_str
        .parse()
        .map_err(|_| "Port must be a valid number between 1 and 65535".to_string())?;
    if port == 0 {
        return Err("Port cannot be 0".to_string());
    }
    Ok(format!("{}:{}", host.trim(), port))
}

pub async fn list_adb_devices(runner: &AdbRunner) -> Result<Vec<ConnectedDeviceItem>, String> {
    let out = runner
        .run(&["devices", "-l"], Duration::from_secs(8))
        .await?;
    if out.exit_code != 0 {
        return Err(format!("Failed to list ADB devices: {}", out.combined()));
    }
    Ok(parse_adb_devices(&out.stdout))
}

pub async fn discover_mdns_services(runner: &AdbRunner) -> Result<Vec<MdnsServiceItem>, String> {
    // Ensure server is running before querying mDNS
    let _ = runner.run(&["start-server"], Duration::from_secs(8)).await;
    let out = runner
        .run(&["mdns", "services"], Duration::from_secs(6))
        .await?;
    if out.exit_code != 0 {
        // Older systems without mDNS backend return non-zero; return empty gracefully or surface error
        return Ok(Vec::new());
    }
    Ok(parse_mdns_services(&out.stdout))
}

pub async fn pair_wireless_device(
    runner: &AdbRunner,
    address: &str,
    pairing_code: &str,
) -> Result<WirelessActionResult, String> {
    let endpoint = validate_endpoint(address)?;
    let code = pairing_code.trim();
    if code.len() < 4 || !code.chars().all(|c| c.is_ascii_digit()) {
        return Err("Enter the 6-digit numeric pairing code shown on your phone".to_string());
    }

    let out = runner
        .run(&["pair", &endpoint, code], Duration::from_secs(15))
        .await?;
    let combined = out.combined();
    let lower = combined.to_lowercase();
    let success = out.exit_code == 0 && lower.contains("successfully paired");

    Ok(WirelessActionResult {
        success,
        address: endpoint,
        message: if combined.is_empty() {
            if success {
                "Device paired over Wireless Debugging".to_string()
            } else {
                "Pairing failed without output from ADB".to_string()
            }
        } else {
            combined
        },
    })
}

pub async fn connect_wireless_device(
    runner: &AdbRunner,
    address: &str,
) -> Result<WirelessActionResult, String> {
    let endpoint = validate_endpoint(address)?;
    let out = runner
        .run(&["connect", &endpoint], Duration::from_secs(12))
        .await?;
    let combined = out.combined();
    let lower = combined.to_lowercase();
    let success = (lower.contains("connected to") || lower.contains("already connected to"))
        && !lower.contains("cannot connect")
        && !lower.contains("failed to connect");

    Ok(WirelessActionResult {
        success,
        address: endpoint,
        message: if combined.is_empty() {
            "No response from wireless ADB endpoint".to_string()
        } else {
            combined
        },
    })
}

pub async fn disconnect_wireless_device(
    runner: &AdbRunner,
    address: &str,
) -> Result<WirelessActionResult, String> {
    let endpoint = validate_endpoint(address)?;
    let out = runner
        .run(&["disconnect", &endpoint], Duration::from_secs(8))
        .await?;
    let combined = out.combined();
    Ok(WirelessActionResult {
        success: out.exit_code == 0,
        address: endpoint,
        message: if combined.is_empty() {
            "Disconnected wireless session".to_string()
        } else {
            combined
        },
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_mixed_usb_and_wireless_devices() {
        let sample = "\
List of devices attached
* daemon not running; starting now at tcp:5037
* daemon started successfully
8A2X1049F              device product:duchamp_global model:2311DRK48G device:duchamp transport_id:2
192.168.1.42:39411     device product:a54xnsxx model:SM_A546E device:a54x transport_id:5
99211FFAZ00123         unauthorized usb:1-2 transport_id:3
192.168.1.88:41222     offline transport_id:6
";
        let list = parse_adb_devices(sample);
        assert_eq!(list.len(), 4);

        assert_eq!(list[0].serial, "8A2X1049F");
        assert_eq!(list[0].state, DeviceAuthState::Ready);
        assert_eq!(list[0].transport, ConnectionTransport::Usb);
        assert_eq!(list[0].model_hint.as_deref(), Some("2311DRK48G"));
        assert_eq!(list[0].device_codename.as_deref(), Some("duchamp"));

        assert_eq!(list[1].serial, "192.168.1.42:39411");
        assert_eq!(list[1].state, DeviceAuthState::Ready);
        assert_eq!(list[1].transport, ConnectionTransport::Wireless);
        assert_eq!(list[1].model_hint.as_deref(), Some("SM A546E"));

        assert_eq!(list[2].state, DeviceAuthState::Unauthorized);
        assert_eq!(list[3].state, DeviceAuthState::Offline);
    }

    #[test]
    fn parses_mdns_pairing_and_connect_services() {
        let sample = "\
List of discovered mdns services
adb-R5CW31abc-xyz\t_adb-tls-pairing._tcp.\t192.168.1.42:37829
adb-R5CW31abc-xyz\t_adb-tls-connect._tcp.\t192.168.1.42:41553
";
        let services = parse_mdns_services(sample);
        assert_eq!(services.len(), 2);
        assert_eq!(services[0].kind, MdnsServiceKind::Pairing);
        assert_eq!(services[0].address, "192.168.1.42:37829");
        assert_eq!(services[1].kind, MdnsServiceKind::Connect);
        assert_eq!(services[1].address, "192.168.1.42:41553");
    }

    #[test]
    fn validates_wireless_endpoints() {
        assert_eq!(
            validate_endpoint(" 192.168.1.42:37829 ").unwrap(),
            "192.168.1.42:37829"
        );
        assert!(validate_endpoint("192.168.1.42").is_err());
        assert!(validate_endpoint("192.168.1.42:99999").is_err());
        assert!(validate_endpoint("192.168.1.42;rm -rf:5555").is_err());
    }
}
