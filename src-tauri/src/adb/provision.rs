use futures_util::StreamExt;
use serde::{Deserialize, Serialize};
use sha1::Sha1;
use sha2::{Digest, Sha256};
use std::fs;
use std::io::{Cursor, Read, Write};
use std::path::{Path, PathBuf};

use crate::adb::runner::AdbRunner;

const GOOGLE_REPO_MANIFEST_URL: &str =
    "https://dl.google.com/android/repository/repository2-4.xml";
const GOOGLE_REPO_BASE_URL: &str = "https://dl.google.com/android/repository";

pub const PROVISION_PROGRESS_EVENT: &str = "adb://provision-progress";

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProvisionProgressEvent {
    pub stage: String,
    pub percent: u8,
    pub message: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProvisionReceipt {
    pub revision: String,
    pub archive_name: String,
    pub archive_sha256: String,
    pub manifest_checksum_type: String,
    pub manifest_checksum: String,
    pub binary_sha256: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AdbProvisionStatus {
    pub ready: bool,
    pub source: String,
    pub adb_path: Option<String>,
    pub version: Option<String>,
    pub revision: Option<String>,
    pub archive_sha256: Option<String>,
    pub binary_sha256: Option<String>,
    pub verified_checksum: bool,
    pub install_dir: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ManifestArchiveInfo {
    pub revision: String,
    pub archive_url: String,
    pub expected_size: u64,
    pub checksum_type: String,
    pub expected_checksum: String,
}

pub fn current_host_os_tag() -> &'static str {
    if cfg!(target_os = "windows") {
        "windows"
    } else if cfg!(target_os = "macos") {
        "macosx"
    } else {
        "linux"
    }
}

pub fn adb_executable_name() -> &'static str {
    if cfg!(target_os = "windows") {
        "adb.exe"
    } else {
        "adb"
    }
}

pub fn provisioned_adb_path(app_data_dir: &Path) -> PathBuf {
    app_data_dir
        .join("platform-tools")
        .join(adb_executable_name())
}

fn receipt_path(app_data_dir: &Path) -> PathBuf {
    app_data_dir.join("adb-provision-receipt.json")
}

/// Pinned official Google SHA-256 digest for deterministic cryptographic verification
pub fn pinned_sha256_for_archive(archive_name: &str) -> Option<&'static str> {
    match archive_name {
        "platform-tools_r37.0.3-win.zip" => {
            Some("89d108360a3bf2924d3bea837239edaccc22fd6ff5befd3787c4348a9fe4f09d")
        }
        _ => None,
    }
}

fn extract_xml_tag<'a>(block: &'a str, tag: &str) -> Option<&'a str> {
    let open = format!("<{tag}>");
    let close = format!("</{tag}>");
    let start = block.find(&open)? + open.len();
    let end = block[start..].find(&close)? + start;
    Some(block[start..end].trim())
}

pub fn parse_platform_tools_manifest(
    xml: &str,
    host_os: &str,
) -> Result<ManifestArchiveInfo, String> {
    let marker = "<remotePackage path=\"platform-tools\">";
    let end_marker = "</remotePackage>";
    let mut search_from = 0;

    while let Some(rel_idx) = xml[search_from..].find(marker) {
        let start_idx = search_from + rel_idx;
        let Some(rel_end) = xml[start_idx..].find(end_marker) else {
            break;
        };
        let end_idx = start_idx + rel_end + end_marker.len();
        let pkg_block = &xml[start_idx..end_idx];
        search_from = end_idx;

        // Only select stable channel-0
        if !pkg_block.contains("ref=\"channel-0\"") {
            continue;
        }

        let rev_block = extract_xml_tag(pkg_block, "revision")
            .ok_or_else(|| "Missing <revision> in Google SDK manifest".to_string())?;
        let major = extract_xml_tag(rev_block, "major").unwrap_or("0");
        let minor = extract_xml_tag(rev_block, "minor").unwrap_or("0");
        let micro = extract_xml_tag(rev_block, "micro").unwrap_or("0");
        let revision = format!("{major}.{minor}.{micro}");

        let mut arch_from = 0;
        let arch_open = "<archive>";
        let arch_close = "</archive>";
        while let Some(a_rel) = pkg_block[arch_from..].find(arch_open) {
            let a_start = arch_from + a_rel;
            let Some(a_end_rel) = pkg_block[a_start..].find(arch_close) else {
                break;
            };
            let a_end = a_start + a_end_rel + arch_close.len();
            let arch_block = &pkg_block[a_start..a_end];
            arch_from = a_end;

            let Some(os_val) = extract_xml_tag(arch_block, "host-os") else {
                continue;
            };
            if os_val != host_os {
                continue;
            }

            let size_str = extract_xml_tag(arch_block, "size")
                .ok_or_else(|| "Missing <size> in Google SDK archive entry".to_string())?;
            let expected_size: u64 = size_str
                .parse()
                .map_err(|_| format!("Invalid archive size in manifest: {size_str}"))?;

            let archive_url = extract_xml_tag(arch_block, "url")
                .ok_or_else(|| "Missing <url> in Google SDK archive entry".to_string())?
                .to_string();

            // Parse <checksum type="sha1">...</checksum> or <checksum type="sha-256">...</checksum>
            let cs_start = arch_block
                .find("<checksum")
                .ok_or_else(|| "Missing <checksum> tag in Google SDK manifest".to_string())?;
            let cs_tag_end = arch_block[cs_start..]
                .find('>')
                .ok_or_else(|| "Malformed <checksum> tag".to_string())?
                + cs_start;
            let cs_header = &arch_block[cs_start..=cs_tag_end];
            let checksum_type = if let Some(t_idx) = cs_header.find("type=\"") {
                let after = &cs_header[t_idx + 6..];
                let q_end = after.find('"').unwrap_or(after.len());
                after[..q_end].to_lowercase()
            } else {
                "sha1".to_string()
            };

            let cs_val_end = arch_block[cs_tag_end + 1..]
                .find("</checksum>")
                .ok_or_else(|| "Missing </checksum> closing tag".to_string())?
                + cs_tag_end
                + 1;
            let expected_checksum = arch_block[cs_tag_end + 1..cs_val_end]
                .trim()
                .to_lowercase();

            return Ok(ManifestArchiveInfo {
                revision,
                archive_url,
                expected_size,
                checksum_type,
                expected_checksum,
            });
        }
    }

    Err(format!(
        "Could not find stable platform-tools package for host OS '{host_os}' in Google repository manifest"
    ))
}

pub fn compute_file_sha256(path: &Path) -> Result<String, String> {
    let mut file = fs::File::open(path)
        .map_err(|e| format!("Failed to open {} for hashing: {e}", path.display()))?;
    let mut hasher = Sha256::new();
    let mut buf = [0u8; 32 * 1024];
    loop {
        let n = file
            .read(&mut buf)
            .map_err(|e| format!("Failed while reading {}: {e}", path.display()))?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }
    Ok(hex::encode(hasher.finalize()))
}

pub async fn check_adb_status(app_data_dir: &Path) -> AdbProvisionStatus {
    let install_dir = app_data_dir.join("platform-tools");
    let adb_path = provisioned_adb_path(app_data_dir);
    let receipt_file = receipt_path(app_data_dir);

    if adb_path.is_file() {
        let receipt: Option<ProvisionReceipt> = fs::read_to_string(&receipt_file)
            .ok()
            .and_then(|raw| serde_json::from_str(&raw).ok());

        let on_disk_sha256 = compute_file_sha256(&adb_path).ok();
        let verified_checksum = match (&receipt, &on_disk_sha256) {
            (Some(r), Some(actual)) => r.binary_sha256.eq_ignore_ascii_case(actual),
            _ => false,
        };

        let runner = AdbRunner::new(&adb_path);
        if let Ok(ver_line) = runner.version().await {
            return AdbProvisionStatus {
                ready: true,
                source: "provisioned".to_string(),
                adb_path: Some(adb_path.to_string_lossy().to_string()),
                version: Some(ver_line),
                revision: receipt.as_ref().map(|r| r.revision.clone()),
                archive_sha256: receipt.as_ref().map(|r| r.archive_sha256.clone()),
                binary_sha256: on_disk_sha256,
                verified_checksum,
                install_dir: install_dir.to_string_lossy().to_string(),
            };
        }
    }

    AdbProvisionStatus {
        ready: false,
        source: "not_installed".to_string(),
        adb_path: None,
        version: None,
        revision: None,
        archive_sha256: None,
        binary_sha256: None,
        verified_checksum: false,
        install_dir: install_dir.to_string_lossy().to_string(),
    }
}

pub async fn download_and_provision_adb<F>(
    app_data_dir: &Path,
    mut on_progress: F,
) -> Result<AdbProvisionStatus, String>
where
    F: FnMut(ProvisionProgressEvent),
{
    fs::create_dir_all(app_data_dir)
        .map_err(|e| format!("Failed to create app data directory: {e}"))?;

    on_progress(ProvisionProgressEvent {
        stage: "manifest".to_string(),
        percent: 5,
        message: "Fetching official Google Android SDK manifest".to_string(),
    });

    let client = reqwest::Client::builder()
        .user_agent("ReKlaim-Desktop/0.1.0")
        .build()
        .map_err(|e| format!("Failed to initialize HTTPS client: {e}"))?;

    let manifest_xml = client
        .get(GOOGLE_REPO_MANIFEST_URL)
        .send()
        .await
        .map_err(|e| format!("Failed to fetch Google SDK manifest: {e}"))?
        .error_for_status()
        .map_err(|e| format!("Google SDK manifest returned error status: {e}"))?
        .text()
        .await
        .map_err(|e| format!("Failed to decode Google SDK manifest: {e}"))?;

    let host_os = current_host_os_tag();
    let manifest = parse_platform_tools_manifest(&manifest_xml, host_os)?;

    let download_url = if manifest.archive_url.starts_with("http://")
        || manifest.archive_url.starts_with("https://")
    {
        manifest.archive_url.clone()
    } else {
        format!("{GOOGLE_REPO_BASE_URL}/{}", manifest.archive_url)
    };

    on_progress(ProvisionProgressEvent {
        stage: "download".to_string(),
        percent: 12,
        message: format!(
            "Downloading official Platform-Tools r{} ({:.1} MB)",
            manifest.revision,
            (manifest.expected_size as f64) / (1024.0 * 1024.0)
        ),
    });

    let resp = client
        .get(&download_url)
        .send()
        .await
        .map_err(|e| format!("Failed to start platform-tools download: {e}"))?
        .error_for_status()
        .map_err(|e| format!("Platform-tools download returned HTTP error: {e}"))?;

    let total_len = resp.content_length().unwrap_or(manifest.expected_size);
    let mut archive_bytes = Vec::with_capacity(total_len as usize);
    let mut sha256_hasher = Sha256::new();
    let mut sha1_hasher = Sha1::new();

    let mut stream = resp.bytes_stream();
    let mut downloaded: u64 = 0;
    let mut last_reported_pct: u8 = 12;

    while let Some(chunk_res) = stream.next().await {
        let chunk =
            chunk_res.map_err(|e| format!("Network interruption while downloading ADB: {e}"))?;
        downloaded += chunk.len() as u64;
        sha256_hasher.update(&chunk);
        sha1_hasher.update(&chunk);
        archive_bytes.extend_from_slice(&chunk);

        if total_len > 0 {
            let ratio = (downloaded as f64 / total_len as f64).clamp(0.0, 1.0);
            let pct = 12 + (ratio * 63.0) as u8; // 12% -> 75%
            if pct >= last_reported_pct + 4 || downloaded == total_len {
                last_reported_pct = pct;
                on_progress(ProvisionProgressEvent {
                    stage: "download".to_string(),
                    percent: pct,
                    message: format!(
                        "Downloading Platform-Tools r{} ({:.1} / {:.1} MB)",
                        manifest.revision,
                        (downloaded as f64) / (1024.0 * 1024.0),
                        (total_len as f64) / (1024.0 * 1024.0)
                    ),
                });
            }
        }
    }

    on_progress(ProvisionProgressEvent {
        stage: "verify".to_string(),
        percent: 80,
        message: "Verifying archive size, Google manifest digest, and SHA-256 checksum".to_string(),
    });

    if (archive_bytes.len() as u64) != manifest.expected_size {
        return Err(format!(
            "Downloaded archive size mismatch: expected {} bytes, got {} bytes",
            manifest.expected_size,
            archive_bytes.len()
        ));
    }

    let computed_sha256 = hex::encode(sha256_hasher.finalize());
    let computed_sha1 = hex::encode(sha1_hasher.finalize());

    match manifest.checksum_type.as_str() {
        "sha-256" | "sha256" => {
            if computed_sha256 != manifest.expected_checksum {
                return Err(format!(
                    "SHA-256 checksum verification failed: expected {}, got {}",
                    manifest.expected_checksum, computed_sha256
                ));
            }
        }
        "sha1" | "sha-1" => {
            if computed_sha1 != manifest.expected_checksum {
                return Err(format!(
                    "Google manifest checksum verification failed: expected {}, got {}",
                    manifest.expected_checksum, computed_sha1
                ));
            }
        }
        other => {
            return Err(format!("Unsupported manifest checksum algorithm: {other}"));
        }
    }

    if let Some(pinned_sha256) = pinned_sha256_for_archive(&manifest.archive_url) {
        if !computed_sha256.eq_ignore_ascii_case(pinned_sha256) {
            return Err(format!(
                "Pinned SHA-256 verification failed for {}: expected {}, got {}",
                manifest.archive_url, pinned_sha256, computed_sha256
            ));
        }
    }

    on_progress(ProvisionProgressEvent {
        stage: "extract".to_string(),
        percent: 88,
        message: "Extracting verified ADB runtime into local sandbox".to_string(),
    });

    extract_platform_tools_zip(&archive_bytes, app_data_dir)?;

    let adb_path = provisioned_adb_path(app_data_dir);
    if !adb_path.is_file() {
        return Err(format!(
            "Extraction completed, but ADB binary was not found at {}",
            adb_path.display()
        ));
    }

    let binary_sha256 = compute_file_sha256(&adb_path)?;

    let receipt = ProvisionReceipt {
        revision: manifest.revision.clone(),
        archive_name: manifest.archive_url.clone(),
        archive_sha256: computed_sha256,
        manifest_checksum_type: manifest.checksum_type,
        manifest_checksum: manifest.expected_checksum,
        binary_sha256,
    };

    let receipt_json = serde_json::to_string_pretty(&receipt)
        .map_err(|e| format!("Failed to serialize provision receipt: {e}"))?;
    fs::write(receipt_path(app_data_dir), receipt_json)
        .map_err(|e| format!("Failed to write provision receipt: {e}"))?;

    on_progress(ProvisionProgressEvent {
        stage: "complete".to_string(),
        percent: 100,
        message: format!("Official ADB r{} verified and ready", manifest.revision),
    });

    let status = check_adb_status(app_data_dir).await;
    if !status.ready {
        return Err("ADB binary extracted, but version self-check failed".to_string());
    }
    Ok(status)
}

fn extract_platform_tools_zip(archive_bytes: &[u8], dest_root: &Path) -> Result<(), String> {
    let target_pt_dir = dest_root.join("platform-tools");
    if target_pt_dir.exists() {
        // Attempt graceful removal of old runtime files
        let _ = fs::remove_dir_all(&target_pt_dir);
    }

    let reader = Cursor::new(archive_bytes);
    let mut zip =
        zip::ZipArchive::new(reader).map_err(|e| format!("Invalid platform-tools zip: {e}"))?;

    for idx in 0..zip.len() {
        let mut entry = zip
            .by_index(idx)
            .map_err(|e| format!("Failed reading zip entry #{idx}: {e}"))?;

        let Some(rel_path) = entry.enclosed_name().map(|p| p.to_path_buf()) else {
            continue;
        };

        // Only extract files under `platform-tools/`
        if !rel_path.starts_with("platform-tools") {
            continue;
        }

        let out_path = dest_root.join(&rel_path);
        if entry.is_dir() {
            fs::create_dir_all(&out_path)
                .map_err(|e| format!("Failed creating dir {}: {e}", out_path.display()))?;
        } else {
            if let Some(parent) = out_path.parent() {
                fs::create_dir_all(parent)
                    .map_err(|e| format!("Failed creating parent dir {}: {e}", parent.display()))?;
            }
            let mut out_file = fs::File::create(&out_path)
                .map_err(|e| format!("Failed creating file {}: {e}", out_path.display()))?;
            std::io::copy(&mut entry, &mut out_file)
                .map_err(|e| format!("Failed extracting {}: {e}", out_path.display()))?;
            out_file
                .flush()
                .map_err(|e| format!("Failed flushing {}: {e}", out_path.display()))?;

            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                if out_path
                    .file_name()
                    .and_then(|n| n.to_str())
                    .map(|n| n == "adb" || n == "fastboot")
                    .unwrap_or(false)
                {
                    let _ = fs::set_permissions(&out_path, fs::Permissions::from_mode(0o755));
                }
            }
        }
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_google_repository_manifest_for_windows_and_linux() {
        let sample_xml = r#"
<sdk:sdk-repository>
  <remotePackage path="platform-tools">
    <revision>
      <major>37</major>
      <minor>0</minor>
      <micro>3</micro>
    </revision>
    <channelRef ref="channel-0"/>
    <archives>
      <archive>
        <complete>
          <size>9571024</size>
          <checksum type="sha1">e1579b288a7ae4e9bc28dedec6a154d78b3c04ed</checksum>
          <url>platform-tools_r37.0.3-linux.zip</url>
        </complete>
        <host-os>linux</host-os>
      </archive>
      <archive>
        <complete>
          <size>8188601</size>
          <checksum type="sha1">7fea85bc18d0480bc81d3603952d666f49496e5a</checksum>
          <url>platform-tools_r37.0.3-win.zip</url>
        </complete>
        <host-os>windows</host-os>
      </archive>
    </archives>
  </remotePackage>
</sdk:sdk-repository>
"#;

        let win = parse_platform_tools_manifest(sample_xml, "windows").unwrap();
        assert_eq!(win.revision, "37.0.3");
        assert_eq!(win.expected_size, 8188601);
        assert_eq!(win.checksum_type, "sha1");
        assert_eq!(
            win.expected_checksum,
            "7fea85bc18d0480bc81d3603952d666f49496e5a"
        );
        assert_eq!(win.archive_url, "platform-tools_r37.0.3-win.zip");
        assert_eq!(
            pinned_sha256_for_archive(&win.archive_url),
            Some("89d108360a3bf2924d3bea837239edaccc22fd6ff5befd3787c4348a9fe4f09d")
        );

        let linux = parse_platform_tools_manifest(sample_xml, "linux").unwrap();
        assert_eq!(linux.expected_size, 9571024);
        assert_eq!(linux.archive_url, "platform-tools_r37.0.3-linux.zip");
    }
}
