use std::{
    fs,
    io::{Read, Seek, SeekFrom},
    path::{Path, PathBuf},
    process::{Command, Stdio},
    sync::Arc,
    time::{Duration, Instant},
};

use waverust_audio::Result;
use waverust_core::{MAX_FRAMES, SAMPLE_RATE};
use waverust_storage::{self as storage, codec::ResamplingQuality};

use crate::{
    commands::detect_tempo,
    jobs::{ImportTarget, Job, JobProgress},
    state::Studio,
};

const MAX_DOWNLOAD_BYTES: u64 = 512 * 1024 * 1024;

impl Studio {
    pub fn download_audio(&mut self, url: &str) {
        let url = url.trim();
        if !is_web_link(url) {
            self.set_status("Enter a valid HTTP or HTTPS link.");
            return;
        }
        let Some(media) = self
            .path
            .as_ref()
            .map(|path| path.with_extension("wave.audio"))
            .or_else(|| {
                storage::preferences_path().map(|path| path.with_file_name("Generated Audio"))
            })
        else {
            self.set_status("Save your project before downloading audio.");
            return;
        };
        let remaining = storage::MAX_PROJECT_AUDIO
            .saturating_sub(self.audio.values().map(|file| file.len()).sum())
            .min(MAX_FRAMES);
        let estimate = self.preferences.detect_import_tempo && self.session.end() == 0;
        let url = url.to_owned();
        self.controlled_job("Downloading audio…", move |progress| {
            fs::create_dir_all(&media)?;
            let directory = tempfile::Builder::new()
                .prefix("Download-")
                .tempdir_in(media.canonicalize()?)?;
            let path = download(&url, directory.path(), remaining, &progress)?;
            let (audio, _) = storage::codec::decode_controlled(
                &path,
                remaining,
                ResamplingQuality::High,
                |done, total| {
                    let fraction = total.map_or(0.0, |total| done as f32 / total.max(1) as f32);
                    progress.report_fraction(0.8 + fraction * 0.2)
                },
            )?;
            let guess = if estimate {
                detect_tempo(&audio, 0, audio.len())?
            } else {
                None
            };
            progress.check()?;
            Ok(Job::Imported(
                vec![(path, Arc::new(audio))],
                Vec::new(),
                guess,
                ImportTarget::NewTracks { frame: 0 },
                Some(directory),
            ))
        });
    }
}

fn is_web_link(url: &str) -> bool {
    let Some(rest) = url
        .strip_prefix("https://")
        .or_else(|| url.strip_prefix("http://"))
    else {
        return false;
    };
    let host = rest.split(['/', '?', '#']).next().unwrap_or_default();
    !host.is_empty()
        && !host.contains('@')
        && !url.contains(['\\', '"'])
        && !url.chars().any(|ch| ch.is_whitespace() || ch.is_control())
}

fn download(url: &str, directory: &Path, frames: usize, progress: &JobProgress) -> Result<PathBuf> {
    let max_duration = frames / SAMPLE_RATE as usize;
    let filter = format!("!is_live & duration <=? {max_duration}");
    let tools = download_tools_directory()?;
    let executable = tools.join(if cfg!(windows) {
        "yt-dlp.exe"
    } else {
        "yt-dlp"
    });
    let deno = tools.join(if cfg!(windows) { "deno.exe" } else { "deno" });
    if !executable.is_file() || !deno.is_file() {
        return Err(
            "Direct Download tools are missing. Install them in Settings → General → Optional features.".into(),
        );
    }
    let mut runtime = std::ffi::OsString::from("deno:");
    runtime.push(deno);
    let mut stderr = tempfile::tempfile()?;
    let mut command = Command::new(executable);
    command.args([
        "--quiet",
        "--no-warnings",
        "--no-js-runtimes",
        "--js-runtimes",
    ]);
    command.arg(runtime);
    command
        .args([
            "--ignore-config",
            "--no-plugin-dirs",
            "--no-cache-dir",
            "--no-playlist",
            "--playlist-items",
            "1",
            "--match-filters",
            &filter,
            "--max-filesize",
            &MAX_DOWNLOAD_BYTES.to_string(),
            "--socket-timeout",
            "15",
            "--format",
            "bestaudio[protocol~='^(https?|m3u8_native)$'][ext~='^(m4a|mp3|wav|flac|ogg)$']/best[protocol~='^(https?|m3u8_native)$'][ext~='^(m4a|mp3|wav|flac|ogg|mp4)$']",
            "--output",
            "%(title).100B.%(ext)s",
            "--windows-filenames",
            "--downloader",
            "native",
            "--fixup",
            "never",
            "--",
            url,
        ])
        .current_dir(directory)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(stderr.try_clone()?);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(0x08000000); // CREATE_NO_WINDOW
    }
    progress.check()?;
    let mut child = command
        .spawn()
        .map_err(|error| format!("Could not start yt-dlp: {error}"))?;
    let start = Instant::now();
    loop {
        let state = (|| {
            progress.check()?;
            if download_size(directory)? > MAX_DOWNLOAD_BYTES {
                return Err("Download exceeds the 512 MiB limit.".into());
            }
            if start.elapsed() > Duration::from_secs(30 * 60) {
                return Err("Download timed out.".into());
            }
            Ok(child.try_wait()?)
        })();
        match state {
            Ok(Some(status)) if status.success() => break,
            Ok(Some(status)) => {
                let mut tail = Vec::new();
                let offset = stderr.metadata()?.len().saturating_sub(4096);
                stderr.seek(SeekFrom::Start(offset))?;
                stderr.take(4096).read_to_end(&mut tail)?;
                let error = String::from_utf8_lossy(&tail);
                let detail = error
                    .lines()
                    .rev()
                    .find_map(|line| line.trim().strip_prefix("ERROR: "));
                let detail = detail.map(|line| {
                    line.replace(url, "[link]")
                        .chars()
                        .filter(|ch| !ch.is_control())
                        .take(450)
                        .collect::<String>()
                });
                return Err(detail
                    .map_or_else(
                        || format!("Download failed ({status})."),
                        |detail| format!("Download failed: {detail}"),
                    )
                    .into());
            }
            Ok(None) => std::thread::sleep(Duration::from_millis(100)),
            Err(error) => {
                let _ = child.kill();
                let _ = child.wait();
                return Err(error);
            }
        }
    }
    let mut files = directory.read_dir()?;
    let file = files.next().transpose()?.ok_or(
        "No compatible audio downloaded. Check the link, its duration, and the 512 MiB limit.",
    )?;
    if files.next().is_some() || !file.file_type()?.is_file() {
        return Err("Expected one downloaded audio file.".into());
    }
    progress.report_fraction(0.8)?;
    Ok(file.path())
}

fn download_tools_directory() -> Result<PathBuf> {
    if let Some(directory) =
        waverust_storage::preferences_path().map(|path| path.with_file_name("Download Tools"))
        && directory
            .join(if cfg!(windows) {
                "yt-dlp.exe"
            } else {
                "yt-dlp"
            })
            .is_file()
        && directory
            .join(if cfg!(windows) { "deno.exe" } else { "deno" })
            .is_file()
    {
        return Ok(directory);
    }
    let executable = std::env::current_exe()?;
    let folder = executable.parent().ok_or("Could not locate WaveRust.")?;
    #[cfg(target_os = "macos")]
    if folder.ends_with("Contents/MacOS") {
        return Ok(folder.join("../Helpers"));
    }
    Ok(folder.join("tools"))
}

fn download_size(directory: &Path) -> Result<u64> {
    let mut bytes = 0u64;
    for file in directory.read_dir()? {
        match file?.metadata() {
            Ok(metadata) => bytes = bytes.saturating_add(metadata.len()),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
            Err(error) => return Err(error.into()),
        }
    }
    Ok(bytes)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_accepts_explicit_web_links() {
        for url in [
            "https://youtu.be/example",
            "https://soundcloud.com/artist/track?x=1",
            "http://localhost:8000/test.wav",
        ] {
            assert!(is_web_link(url));
        }
        for url in [
            "--exec=echo",
            "file:///test.wav",
            "https:///test.wav",
            "https://user:password@example.org/audio.wav",
            "https://example.org/a\nb",
        ] {
            assert!(!is_web_link(url));
        }
    }
}
