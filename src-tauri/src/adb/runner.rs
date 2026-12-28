use std::path::{Path, PathBuf};
use std::time::Duration;
use tokio::process::Command;

#[cfg(target_os = "windows")]
const CREATE_NO_WINDOW: u32 = 0x08000000;

#[derive(Debug, Clone)]
pub struct AdbOutput {
    pub exit_code: i32,
    pub stdout: String,
    pub stderr: String,
}

impl AdbOutput {
    pub fn combined(&self) -> String {
        let out = self.stdout.trim();
        let err = self.stderr.trim();
        match (out.is_empty(), err.is_empty()) {
            (false, true) => out.to_string(),
            (true, false) => err.to_string(),
            (false, false) => format!("{out}\n{err}"),
            (true, true) => String::new(),
        }
    }
}

#[derive(Debug, Clone)]
pub struct AdbRunner {
    adb_path: PathBuf,
}

impl AdbRunner {
    pub fn new(adb_path: impl AsRef<Path>) -> Self {
        Self {
            adb_path: adb_path.as_ref().to_path_buf(),
        }
    }

    pub fn adb_path(&self) -> &Path {
        &self.adb_path
    }

    pub async fn run(&self, args: &[&str], timeout: Duration) -> Result<AdbOutput, String> {
        let mut cmd = Command::new(&self.adb_path);
        cmd.args(args);
        cmd.kill_on_drop(true);

        #[cfg(target_os = "windows")]
        cmd.creation_flags(CREATE_NO_WINDOW);

        let output = tokio::time::timeout(timeout, cmd.output())
            .await
            .map_err(|_| {
                format!(
                    "ADB command timed out after {}s: adb {}",
                    timeout.as_secs(),
                    args.join(" ")
                )
            })?
            .map_err(|e| format!("Failed to execute ADB ({}): {e}", self.adb_path.display()))?;

        Ok(AdbOutput {
            exit_code: output.status.code().unwrap_or(-1),
            stdout: String::from_utf8_lossy(&output.stdout).to_string(),
            stderr: String::from_utf8_lossy(&output.stderr).to_string(),
        })
    }

    pub async fn run_for_device(
        &self,
        serial: &str,
        args: &[&str],
        timeout: Duration,
    ) -> Result<AdbOutput, String> {
        if serial.trim().is_empty() {
            return Err("Device serial cannot be empty".to_string());
        }
        let mut full_args = Vec::with_capacity(args.len() + 2);
        full_args.push("-s");
        full_args.push(serial);
        full_args.extend_from_slice(args);
        self.run(&full_args, timeout).await
    }

    pub async fn run_raw_for_device(
        &self,
        serial: &str,
        args: &[&str],
        timeout: Duration,
    ) -> Result<Vec<u8>, String> {
        if serial.trim().is_empty() {
            return Err("Device serial cannot be empty".to_string());
        }
        let mut cmd = Command::new(&self.adb_path);
        cmd.arg("-s").arg(serial).args(args);
        cmd.kill_on_drop(true);

        #[cfg(target_os = "windows")]
        cmd.creation_flags(CREATE_NO_WINDOW);

        let output = tokio::time::timeout(timeout, cmd.output())
            .await
            .map_err(|_| format!("ADB binary stream timed out after {}s", timeout.as_secs()))?
            .map_err(|e| format!("Failed to execute ADB binary stream: {e}"))?;

        if !output.status.success() && output.stdout.is_empty() {
            return Err(String::from_utf8_lossy(&output.stderr).trim().to_string());
        }
        Ok(output.stdout)
    }

    pub async fn version(&self) -> Result<String, String> {
        let out = self.run(&["version"], Duration::from_secs(6)).await?;
        if out.exit_code != 0 {
            return Err(format!("ADB version check failed: {}", out.combined()));
        }
        let first_line = out
            .stdout
            .lines()
            .next()
            .unwrap_or("Android Debug Bridge")
            .trim()
            .to_string();
        Ok(first_line)
    }
}
