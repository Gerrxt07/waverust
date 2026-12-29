use crate::Result;
use serde::Deserialize;
use std::process::Command;

#[derive(Clone, Debug, Deserialize)]
pub struct Release {
    pub tag_name: String,
    pub html_url: String,
    pub assets: Vec<Asset>,
}
#[derive(Clone, Debug, Deserialize)]
pub struct Asset {
    pub name: String,
    pub browser_download_url: String,
    pub digest: Option<String>,
    pub size: u64,
}

/// Fetch release metadata from the fixed upstream repository with bounded curl I/O.
pub fn latest() -> Result<Release> {
    let file = tempfile::NamedTempFile::new()?;
    #[cfg(windows)]
    let executable = std::path::PathBuf::from(
        std::env::var_os("SystemRoot").unwrap_or_else(|| "C:\\Windows".into()),
    )
    .join("System32/curl.exe");
    #[cfg(not(windows))]
    let executable = std::path::PathBuf::from("/usr/bin/curl");
    let mut command = Command::new(executable);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(0x08000000);
    }
    let status = command
        .args([
            "--fail",
            "--silent",
            "--show-error",
            "--location",
            "--proto",
            "=https",
            "--connect-timeout",
            "15",
            "--max-time",
            "45",
            "--max-filesize",
            "1048576",
            "--user-agent",
            "WaveRust",
        ])
        .arg("https://api.github.com/repos/Gerrxt07/waverust/releases/latest")
        .arg("--output")
        .arg(file.path())
        .status()?;
    if !status.success() {
        return Err("Could not check releases. Check your internet connection.".into());
    }
    let release: Release = crate::files::read(file.path())?;
    if !release
        .html_url
        .starts_with("https://github.com/Gerrxt07/waverust/releases/tag/")
        || version(&release.tag_name).is_none()
    {
        return Err("Unexpected release metadata".into());
    }
    Ok(release)
}

pub fn version(value: &str) -> Option<[u32; 3]> {
    let mut parts = value.trim_start_matches('v').split('.');
    let parsed = [
        parts.next()?.parse().ok()?,
        parts.next()?.parse().ok()?,
        parts.next()?.parse().ok()?,
    ];
    parts.next().is_none().then_some(parsed)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    #[ignore = "requires GitHub internet access"]
    fn reads_current_release_from_official_api() {
        let release = latest().unwrap();
        assert!(version(&release.tag_name).is_some());
        assert!(release.assets.iter().any(|asset| {
            asset.name.ends_with("windows-x64.zip")
                && asset
                    .digest
                    .as_ref()
                    .is_some_and(|digest| digest.starts_with("sha256:"))
        }));
    }

    #[test]
    fn versions_compare_numerically_and_reject_non_releases() {
        assert!(version("v0.4.10") > version("0.4.9"));
        for invalid in ["1.2", "1.2.3-beta", "1.2.3.4", "v1.two.3"] {
            assert!(version(invalid).is_none());
        }
    }
}
