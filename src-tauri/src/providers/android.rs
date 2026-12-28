use crate::adb::connection::{
    discover_mdns_services, list_adb_devices, ConnectedDeviceItem, ConnectionTransport,
    DeviceAuthState, MdnsServiceItem,
};
use crate::adb::runner::AdbRunner;
use crate::adb::telemetry::{fetch_device_telemetry, DeviceTelemetry};
use crate::providers::DeviceProvider;

pub struct AndroidAdbProvider {
    runner: AdbRunner,
}

impl AndroidAdbProvider {
    pub fn new(runner: AdbRunner) -> Self {
        Self { runner }
    }
}

impl DeviceProvider for AndroidAdbProvider {
    async fn list_devices(&self) -> Result<Vec<ConnectedDeviceItem>, String> {
        list_adb_devices(&self.runner).await
    }

    async fn discover_mdns(&self) -> Result<Vec<MdnsServiceItem>, String> {
        discover_mdns_services(&self.runner).await
    }

    async fn get_telemetry(&self, serial: &str) -> Result<DeviceTelemetry, String> {
        let devices = list_adb_devices(&self.runner).await?;
        let found = devices
            .into_iter()
            .find(|d| d.serial == serial)
            .ok_or_else(|| format!("Device '{serial}' is no longer connected"))?;

        match found.state {
            DeviceAuthState::Unauthorized => {
                return Err(
                    "Device is unauthorized. Unlock your phone and tap 'Allow' on the USB/Wireless debugging prompt."
                        .to_string(),
                );
            }
            DeviceAuthState::Offline => {
                return Err(
                    "Device is offline. Reconnect the cable or toggle USB/Wireless Debugging off and back on."
                        .to_string(),
                );
            }
            DeviceAuthState::Unknown => {
                return Err(format!(
                    "Device is not ready (current state: {})",
                    found.raw_state
                ));
            }
            DeviceAuthState::Ready => {}
        }

        let transport: ConnectionTransport = found.transport;
        fetch_device_telemetry(&self.runner, serial, transport).await
    }
}
