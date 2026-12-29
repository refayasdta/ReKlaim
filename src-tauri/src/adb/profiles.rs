use serde::{de::DeserializeOwned, Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use crate::adb::actions::{is_protected_package, is_valid_package_name, ExecutionStepLog};
use crate::adb::bloatware::{BloatSafetyTier, CatalogFile, CatalogPackageEntry};

const SAVED_PROFILES_FILE: &str = "saved-profiles.json";
const ACTION_HISTORY_FILE: &str = "action-history.json";
const MAX_HISTORY_ENTRIES: usize = 100;

fn now_epoch_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

fn read_json_or_default<T: DeserializeOwned + Default>(path: &Path) -> T {
    if !path.is_file() {
        return T::default();
    }
    fs::read_to_string(path)
        .ok()
        .and_then(|raw| serde_json::from_str::<T>(&raw).ok())
        .unwrap_or_default()
}

fn write_json_atomic<T: Serialize>(path: &Path, data: &T) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)
            .map_err(|e| format!("Failed to create app data folder ({}): {e}", parent.display()))?;
    }
    let serialized = serde_json::to_string_pretty(data)
        .map_err(|e| format!("Failed to serialize JSON: {e}"))?;

    let tmp_path: PathBuf = path.with_extension("json.tmp");
    fs::write(&tmp_path, serialized.as_bytes())
        .map_err(|e| format!("Failed writing temporary state file: {e}"))?;
    fs::rename(&tmp_path, path).map_err(|e| {
        let _ = fs::remove_file(&tmp_path);
        format!("Failed committing state file ({}): {e}", path.display())
    })
}

// ==================== PERSISTENT SAVED CLEANUP PROFILES ====================

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SavedCleanupProfile {
    pub id: String,
    pub name: String,
    pub created_epoch: u64,
    pub updated_epoch: u64,
    pub oem_catalog: String,
    pub device_model_hint: Option<String>,
    pub debloat_packages: Vec<String>,
    pub enable_private_dns: bool,
    pub storage_item_ids: Vec<String>,
    pub include_security_audit: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SaveProfileRequest {
    pub id: Option<String>,
    pub name: String,
    pub oem_catalog: String,
    pub device_model_hint: Option<String>,
    pub debloat_packages: Vec<String>,
    pub enable_private_dns: bool,
    pub storage_item_ids: Vec<String>,
    pub include_security_audit: bool,
}

pub fn load_saved_profiles(app_data_dir: &Path) -> Vec<SavedCleanupProfile> {
    let path = app_data_dir.join(SAVED_PROFILES_FILE);
    let mut profiles: Vec<SavedCleanupProfile> = read_json_or_default(&path);
    profiles.sort_by(|a, b| b.updated_epoch.cmp(&a.updated_epoch));
    profiles
}

pub fn upsert_saved_profile(
    app_data_dir: &Path,
    req: SaveProfileRequest,
) -> Result<SavedCleanupProfile, String> {
    let clean_name = req.name.trim();
    if clean_name.is_empty() {
        return Err("Profile name cannot be empty".to_string());
    }

    let mut clean_pkgs: Vec<String> = Vec::new();
    let mut seen = HashSet::new();
    for raw in &req.debloat_packages {
        let pkg = raw.trim();
        if is_valid_package_name(pkg) && !is_protected_package(pkg) && seen.insert(pkg.to_string()) {
            clean_pkgs.push(pkg.to_string());
        }
    }

    let path = app_data_dir.join(SAVED_PROFILES_FILE);
    let mut profiles = load_saved_profiles(app_data_dir);
    let now = now_epoch_secs();

    let existing_idx = req
        .id
        .as_deref()
        .and_then(|id| profiles.iter().position(|p| p.id == id))
        .or_else(|| {
            profiles
                .iter()
                .position(|p| p.name.eq_ignore_ascii_case(clean_name))
        });

    let saved = if let Some(idx) = existing_idx {
        let mut updated = profiles[idx].clone();
        updated.name = clean_name.to_string();
        updated.updated_epoch = now;
        updated.oem_catalog = req.oem_catalog;
        updated.device_model_hint = req.device_model_hint;
        updated.debloat_packages = clean_pkgs;
        updated.enable_private_dns = req.enable_private_dns;
        updated.storage_item_ids = req.storage_item_ids;
        updated.include_security_audit = req.include_security_audit;
        profiles[idx] = updated.clone();
        updated
    } else {
        let id = format!("prof-{now}-{}", profiles.len() + 1);
        let created = SavedCleanupProfile {
            id,
            name: clean_name.to_string(),
            created_epoch: now,
            updated_epoch: now,
            oem_catalog: req.oem_catalog,
            device_model_hint: req.device_model_hint,
            debloat_packages: clean_pkgs,
            enable_private_dns: req.enable_private_dns,
            storage_item_ids: req.storage_item_ids,
            include_security_audit: req.include_security_audit,
        };
        profiles.insert(0, created.clone());
        created
    };

    profiles.sort_by(|a, b| b.updated_epoch.cmp(&a.updated_epoch));
    write_json_atomic(&path, &profiles)?;
    Ok(saved)
}

pub fn delete_saved_profile(
    app_data_dir: &Path,
    profile_id: &str,
) -> Result<Vec<SavedCleanupProfile>, String> {
    let path = app_data_dir.join(SAVED_PROFILES_FILE);
    let mut profiles = load_saved_profiles(app_data_dir);
    profiles.retain(|p| p.id != profile_id.trim());
    write_json_atomic(&path, &profiles)?;
    Ok(profiles)
}

// ==================== OS-UPDATE PROFILE DIFF ENGINE ====================

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ProfileDiffStatus {
    /// Package is currently installed or disabled for user 0 (e.g. restored after an OEM OTA update).
    RestoredOrActive,
    /// Package is still uninstalled for `--user 0` on this phone — no action needed.
    AlreadyRemoved,
    /// Package is not present anywhere on this phone's partitions.
    NotOnDevice,
    /// Package is blocked by OEM bootloop guardrails (`Unsafe`).
    UnsafeBlocked,
}

impl ProfileDiffStatus {
    fn sort_rank(self) -> u8 {
        match self {
            Self::RestoredOrActive => 0,
            Self::AlreadyRemoved => 1,
            Self::NotOnDevice => 2,
            Self::UnsafeBlocked => 3,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProfilePackageDiffItem {
    pub package_name: String,
    pub label: String,
    pub description: String,
    pub safety_tier: String,
    pub status: ProfileDiffStatus,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProfileDiffReport {
    pub profile_name: String,
    pub total_profile_packages: usize,
    pub active_to_remove_packages: Vec<String>,
    pub already_removed_count: usize,
    pub not_on_device_count: usize,
    pub unsafe_blocked_count: usize,
    pub items: Vec<ProfilePackageDiffItem>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DiffProfileRequest {
    pub serial: String,
    pub profile_name: String,
    pub debloat_packages: Vec<String>,
}

pub fn compute_profile_diff(
    profile_name: &str,
    profile_packages: &[String],
    installed_set: &HashSet<String>,
    all_with_uninstalled_set: &HashSet<String>,
    disabled_set: &HashSet<String>,
    catalogs: &[CatalogFile],
) -> ProfileDiffReport {
    let mut catalog_lookup: HashMap<String, &CatalogPackageEntry> = HashMap::new();
    for cat in catalogs {
        for entry in &cat.packages {
            catalog_lookup
                .entry(entry.package_name.to_lowercase())
                .or_insert(entry);
        }
    }

    let installed_lower: HashMap<String, &str> = installed_set
        .iter()
        .map(|p| (p.to_lowercase(), p.as_str()))
        .collect();
    let disabled_lower: HashMap<String, &str> = disabled_set
        .iter()
        .map(|p| (p.to_lowercase(), p.as_str()))
        .collect();
    let all_u_lower: HashMap<String, &str> = all_with_uninstalled_set
        .iter()
        .map(|p| (p.to_lowercase(), p.as_str()))
        .collect();

    let mut seen = HashSet::new();
    let mut items = Vec::new();
    let mut active_to_remove_packages = Vec::new();
    let mut already_removed_count = 0usize;
    let mut not_on_device_count = 0usize;
    let mut unsafe_blocked_count = 0usize;

    for raw_pkg in profile_packages {
        let trimmed = raw_pkg.trim();
        if !is_valid_package_name(trimmed) {
            continue;
        }
        let lower = trimmed.to_lowercase();
        if !seen.insert(lower.clone()) {
            continue;
        }

        let catalog_entry = catalog_lookup.get(&lower).copied();
        let label = catalog_entry
            .map(|e| e.label.clone())
            .unwrap_or_else(|| trimmed.to_string());
        let description = catalog_entry
            .map(|e| e.description.clone())
            .unwrap_or_else(|| "Custom package from cleanup profile.".to_string());
        let safety_tier = if is_protected_package(trimmed) {
            BloatSafetyTier::Unsafe
        } else {
            catalog_entry
                .map(|e| e.safety_tier)
                .unwrap_or(BloatSafetyTier::Advanced)
        };

        // Preserve exact device casing if present on phone so ADB `pm uninstall` matches PackageManager
        let resolved_pkg = installed_lower
            .get(&lower)
            .or_else(|| disabled_lower.get(&lower))
            .or_else(|| all_u_lower.get(&lower))
            .copied()
            .unwrap_or(trimmed)
            .to_string();

        let status = if safety_tier == BloatSafetyTier::Unsafe {
            unsafe_blocked_count += 1;
            ProfileDiffStatus::UnsafeBlocked
        } else if installed_lower.contains_key(&lower) || disabled_lower.contains_key(&lower) {
            active_to_remove_packages.push(resolved_pkg.clone());
            ProfileDiffStatus::RestoredOrActive
        } else if all_u_lower.contains_key(&lower) {
            already_removed_count += 1;
            ProfileDiffStatus::AlreadyRemoved
        } else {
            not_on_device_count += 1;
            ProfileDiffStatus::NotOnDevice
        };

        items.push(ProfilePackageDiffItem {
            package_name: resolved_pkg,
            label,
            description,
            safety_tier: safety_tier.as_str().to_string(),
            status,
        });
    }

    items.sort_by(|a, b| {
        a.status
            .sort_rank()
            .cmp(&b.status.sort_rank())
            .then_with(|| a.label.to_lowercase().cmp(&b.label.to_lowercase()))
    });

    ProfileDiffReport {
        profile_name: profile_name.to_string(),
        total_profile_packages: items.len(),
        active_to_remove_packages,
        already_removed_count,
        not_on_device_count,
        unsafe_blocked_count,
        items,
    }
}

// ==================== PERSISTENT ACTION & UNDO HISTORY ====================

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ActionHistoryEntry {
    pub id: String,
    pub timestamp_epoch: u64,
    pub device_serial: String,
    pub device_name: String,
    pub oem_catalog: String,
    pub is_mock: bool,
    pub removed_packages: Vec<String>,
    pub restored_packages: Vec<String>,
    pub private_dns_enabled: bool,
    pub caches_trimmed: bool,
    pub deleted_files_count: usize,
    pub reclaimed_bytes: u64,
    pub total_requested: usize,
    pub succeeded_count: usize,
    pub steps: Vec<ExecutionStepLog>,
}

pub fn load_action_history(app_data_dir: &Path) -> Vec<ActionHistoryEntry> {
    let path = app_data_dir.join(ACTION_HISTORY_FILE);
    let mut entries: Vec<ActionHistoryEntry> = read_json_or_default(&path);
    entries.sort_by(|a, b| b.timestamp_epoch.cmp(&a.timestamp_epoch));
    entries
}

pub fn append_action_history(
    app_data_dir: &Path,
    mut entry: ActionHistoryEntry,
) -> Result<ActionHistoryEntry, String> {
    let path = app_data_dir.join(ACTION_HISTORY_FILE);
    let mut entries = load_action_history(app_data_dir);
    let now = if entry.timestamp_epoch > 0 {
        entry.timestamp_epoch
    } else {
        now_epoch_secs()
    };
    entry.timestamp_epoch = now;
    if entry.id.is_empty() {
        entry.id = format!("hist-{now}-{}", entries.len() + 1);
    }

    // If a package was re-removed in a newer session, clear any older `restored_packages` flag on previous entries for that device
    if !entry.removed_packages.is_empty() {
        let newly_removed: HashSet<&str> =
            entry.removed_packages.iter().map(|s| s.as_str()).collect();
        for prev in &mut entries {
            if prev.device_serial == entry.device_serial {
                prev.restored_packages
                    .retain(|p| !newly_removed.contains(p.as_str()));
            }
        }
    }

    entries.insert(0, entry.clone());
    entries.truncate(MAX_HISTORY_ENTRIES);
    write_json_atomic(&path, &entries)?;
    Ok(entry)
}

pub fn record_restored_in_history(
    app_data_dir: &Path,
    serial: &str,
    restored_pkgs: &[String],
) -> Result<Vec<ActionHistoryEntry>, String> {
    if restored_pkgs.is_empty() {
        return Ok(load_action_history(app_data_dir));
    }
    let path = app_data_dir.join(ACTION_HISTORY_FILE);
    let mut entries = load_action_history(app_data_dir);
    let restored_lower: HashSet<String> = restored_pkgs
        .iter()
        .map(|p| p.trim().to_lowercase())
        .collect();

    let mut modified = false;
    for entry in &mut entries {
        if entry.device_serial != serial {
            continue;
        }
        for removed in &entry.removed_packages {
            if restored_lower.contains(&removed.to_lowercase())
                && !entry
                    .restored_packages
                    .iter()
                    .any(|r| r.eq_ignore_ascii_case(removed))
            {
                entry.restored_packages.push(removed.clone());
                modified = true;
            }
        }
    }

    if modified {
        write_json_atomic(&path, &entries)?;
    }
    Ok(entries)
}

pub fn clear_action_history(app_data_dir: &Path) -> Result<(), String> {
    let path = app_data_dir.join(ACTION_HISTORY_FILE);
    if path.is_file() {
        fs::remove_file(&path)
            .map_err(|e| format!("Failed clearing action history file: {e}"))?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::adb::bloatware::load_all_catalogs;

    fn temp_test_dir(tag: &str) -> PathBuf {
        let mut dir = std::env::temp_dir();
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        dir.push(format!("reklaim-phase4-test-{tag}-{nanos}"));
        let _ = fs::create_dir_all(&dir);
        dir
    }

    #[test]
    fn persists_saved_profiles_and_filters_unsafe_packages() {
        let dir = temp_test_dir("profiles");
        let saved = upsert_saved_profile(
            &dir,
            SaveProfileRequest {
                id: None,
                name: "HyperOS Post-OTA Clean".to_string(),
                oem_catalog: "xiaomi".to_string(),
                device_model_hint: Some("POCO X6 Pro 5G".to_string()),
                debloat_packages: vec![
                    "com.miui.msa.global".to_string(),
                    "com.miui.analytics".to_string(),
                    "com.miui.securitycenter".to_string(), // Unsafe — must be stripped
                ],
                enable_private_dns: true,
                storage_item_ids: vec!["sys-trim-caches".to_string()],
                include_security_audit: true,
            },
        )
        .unwrap();

        assert_eq!(saved.debloat_packages.len(), 2);
        assert!(!saved
            .debloat_packages
            .contains(&"com.miui.securitycenter".to_string()));

        let reloaded = load_saved_profiles(&dir);
        assert_eq!(reloaded.len(), 1);
        assert_eq!(reloaded[0].name, "HyperOS Post-OTA Clean");

        let after_delete = delete_saved_profile(&dir, &saved.id).unwrap();
        assert!(after_delete.is_empty());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn diffs_profile_highlighting_only_os_restored_bloatware() {
        let catalogs = load_all_catalogs(None);

        // Simulate phone after an OS update restored `com.miui.msa.global`, while `com.miui.analytics` stayed removed
        let mut installed = HashSet::new();
        installed.insert("com.miui.msa.global".to_string());
        installed.insert("com.miui.securitycenter".to_string());

        let mut all_u = installed.clone();
        all_u.insert("com.miui.analytics".to_string()); // still uninstalled for user 0

        let disabled = HashSet::new();

        let profile_pkgs = vec![
            "com.miui.msa.global".to_string(),
            "com.miui.analytics".to_string(),
            "com.samsung.android.smax".to_string(),
            "com.miui.securitycenter".to_string(),
        ];

        let diff = compute_profile_diff(
            "My Xiaomi Profile",
            &profile_pkgs,
            &installed,
            &all_u,
            &disabled,
            &catalogs,
        );

        assert_eq!(diff.total_profile_packages, 4);
        assert_eq!(
            diff.active_to_remove_packages,
            vec!["com.miui.msa.global".to_string()]
        );
        assert_eq!(diff.already_removed_count, 1);
        assert_eq!(diff.not_on_device_count, 1);
        assert_eq!(diff.unsafe_blocked_count, 1);
    }

    #[test]
    fn persists_action_history_and_tracks_package_undo_across_reloads() {
        let dir = temp_test_dir("history");
        let created = append_action_history(
            &dir,
            ActionHistoryEntry {
                id: String::new(),
                timestamp_epoch: 1_798_520_000,
                device_serial: "mock-poco-x6-pro".to_string(),
                device_name: "POCO X6 Pro 5G".to_string(),
                oem_catalog: "xiaomi".to_string(),
                is_mock: true,
                removed_packages: vec![
                    "com.miui.msa.global".to_string(),
                    "com.miui.analytics".to_string(),
                ],
                restored_packages: Vec::new(),
                private_dns_enabled: true,
                caches_trimmed: true,
                deleted_files_count: 2,
                reclaimed_bytes: 1024 * 1024 * 450,
                total_requested: 5,
                succeeded_count: 5,
                steps: Vec::new(),
            },
        )
        .unwrap();

        assert!(!created.id.is_empty());

        let after_undo = record_restored_in_history(
            &dir,
            "mock-poco-x6-pro",
            &["com.miui.msa.global".to_string()],
        )
        .unwrap();

        assert_eq!(after_undo.len(), 1);
        assert_eq!(
            after_undo[0].restored_packages,
            vec!["com.miui.msa.global".to_string()]
        );

        clear_action_history(&dir).unwrap();
        assert!(load_action_history(&dir).is_empty());
        let _ = fs::remove_dir_all(&dir);
    }
}
