use crate::{Studio, jobs::Job};
use std::process::Command;

impl Studio {
    pub fn check_updates(&mut self) {
        if self.pending.is_some() {
            return;
        }
        self.job("Checking for updates…", || {
            let release = waverust_storage::updates::latest()?;
            Ok(Job::UpdateChecked(release))
        });
    }

    /// Run the native Windows setup/update or optional tool wizard.
    pub fn maintenance(&mut self, mode: &str) {
        #[cfg(not(windows))]
        if mode == "tools" || mode == "stems" {
            if self.pending.is_some() {
                return;
            }
            let mode = mode.to_owned();
            self.controlled_job("Installing optional runtime…", move |progress| {
                launch_inner(&mode, false, Some(&progress))?;
                Ok(Job::MaintenanceDone)
            });
            return;
        }
        #[cfg(windows)]
        {
            let mode = mode.to_owned();
            let german = self.preferences.language == waverust_core::Language::German;
            if self.pending.is_some() {
                return;
            }
            self.job("Opening setup…", move || {
                launch(&mode, german)?;
                Ok(Job::MaintenanceOpened)
            });
        }
        #[cfg(not(windows))]
        if let Err(error) = launch(
            mode,
            self.preferences.language == waverust_core::Language::German,
        ) {
            self.set_status(format!("Setup failed: {error}"));
        }
    }
}

pub fn launch(mode: &str, german: bool) -> waverust_audio::Result<()> {
    launch_inner(mode, german, None)
}

fn launch_inner(
    mode: &str,
    german: bool,
    progress: Option<&crate::jobs::JobProgress>,
) -> waverust_audio::Result<()> {
    #[cfg(windows)]
    let _ = progress;
    if !["install", "update", "tools", "stems"].contains(&mode) {
        return Err("Unknown setup action".into());
    }
    #[cfg(windows)]
    {
        use std::io::Write;
        let mut script = tempfile::Builder::new()
            .prefix("WaveRust-setup-")
            .suffix(".ps1")
            .tempfile()?;
        script.write_all(b"\xef\xbb\xbf")?;
        script.write_all(include_bytes!("../../../packaging/maintenance-windows.ps1"))?;
        script.flush()?;
        let executable = std::env::current_exe()?;
        let data = waverust_storage::preferences_path().ok_or("No settings directory")?;
        let mut command = Command::new(
            std::path::PathBuf::from(
                std::env::var_os("SystemRoot").unwrap_or_else(|| "C:\\Windows".into()),
            )
            .join("System32/WindowsPowerShell/v1.0/powershell.exe"),
        );
        command
            .args(["-NoProfile", "-ExecutionPolicy", "Bypass", "-File"])
            .arg(script.path())
            .args(["-Mode", mode, "-Language", if german { "de" } else { "en" }])
            .args(["-CurrentVersion", env!("CARGO_PKG_VERSION")])
            .arg("-Executable")
            .arg(executable)
            .arg("-DataDirectory")
            .arg(data.parent().ok_or("No data directory")?);
        if mode == "install" {
            let status = command.status()?;
            if !status.success() {
                return Err("Installer failed".into());
            }
        } else {
            std::thread::spawn(move || {
                let _ = command.status();
                drop(script);
            });
        }
        Ok(())
    }
    #[cfg(not(windows))]
    {
        let _ = german;
        if mode == "stems" {
            let root = waverust_storage::preferences_path().ok_or("No data directory")?;
            let mut command = Command::new("/bin/sh");
            command
                .arg("-c")
                .arg(include_str!("../../../packaging/setup-stems-macos.sh"))
                .arg("waverust-stems")
                .arg(root.parent().ok_or("No data directory")?);
            let status = run_command(&mut command, progress)?;
            if !status.success() {
                return Err("Stem runtime installation failed; existing runtime retained".into());
            }
            return Ok(());
        }
        if mode == "tools" {
            let directory = waverust_storage::preferences_path()
                .ok_or("No settings directory")?
                .with_file_name("Download Tools");
            let parent = directory.parent().ok_or("No data directory")?;
            std::fs::create_dir_all(parent)?;
            let lock = parent.join("download-tools.lock");
            let _guard = std::fs::OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(&lock)
                .map_err(|_| "Another tool installation is active or a prior lock needs removal")?;
            let result = (|| -> waverust_audio::Result<()> {
                let staging = tempfile::tempdir_in(parent)?;
                let prepared = staging.path().join("tools");
                let mut command = Command::new("/bin/sh");
                command
                    .arg("-c")
                    .arg(include_str!("../../../packaging/bundle-download-tools.sh"))
                    .arg("waverust-tools")
                    .arg("macos-arm64")
                    .arg(&prepared);
                let status = run_command(&mut command, progress)?;
                if !status.success() {
                    return Err("Download tool installation failed".into());
                }
                let backup = parent.join("Download Tools.previous");
                if backup.exists() {
                    return Err("Previous tool installation backup exists".into());
                }
                let old = directory.exists();
                if old {
                    std::fs::rename(&directory, &backup)?;
                }
                if let Err(error) = std::fs::rename(&prepared, &directory) {
                    if old {
                        let _ = std::fs::rename(&backup, &directory);
                    }
                    return Err(error.into());
                }
                if old {
                    std::fs::remove_dir_all(backup)?;
                }
                Ok(())
            })();
            let _ = std::fs::remove_file(lock);
            return result;
        }
        Err("This setup action is available on Windows. Use the published macOS app and documented stem runtime setup.".into())
    }
}

#[cfg(not(windows))]
fn run_command(
    command: &mut Command,
    progress: Option<&crate::jobs::JobProgress>,
) -> waverust_audio::Result<std::process::ExitStatus> {
    use std::os::unix::process::CommandExt;
    command.process_group(0);
    let mut child = command.spawn()?;
    loop {
        if let Some(progress) = progress
            && let Err(error) = progress.check()
        {
            let signal = Command::new("/bin/kill")
                .arg("-TERM")
                .arg("--")
                .arg(format!("-{}", child.id()))
                .status();
            if !signal.is_ok_and(|status| status.success()) {
                let _ = child.kill();
            }
            let _ = child.wait();
            return Err(error);
        }
        if let Some(status) = child.try_wait()? {
            return Ok(status);
        }
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
}

#[cfg(all(test, not(windows)))]
mod tests {
    use super::*;
    #[test]
    fn cancel_stops_the_process_group_and_runs_cleanup() {
        let folder = tempfile::tempdir().unwrap();
        let marker = folder.path().join("cleanup");
        let progress = std::sync::Arc::new(crate::jobs::JobProgress::default());
        let control = progress.clone();
        let cancel = std::thread::spawn(move || {
            std::thread::sleep(std::time::Duration::from_millis(100));
            control.cancel();
        });
        let mut command = Command::new("/bin/sh");
        command
            .args([
                "-c",
                "trap 'touch \"$1\"' EXIT; trap 'exit 130' TERM; sleep 30",
                "setup-test",
            ])
            .arg(&marker);
        let start = std::time::Instant::now();
        assert!(run_command(&mut command, Some(&progress)).is_err());
        cancel.join().unwrap();
        assert!(start.elapsed() < std::time::Duration::from_secs(3));
        assert!(marker.is_file());
    }
}
