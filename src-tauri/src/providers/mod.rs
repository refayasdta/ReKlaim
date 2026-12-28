pub mod android;
pub mod mock;

use crate::adb::connection::{ConnectedDeviceItem, MdnsServiceItem};
use crate::adb::telemetry::DeviceTelemetry;

/// Core abstraction allowing Android ADB, Mock-Device Dev Mode, and future
/// device diagnostic providers to share a uniform contract.
#[allow(async_fn_in_trait)]
pub trait DeviceProvider {
    async fn list_devices(&self) -> Result<Vec<ConnectedDeviceItem>, String>;
    async fn discover_mdns(&self) -> Result<Vec<MdnsServiceItem>, String>;
    async fn get_telemetry(&self, serial: &str) -> Result<DeviceTelemetry, String>;
}
