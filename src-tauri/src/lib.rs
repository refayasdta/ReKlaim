pub mod adb;
pub mod providers;

use std::path::PathBuf;
use std::sync::{
    atomic::{AtomicBool, Ordering},
    Arc, Mutex,
};
use tauri::{AppHandle, Emitter, Manager, State};

use crate::adb::actions::{
    execute_plan_on_android, execute_plan_on_mock, is_protected_package,
    is_safe_sdcard_delete_path, is_valid_package_name, presets_for_catalog, BloatPresetItem,
    ExecutePlanReport, ExecutePlanRequest, SecurityOverview, StorageChecklistItem,
};
use crate::adb::bloatware::{
    load_all_catalogs, mock_device_package_sets, query_real_device_package_sets,
    restore_mock_packages, restore_real_packages, scan_mock_device_bloatware,
    scan_real_device_bloatware, BloatwareScanResult, RestorePackagesReport, RestorePackagesRequest,
};
use crate::adb::gallery::{
    fetch_real_gallery_thumbnail, fetch_real_gallery_thumbnails_batch,
    mock_device_gallery_with_state, mock_gallery_thumbnail_for_path, scan_real_device_gallery,
    BatchThumbnailRequestItem, BatchThumbnailResponseItem, GalleryMediaItem,
};
use crate::adb::profiles::{
    append_action_history, clear_action_history, compute_profile_diff, delete_saved_profile,
    load_action_history, load_saved_profiles, record_restored_in_history, upsert_saved_profile,
    ActionHistoryEntry, DiffProfileRequest, ProfileDiffReport, SaveProfileRequest,
    SavedCleanupProfile,
};
use crate::adb::storage::{
    mock_storage_stages, scan_mock_storage_streaming, scan_real_storage_streaming,
    STORAGE_SCAN_PROGRESS_EVENT,
};
use crate::adb::connection::{
    connect_wireless_device, disconnect_wireless_device, pair_wireless_device, ConnectedDeviceItem,
    MdnsServiceItem, WirelessActionResult,
};
use crate::adb::provision::{
    check_adb_status, download_and_provision_adb, provisioned_adb_path, AdbProvisionStatus,
    PROVISION_PROGRESS_EVENT,
};
use crate::adb::runner::AdbRunner;
use crate::adb::security::{
    hash_real_device_apk, lookup_sha256_reputation, mock_hash_device_apk,
    mock_security_overview_for_serial, scan_real_security_auditor, ApkHashResult,
    HashLookupRequest, HashReputationResult,
};
use crate::adb::telemetry::DeviceTelemetry;
use crate::providers::android::AndroidAdbProvider;
use crate::providers::mock::{MockDeviceProvider, MockRuntimeState};
use crate::providers::DeviceProvider;

pub struct AppState {
    pub provision_lock: tokio::sync::Mutex<()>,
    pub mock: Mutex<MockRuntimeState>,
    pub active_storage_cancel: Mutex<Arc<AtomicBool>>,
}

impl Default for AppState {
    fn default() -> Self {
        Self {
            provision_lock: tokio::sync::Mutex::new(()),
            mock: Mutex::new(MockRuntimeState::default()),
            active_storage_cancel: Mutex::new(Arc::new(AtomicBool::new(false))),
        }
    }
}

fn resolve_app_data_dir(app: &AppHandle) -> Result<PathBuf, String> {
    app.path()
        .app_local_data_dir()
        .map_err(|e| format!("Could not resolve local app data folder: {e}"))
}

fn get_ready_runner(app: &AppHandle) -> Result<AdbRunner, String> {
    let dir = resolve_app_data_dir(app)?;
    let adb_path = provisioned_adb_path(&dir);
    if !adb_path.is_file() {
        return Err(
            "Official ADB runtime is not installed yet. Click 'install official adb' inside the connect card first."
                .to_string(),
        );
    }
    Ok(AdbRunner::new(adb_path))
}

fn is_mock_serial(serial: &str, mock_enabled: bool) -> bool {
    mock_enabled && (serial.starts_with("mock-") || serial == "192.168.1.48:41553")
}

#[tauri::command]
async fn get_adb_status(app: AppHandle) -> Result<AdbProvisionStatus, String> {
    let dir = resolve_app_data_dir(&app)?;
    Ok(check_adb_status(&dir).await)
}

#[tauri::command]
async fn provision_adb(
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<AdbProvisionStatus, String> {
    let _guard = state.provision_lock.lock().await;
    let dir = resolve_app_data_dir(&app)?;
    let app_handle = app.clone();
    download_and_provision_adb(&dir, move |evt| {
        let _ = app_handle.emit(PROVISION_PROGRESS_EVENT, evt);
    })
    .await
}

#[tauri::command]
fn get_mock_mode(state: State<'_, AppState>) -> Result<bool, String> {
    let guard = state
        .mock
        .lock()
        .map_err(|_| "Mock state lock poisoned".to_string())?;
    Ok(guard.enabled)
}

#[tauri::command]
fn set_mock_mode(
    enabled: bool,
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<bool, String> {
    let mut guard = state
        .mock
        .lock()
        .map_err(|_| "Mock state lock poisoned".to_string())?;
    guard.enabled = enabled;
    if enabled {
        if let Ok(dir) = resolve_app_data_dir(&app) {
            let history = load_action_history(&dir);
            guard.hydrate_from_history(&history);
        }
    } else {
        guard.reset_session();
    }
    Ok(guard.enabled)
}

#[tauri::command]
fn authorize_mock_device(serial: String, state: State<'_, AppState>) -> Result<(), String> {
    let mut guard = state
        .mock
        .lock()
        .map_err(|_| "Mock state lock poisoned".to_string())?;
    if serial == "mock-redmi-note12" {
        guard.redmi_authorized = true;
        Ok(())
    } else {
        Err(format!(
            "Mock device '{serial}' does not require authorization simulation"
        ))
    }
}

#[tauri::command]
async fn list_devices(
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<Vec<ConnectedDeviceItem>, String> {
    let mock_snapshot = {
        let guard = state
            .mock
            .lock()
            .map_err(|_| "Mock state lock poisoned".to_string())?;
        guard.clone()
    };

    let mut all_devices = Vec::new();

    if let Ok(runner) = get_ready_runner(&app) {
        let android = AndroidAdbProvider::new(runner);
        if let Ok(real_devices) = android.list_devices().await {
            all_devices.extend(real_devices);
        }
    }

    if mock_snapshot.enabled {
        let mock_provider = MockDeviceProvider::new(mock_snapshot);
        let mock_devices = mock_provider.list_devices().await?;
        all_devices.extend(mock_devices);
    }

    Ok(all_devices)
}

#[tauri::command]
async fn discover_wireless_services(
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<Vec<MdnsServiceItem>, String> {
    let mock_snapshot = {
        let guard = state
            .mock
            .lock()
            .map_err(|_| "Mock state lock poisoned".to_string())?;
        guard.clone()
    };

    let mut services = Vec::new();
    if let Ok(runner) = get_ready_runner(&app) {
        let android = AndroidAdbProvider::new(runner);
        if let Ok(real_services) = android.discover_mdns().await {
            services.extend(real_services);
        }
    }

    if mock_snapshot.enabled {
        let mock_provider = MockDeviceProvider::new(mock_snapshot);
        if let Ok(mock_services) = mock_provider.discover_mdns().await {
            services.extend(mock_services);
        }
    }

    Ok(services)
}

#[tauri::command]
async fn pair_wireless(
    address: String,
    pairing_code: String,
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<WirelessActionResult, String> {
    {
        let mut guard = state
            .mock
            .lock()
            .map_err(|_| "Mock state lock poisoned".to_string())?;
        if guard.enabled && address.trim() == "192.168.1.48:37829" {
            let clean_code = pairing_code.trim();
            if clean_code.len() == 6 && clean_code.chars().all(|c| c.is_ascii_digit()) {
                guard.wireless_paired = true;
                return Ok(WirelessActionResult {
                    success: true,
                    address: "192.168.1.48:37829".to_string(),
                    message: "Successfully paired to 192.168.1.48:37829 (Simulated Realme 12 Pro+)"
                        .to_string(),
                });
            } else {
                return Err(
                    "Enter any 6-digit code to pair the simulated wireless phone".to_string(),
                );
            }
        }
    }

    let runner = get_ready_runner(&app)?;
    pair_wireless_device(&runner, &address, &pairing_code).await
}

#[tauri::command]
async fn connect_wireless(
    address: String,
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<WirelessActionResult, String> {
    {
        let mut guard = state
            .mock
            .lock()
            .map_err(|_| "Mock state lock poisoned".to_string())?;
        if guard.enabled && address.trim() == "192.168.1.48:41553" {
            guard.wireless_connected = true;
            return Ok(WirelessActionResult {
                success: true,
                address: "192.168.1.48:41553".to_string(),
                message: "connected to 192.168.1.48:41553 (Simulated Realme 12 Pro+)".to_string(),
            });
        }
    }

    let runner = get_ready_runner(&app)?;
    connect_wireless_device(&runner, &address).await
}

#[tauri::command]
async fn disconnect_wireless(
    address: String,
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<WirelessActionResult, String> {
    {
        let mut guard = state
            .mock
            .lock()
            .map_err(|_| "Mock state lock poisoned".to_string())?;
        if guard.enabled && address.trim() == "192.168.1.48:41553" {
            guard.wireless_connected = false;
            return Ok(WirelessActionResult {
                success: true,
                address: "192.168.1.48:41553".to_string(),
                message: "disconnected 192.168.1.48:41553".to_string(),
            });
        }
    }

    let runner = get_ready_runner(&app)?;
    disconnect_wireless_device(&runner, &address).await
}

#[tauri::command]
async fn get_device_telemetry(
    serial: String,
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<DeviceTelemetry, String> {
    let mock_snapshot = {
        let guard = state
            .mock
            .lock()
            .map_err(|_| "Mock state lock poisoned".to_string())?;
        guard.clone()
    };

    if is_mock_serial(&serial, mock_snapshot.enabled) {
        let mock_provider = MockDeviceProvider::new(mock_snapshot);
        return mock_provider.get_telemetry(&serial).await;
    }

    let runner = get_ready_runner(&app)?;
    let android = AndroidAdbProvider::new(runner);
    android.get_telemetry(&serial).await
}

#[tauri::command]
fn get_oem_bloat_presets(catalog_key: String) -> Vec<BloatPresetItem> {
    presets_for_catalog(&catalog_key)
}

#[tauri::command]
async fn scan_device_bloatware(
    serial: String,
    catalog_key: Option<String>,
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<BloatwareScanResult, String> {
    let app_dir = resolve_app_data_dir(&app).ok();
    let mock_snapshot = {
        let guard = state
            .mock
            .lock()
            .map_err(|_| "Mock state lock poisoned".to_string())?;
        guard.clone()
    };

    if is_mock_serial(&serial, mock_snapshot.enabled) {
        return Ok(scan_mock_device_bloatware(
            &serial,
            catalog_key.as_deref(),
            &mock_snapshot,
            app_dir.as_deref(),
        ));
    }

    let runner = get_ready_runner(&app)?;
    let active_oem = catalog_key.unwrap_or_else(|| "aosp".to_string());
    scan_real_device_bloatware(&runner, app_dir.as_deref(), &serial, &active_oem).await
}

#[tauri::command]
async fn restore_bloatware_packages(
    request: RestorePackagesRequest,
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<RestorePackagesReport, String> {
    let report = {
        let mut maybe_mock_report = None;
        {
            let mut guard = state
                .mock
                .lock()
                .map_err(|_| "Mock state lock poisoned".to_string())?;
            if is_mock_serial(&request.serial, guard.enabled) {
                maybe_mock_report = Some(restore_mock_packages(&mut guard, &request));
            }
        }
        if let Some(r) = maybe_mock_report {
            r
        } else {
            let runner = get_ready_runner(&app)?;
            restore_real_packages(&runner, &request).await?
        }
    };

    if let Ok(dir) = resolve_app_data_dir(&app) {
        let restored: Vec<String> = report
            .results
            .iter()
            .filter(|r| r.success)
            .map(|r| r.package_name.clone())
            .collect();
        let _ = record_restored_in_history(&dir, &request.serial, &restored);
    }

    Ok(report)
}

#[tauri::command]
fn cancel_storage_scan(state: State<'_, AppState>) -> Result<(), String> {
    let guard = state
        .active_storage_cancel
        .lock()
        .map_err(|_| "Storage cancel lock poisoned".to_string())?;
    guard.store(true, Ordering::Relaxed);
    Ok(())
}

#[tauri::command]
async fn scan_storage_checklist(
    serial: String,
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<Vec<StorageChecklistItem>, String> {
    let cancel_flag = {
        let mut guard = state
            .active_storage_cancel
            .lock()
            .map_err(|_| "Storage cancel lock poisoned".to_string())?;
        // Signal any older overlapping scan to stop before starting this fresh scan
        guard.store(true, Ordering::Relaxed);
        let fresh = Arc::new(AtomicBool::new(false));
        *guard = fresh.clone();
        fresh
    };

    let mock_snapshot = {
        let guard = state
            .mock
            .lock()
            .map_err(|_| "Mock state lock poisoned".to_string())?;
        guard.clone()
    };

    if is_mock_serial(&serial, mock_snapshot.enabled) {
        let app_handle = app.clone();
        return scan_mock_storage_streaming(&serial, &mock_snapshot, &cancel_flag, move |evt| {
            let _ = app_handle.emit(STORAGE_SCAN_PROGRESS_EVENT, evt);
        })
        .await;
    }

    let runner = get_ready_runner(&app)?;
    let app_handle = app.clone();
    scan_real_storage_streaming(&runner, &serial, &cancel_flag, move |evt| {
        let _ = app_handle.emit(STORAGE_SCAN_PROGRESS_EVENT, evt);
    })
    .await
}

#[tauri::command]
async fn scan_security_overview(
    serial: String,
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<SecurityOverview, String> {
    let mock_snapshot = {
        let guard = state
            .mock
            .lock()
            .map_err(|_| "Mock state lock poisoned".to_string())?;
        guard.clone()
    };

    if is_mock_serial(&serial, mock_snapshot.enabled) {
        return Ok(mock_security_overview_for_serial(&serial, &mock_snapshot));
    }

    let runner = get_ready_runner(&app)?;
    scan_real_security_auditor(&runner, &serial).await
}

#[tauri::command]
async fn hash_device_apk(
    serial: String,
    package_name: String,
    apk_path: Option<String>,
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<ApkHashResult, String> {
    let mock_enabled = state
        .mock
        .lock()
        .map_err(|_| "Mock state lock poisoned".to_string())?
        .enabled;

    if is_mock_serial(&serial, mock_enabled) {
        tokio::time::sleep(std::time::Duration::from_millis(85)).await;
        return mock_hash_device_apk(&package_name);
    }

    let runner = get_ready_runner(&app)?;
    hash_real_device_apk(&runner, &serial, &package_name, apk_path.as_deref()).await
}

#[tauri::command]
async fn lookup_apk_hash_reputation(
    request: HashLookupRequest,
) -> Result<HashReputationResult, String> {
    lookup_sha256_reputation(&request).await
}

fn persist_execution_history(
    app: &AppHandle,
    request: &ExecutePlanRequest,
    report: &ExecutePlanReport,
    is_mock: bool,
) {
    if report.total_requested == 0 {
        return;
    }
    let Ok(dir) = resolve_app_data_dir(app) else {
        return;
    };

    let removed_packages: Vec<String> = report
        .steps
        .iter()
        .filter(|s| s.success)
        .filter_map(|s| s.label.strip_prefix("Debloat ").map(|p| p.trim().to_string()))
        .collect();

    let private_dns_enabled = report
        .steps
        .iter()
        .any(|s| s.success && s.label == "Configure system-wide Private DNS");

    let caches_trimmed = report
        .steps
        .iter()
        .any(|s| s.success && s.label == "Trim system & app caches");

    let deleted_files_count = report
        .steps
        .iter()
        .filter(|s| s.success && s.label.starts_with("Clean "))
        .count();

    let reclaimed_bytes = if deleted_files_count > 0 || caches_trimmed {
        request.estimated_reclaimed_bytes.unwrap_or(0)
    } else {
        0
    };

    let entry = ActionHistoryEntry {
        id: String::new(),
        timestamp_epoch: 0,
        device_serial: request.serial.clone(),
        device_name: request
            .device_name
            .clone()
            .unwrap_or_else(|| request.serial.clone()),
        oem_catalog: request
            .oem_catalog
            .clone()
            .unwrap_or_else(|| "aosp".to_string()),
        is_mock,
        removed_packages,
        restored_packages: Vec::new(),
        private_dns_enabled,
        caches_trimmed,
        deleted_files_count,
        reclaimed_bytes,
        total_requested: report.total_requested,
        succeeded_count: report.succeeded_count,
        steps: report.steps.clone(),
    };

    let _ = append_action_history(&dir, entry);
}

#[tauri::command]
async fn execute_dashboard_plan(
    request: ExecutePlanRequest,
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<ExecutePlanReport, String> {
    let mock_enabled = state
        .mock
        .lock()
        .map_err(|_| "Mock state lock poisoned".to_string())?
        .enabled;

    if is_mock_serial(&request.serial, mock_enabled) {
        let report = execute_plan_on_mock(&request).await;
        if let Ok(mut guard) = state.mock.lock() {
            let mut size_by_path = std::collections::HashMap::new();
            for (_label, _pct, stage_items) in mock_storage_stages(&request.serial, &guard) {
                for item in stage_items {
                    if item.action_kind == "delete_path" {
                        size_by_path.insert(item.path, item.size_bytes);
                    }
                }
            }
            for gal in mock_device_gallery_with_state(&request.serial, &guard) {
                size_by_path.insert(gal.path, gal.size_bytes);
            }

            for pkg in &request.debloat_packages {
                if is_valid_package_name(pkg) && !is_protected_package(pkg) {
                    guard.record_debloat(&request.serial, pkg);
                }
            }
            if request.trim_system_caches {
                guard.record_trim_caches(&request.serial, 1420 * 1024 * 1024);
            }
            for path in &request.delete_storage_paths {
                if is_safe_sdcard_delete_path(path) {
                    let bytes = size_by_path.get(path.trim()).copied().unwrap_or(0);
                    guard.record_deleted_path(&request.serial, path, bytes);
                }
            }
        }
        persist_execution_history(&app, &request, &report, true);
        return Ok(report);
    }

    let runner = get_ready_runner(&app)?;
    let report = execute_plan_on_android(&runner, &request).await?;
    persist_execution_history(&app, &request, &report, false);
    Ok(report)
}

#[tauri::command]
fn list_saved_profiles(app: AppHandle) -> Result<Vec<SavedCleanupProfile>, String> {
    let dir = resolve_app_data_dir(&app)?;
    Ok(load_saved_profiles(&dir))
}

#[tauri::command]
fn save_cleanup_profile(
    request: SaveProfileRequest,
    app: AppHandle,
) -> Result<SavedCleanupProfile, String> {
    let dir = resolve_app_data_dir(&app)?;
    upsert_saved_profile(&dir, request)
}

#[tauri::command]
fn delete_cleanup_profile(
    profile_id: String,
    app: AppHandle,
) -> Result<Vec<SavedCleanupProfile>, String> {
    let dir = resolve_app_data_dir(&app)?;
    delete_saved_profile(&dir, &profile_id)
}

#[tauri::command]
async fn diff_cleanup_profile(
    request: DiffProfileRequest,
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<ProfileDiffReport, String> {
    let app_dir = resolve_app_data_dir(&app).ok();
    let catalogs = load_all_catalogs(app_dir.as_deref());

    let mock_snapshot = {
        let guard = state
            .mock
            .lock()
            .map_err(|_| "Mock state lock poisoned".to_string())?;
        guard.clone()
    };

    if is_mock_serial(&request.serial, mock_snapshot.enabled) {
        let (_oem, installed, all_u, disabled) =
            mock_device_package_sets(&request.serial, &mock_snapshot);
        return Ok(compute_profile_diff(
            &request.profile_name,
            &request.debloat_packages,
            &installed,
            &all_u,
            &disabled,
            &catalogs,
        ));
    }

    let runner = get_ready_runner(&app)?;
    let (installed, all_u, disabled, _sys_u) =
        query_real_device_package_sets(&runner, &request.serial).await?;
    Ok(compute_profile_diff(
        &request.profile_name,
        &request.debloat_packages,
        &installed,
        &all_u,
        &disabled,
        &catalogs,
    ))
}

#[tauri::command]
fn list_action_history(app: AppHandle) -> Result<Vec<ActionHistoryEntry>, String> {
    let dir = resolve_app_data_dir(&app)?;
    Ok(load_action_history(&dir))
}

#[tauri::command]
fn clear_action_history_cmd(
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<(), String> {
    let dir = resolve_app_data_dir(&app)?;
    clear_action_history(&dir)?;
    if let Ok(mut guard) = state.mock.lock() {
        guard.removed_packages.clear();
        guard.restored_packages.clear();
    }
    Ok(())
}

#[tauri::command]
async fn scan_device_gallery(
    serial: String,
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<Vec<GalleryMediaItem>, String> {
    let mock_snapshot = {
        let guard = state
            .mock
            .lock()
            .map_err(|_| "Mock state lock poisoned".to_string())?;
        guard.clone()
    };

    if is_mock_serial(&serial, mock_snapshot.enabled) {
        return Ok(mock_device_gallery_with_state(&serial, &mock_snapshot));
    }

    let runner = get_ready_runner(&app)?;
    scan_real_device_gallery(&runner, &serial).await
}

#[tauri::command]
async fn get_gallery_thumbnail(
    serial: String,
    path: String,
    media_kind: String,
    media_id: Option<u64>,
    high_res: Option<bool>,
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<Option<String>, String> {
    let mock_enabled = state
        .mock
        .lock()
        .map_err(|_| "Mock state lock poisoned".to_string())?
        .enabled;

    if is_mock_serial(&serial, mock_enabled) {
        tokio::time::sleep(std::time::Duration::from_millis(18)).await;
        return Ok(mock_gallery_thumbnail_for_path(&path));
    }

    let runner = get_ready_runner(&app)?;
    let dir = resolve_app_data_dir(&app)?;
    let max_dim = if high_res.unwrap_or(false) { 960 } else { 340 };
    fetch_real_gallery_thumbnail(
        &runner,
        &dir,
        &serial,
        &path,
        &media_kind,
        media_id,
        max_dim,
    )
    .await
}

#[tauri::command]
async fn get_gallery_thumbnails_batch(
    serial: String,
    items: Vec<BatchThumbnailRequestItem>,
    high_res: Option<bool>,
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<Vec<BatchThumbnailResponseItem>, String> {
    let mock_enabled = state
        .mock
        .lock()
        .map_err(|_| "Mock state lock poisoned".to_string())?
        .enabled;

    if is_mock_serial(&serial, mock_enabled) {
        tokio::time::sleep(std::time::Duration::from_millis(24)).await;
        return Ok(items
            .into_iter()
            .map(|it| BatchThumbnailResponseItem {
                data_url: mock_gallery_thumbnail_for_path(&it.path),
                path: it.path,
            })
            .collect());
    }

    let runner = get_ready_runner(&app)?;
    let dir = resolve_app_data_dir(&app)?;
    let max_dim = if high_res.unwrap_or(false) { 960 } else { 340 };
    fetch_real_gallery_thumbnails_batch(&runner, &dir, &serial, &items, max_dim).await
}

#[tauri::command]
fn open_external_url(url: String) -> Result<(), String> {
    let trimmed = url.trim();
    if !trimmed.starts_with("https://") {
        return Err("Only HTTPS external links are permitted".to_string());
    }

    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        std::process::Command::new("rundll32")
            .args(["url.dll,FileProtocolHandler", trimmed])
            .creation_flags(0x08000000)
            .spawn()
            .map_err(|e| format!("Failed to open browser: {e}"))?;
    }

    #[cfg(target_os = "macos")]
    {
        std::process::Command::new("open")
            .arg(trimmed)
            .spawn()
            .map_err(|e| format!("Failed to open browser: {e}"))?;
    }

    #[cfg(all(unix, not(target_os = "macos")))]
    {
        std::process::Command::new("xdg-open")
            .arg(trimmed)
            .spawn()
            .map_err(|e| format!("Failed to open browser: {e}"))?;
    }

    Ok(())
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .manage(AppState::default())
        .invoke_handler(tauri::generate_handler![
            get_adb_status,
            provision_adb,
            get_mock_mode,
            set_mock_mode,
            authorize_mock_device,
            list_devices,
            discover_wireless_services,
            pair_wireless,
            connect_wireless,
            disconnect_wireless,
            get_device_telemetry,
            get_oem_bloat_presets,
            scan_device_bloatware,
            restore_bloatware_packages,
            scan_storage_checklist,
            cancel_storage_scan,
            scan_security_overview,
            hash_device_apk,
            lookup_apk_hash_reputation,
            execute_dashboard_plan,
            list_saved_profiles,
            save_cleanup_profile,
            delete_cleanup_profile,
            diff_cleanup_profile,
            list_action_history,
            clear_action_history_cmd,
            scan_device_gallery,
            get_gallery_thumbnail,
            get_gallery_thumbnails_batch,
            open_external_url,
        ])
        .run(tauri::generate_context!())
        .expect("error while running ReKlaim Tauri application");
}
