use crate::{
    Result,
    codec::{PreparedAudio, WavEncoding, WavOptions, prepare_wav_with_level},
    temporary,
};
use std::{
    io::{Read, Seek},
    ops::Range,
    path::{Path, PathBuf},
    process::{Command, Stdio},
    time::Duration,
};
use waverust_audio::Mix;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ExportFormat {
    #[default]
    Wav,
    Mp3,
}

impl ExportFormat {
    pub fn extension(self) -> &'static str {
        match self {
            Self::Wav => "wav",
            Self::Mp3 => "mp3",
        }
    }

    pub fn sample_rate(self, rate: u32) -> u32 {
        if self == Self::Mp3 && rate > 48_000 {
            rate / 2
        } else {
            rate
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Wav => "WAV",
            Self::Mp3 => "MP3",
        }
    }
}

/// A batch lives in a new directory and is removed if the export is cancelled.
pub struct TrackExport {
    folder: tempfile::TempDir,
    pub peak: f32,
}

impl TrackExport {
    pub fn new(destination: &Path) -> Result<Self> {
        let folder = tempfile::Builder::new()
            .prefix("WaveRust-Tracks-")
            .tempdir_in(destination)?;
        Ok(Self { folder, peak: 0.0 })
    }

    pub fn path(&self) -> &Path {
        self.folder.path()
    }

    pub fn add_track(&mut self, path: &Path, file: PreparedAudio) -> Result<()> {
        self.peak = self.peak.max(file.peak);
        file.persist_new(path)
    }

    pub fn persist(self) -> PathBuf {
        self.folder.keep()
    }
}

pub enum ExportEncoder {
    Wav,
    Mp3(PathBuf),
}

impl ExportEncoder {
    pub fn new(format: ExportFormat) -> Result<Self> {
        match format {
            ExportFormat::Wav => Ok(Self::Wav),
            ExportFormat::Mp3 => Ok(Self::Mp3(find_ffmpeg()?)),
        }
    }

    pub fn prepare(
        &self,
        path: &Path,
        mix: &Mix,
        range: Range<usize>,
        mut options: WavOptions,
        auto_level: bool,
        mut progress: impl FnMut(f32) -> Result<()>,
    ) -> Result<PreparedAudio> {
        let render_fraction = match self {
            Self::Wav => 1.0,
            Self::Mp3(_) => {
                options.sample_rate = ExportFormat::Mp3.sample_rate(options.sample_rate);
                options.encoding = WavEncoding::Pcm24;
                options.dither = false;
                0.9
            }
        };
        let wav = prepare_wav_with_level(path, mix, range, options, auto_level, |done, total| {
            progress(render_fraction * done as f32 / total as f32)
        })?;
        match self {
            Self::Wav => Ok(wav),
            Self::Mp3(ffmpeg) => encode_mp3(ffmpeg, path, wav, progress),
        }
    }
}

fn find_ffmpeg() -> Result<PathBuf> {
    let name = if cfg!(windows) {
        "ffmpeg.exe"
    } else {
        "ffmpeg"
    };
    let path = std::env::var_os("PATH").unwrap_or_default();
    let defaults = if cfg!(target_os = "macos") {
        &["/opt/homebrew/bin", "/usr/local/bin"][..]
    } else {
        &[]
    };
    std::env::split_paths(&path)
        .chain(defaults.iter().map(PathBuf::from))
        .filter(|dir| dir.is_absolute())
        .map(|dir| dir.join(name))
        .find(|path| path.is_file())
        .ok_or_else(|| "MP3 export needs FFmpeg with libmp3lame on PATH".into())
}

fn encode_mp3(
    ffmpeg: &Path,
    path: &Path,
    wav: PreparedAudio,
    mut progress: impl FnMut(f32) -> Result<()>,
) -> Result<PreparedAudio> {
    let file = temporary(path)?;
    let mut errors = tempfile::tempfile()?;
    let mut command = Command::new(ffmpeg);
    command
        .args([
            "-nostdin",
            "-hide_banner",
            "-loglevel",
            "error",
            "-y",
            "-f",
            "wav",
            "-i",
        ])
        .arg(std::path::absolute(wav.file.path())?)
        .args(["-c:a", "libmp3lame", "-b:a", "320k", "-f", "mp3"])
        .arg(std::path::absolute(file.path())?)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(errors.try_clone()?);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
    }
    let mut child = command
        .spawn()
        .map_err(|error| format!("Could not start FFmpeg: {error}"))?;
    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break status,
            Ok(None) => {}
            Err(error) => {
                let _ = child.kill();
                let _ = child.wait();
                return Err(error.into());
            }
        }
        if let Err(error) = progress(0.9) {
            let _ = child.kill();
            let _ = child.wait();
            return Err(error);
        }
        std::thread::sleep(Duration::from_millis(40));
    };
    if !status.success() {
        errors.rewind()?;
        let mut detail = Vec::new();
        errors.take(4096).read_to_end(&mut detail)?;
        return Err(format!(
            "FFmpeg MP3 encoding failed ({status}): {}",
            String::from_utf8_lossy(&detail).trim()
        )
        .into());
    }
    progress(1.0)?;
    Ok(PreparedAudio {
        file,
        peak: wav.peak,
    })
}
