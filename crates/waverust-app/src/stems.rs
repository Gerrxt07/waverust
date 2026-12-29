use std::{
    fs,
    io::{Read, Seek, SeekFrom},
    path::{Path, PathBuf},
    process::{Command, Stdio},
    sync::Arc,
    time::Duration,
};
use waverust_audio::{Mix, Result, output::BLOCK};
use waverust_core::{Audio, Clip, ClipId, SAMPLE_RATE, Session, Track, display_name};
use waverust_storage::{
    self as storage,
    codec::{self, ResamplingQuality, WavEncoding, WavOptions},
};

use crate::{
    AppEvent, Studio,
    jobs::{Job, JobProgress},
};

const MODEL: &str = "htdemucs";
const MAX_STEM_FRAMES: usize = 20 * 60 * SAMPLE_RATE as usize;
const STEM_NAMES: [(&str, &str); 4] = [
    ("vocals", "Vocals"),
    ("drums", "Drums"),
    ("bass", "Bass"),
    ("other", "Other"),
];

// Keep device selection in the same process as the model to avoid a second PyTorch startup.
const DEMUCS_ENTRY_POINT: &str = r#"
import sys
import torch
from demucs.separate import main

args = sys.argv[2:]
if sys.argv[1] == "mps" and torch.backends.mps.is_available():
    try:
        main(["-d", "mps", *args])
    except (RuntimeError, NotImplementedError) as error:
        if not any(term in str(error).lower() for term in ("mps", "metal")):
            raise
    else:
        sys.exit(0)

main(["-d", "cpu", *args])
"#;

impl Studio {
    pub fn can_separate_stems(&self, id: ClipId) -> bool {
        self.pending.is_none()
            && self
                .clip(id)
                .is_some_and(|clip| !clip.effects.silent && self.audio.contains_key(&clip.path))
    }

    pub fn separate_stems(&mut self, id: ClipId) {
        if !self.can_separate_stems(id) {
            self.set_status("Select an audible clip to separate into stems.");
            return;
        }
        let Some(original) = self.clip(id).cloned() else {
            return;
        };
        let length = original.length;
        if length > MAX_STEM_FRAMES {
            self.set_status(
                "Stem separation supports clips up to 20 minutes. Split a longer clip first.",
            );
            return;
        }
        let remaining = storage::MAX_PROJECT_AUDIO
            .saturating_sub(self.audio.values().map(|file| file.len()).sum());
        if length * STEM_NAMES.len() > remaining {
            self.set_status("The four stems would exceed the project's source audio limit.");
            return;
        }
        let media = self
            .path
            .as_ref()
            .map(|path| path.with_extension("wave.audio"))
            .or_else(|| {
                storage::preferences_path().map(|path| path.with_file_name("Generated Audio"))
            });
        let Some(media) = media else {
            self.set_status("Save your project before separating stems.");
            return;
        };
        let Some(command) = demucs_command(length) else {
            self.set_status("Stem separation needs the local Demucs runtime. See the WaveRust setup instructions.");
            return;
        };
        let mut source = original.clone();
        source.start = 0;
        let mut track = Track::new("Stem input".into(), 0);
        track.clips.push(source);
        let audio = self.audio.clone();
        self.controlled_job("Separating stems…", move |progress| {
            let scratch = tempfile::tempdir()?;
            let input = scratch.path().join("song.wav");
            let mix = Mix::new_with_crossfade(&Session::with_tracks(vec![track]), &audio, false);
            let options = WavOptions {
                sample_rate: 44_100,
                encoding: WavEncoding::Float32,
                ..WavOptions::default()
            };
            codec::export_wav(&input, &mix, 0..length, options, |done, total| {
                progress.report_fraction(0.10 * done as f32 / total.max(1) as f32)
            })?;
            let output = scratch.path().join("output");
            run_demucs(command, &input, &output, &progress)?;
            fs::create_dir_all(&media)?;
            let directory = tempfile::Builder::new()
                .prefix("Stems-")
                .tempdir_in(media.canonicalize()?)?;
            let mut stems = Vec::with_capacity(STEM_NAMES.len());
            for (index, (file, label)) in STEM_NAMES.into_iter().enumerate() {
                progress.report_fraction(0.90 + 0.10 * index as f32 / STEM_NAMES.len() as f32)?;
                let input = output.join(MODEL).join("song").join(format!("{file}.wav"));
                let path = directory.path().join(format!("{label}.wav"));
                let decoded = import_stem(&input, &path, length, &progress)?;
                stems.push((path, Arc::new(decoded)));
            }
            progress.report_fraction(1.0)?;
            Ok(Job::StemsSeparated {
                original,
                directory,
                stems: stems
                    .try_into()
                    .map_err(|_| "The model did not return four stems.")?,
            })
        });
    }

    pub(crate) fn complete_stem_separation(
        &mut self,
        original: Clip,
        directory: tempfile::TempDir,
        stems: [(PathBuf, Arc<Audio>); 4],
    ) {
        let Some((row, index)) = self.clip_location(original.id) else {
            self.set_status("The source clip was removed during separation.");
            return;
        };
        let track = &self.session.tracks[row];
        if track.clips[index] != original
            || stems.iter().any(|(path, audio)| {
                audio.len() != original.length || path.parent() != Some(directory.path())
            })
        {
            self.set_status("Could not match the separated stems to the source clip.");
            return;
        }
        let (gain, pan, mute, solo) = (track.gain, track.pan, track.mute, track.solo);
        let source_name = original.display_name();
        let _ = directory.keep();
        self.store_undo();
        self.session.tracks[row].clips[index].effects.silent = true;
        self.group.clear();
        self.range = None;

        for (index, (path, audio)) in stems.into_iter().enumerate() {
            let name = format!("{source_name} · {}", display_name(&path));
            let mut clip = Clip::new(path.clone(), original.start, 0, audio.len());
            clip.name = Some(name.clone());
            self.audio.insert(path, audio);
            let last_row = self.session.tracks.len();
            self.insert_clip_at_row(clip, last_row, original.start);
            let track = &mut self.session.tracks[last_row];
            track.name = name;
            track.stem_source = Some(original.id);
            track.gain = gain;
            track.pan = pan;
            track.mute = mute;
            track.solo = solo;
            self.session.reorder_track(last_row, row + index + 1);
        }
        self.events.push(AppEvent::AudioImported(4));
        self.set_status("Added four stem tracks. The source clip is muted.");
        self.update_mix();
    }
}

fn demucs_command(length: usize) -> Option<Command> {
    let relative_python = if cfg!(windows) {
        "Scripts/python.exe"
    } else {
        "bin/python"
    };
    if let Some(python) = storage::preferences_path()
        .map(|path| path.with_file_name("Stem Separation").join(relative_python))
        .filter(|path| path.is_file())
    {
        let mut command = Command::new(python);
        if let Some(models) =
            storage::preferences_path().map(|path| path.with_file_name("Stem Models"))
            && models.join("ready").is_file()
        {
            command.env("TORCH_HOME", models);
        }
        let device = if cfg!(all(target_os = "macos", target_arch = "aarch64"))
            && length >= 45 * SAMPLE_RATE as usize
        {
            command.env("PYTORCH_ENABLE_MPS_FALLBACK", "1");
            "mps"
        } else {
            "cpu"
        };
        command.args(["-c", DEMUCS_ENTRY_POINT, device]);
        return Some(command);
    }
    storage::files::find_executable("demucs").map(|path| {
        let mut command = Command::new(path);
        command.args(["-d", "cpu"]);
        command
    })
}

fn run_demucs(
    mut command: Command,
    input: &Path,
    output: &Path,
    progress: &JobProgress,
) -> Result<()> {
    let log = tempfile::NamedTempFile::new()?;
    let mut reader = log.reopen()?;
    let threads = std::thread::available_parallelism().map_or(4, |count| count.get().min(4));
    command
        .env("OMP_NUM_THREADS", threads.to_string())
        .args([
            "-n",
            MODEL,
            "--shifts",
            "0",
            "--float32",
            "--clip-mode",
            "clamp",
            "--out",
        ])
        .arg(output)
        .arg(input)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(log.reopen()?);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(0x08000000); // CREATE_NO_WINDOW
    }

    progress.check()?;
    let mut child = command
        .spawn()
        .map_err(|error| format!("Could not start Demucs: {error}"))?;
    let mut reported = 0.10_f32;
    let result = (|| {
        loop {
            progress.check()?;
            if let Some(status) = child.try_wait()? {
                if status.success() {
                    return Ok(());
                }
                let tail = log_tail(&mut reader)?;
                let detail = tail
                    .lines()
                    .rev()
                    .find(|line| line.contains("Error:"))
                    .unwrap_or("Check the Demucs and PyTorch installation.")
                    .trim()
                    .chars()
                    .take(240)
                    .collect::<String>();
                return Err(format!("Demucs failed: {detail}").into());
            }
            let tail = log_tail(&mut reader)?;
            if let Some(fraction) = tail.rsplit(['\r', '\n']).find_map(|line| {
                if !line.contains("seconds/s") && !line.contains("s/seconds") {
                    return None;
                }
                line.split_once("%|")?.0.trim().parse::<f32>().ok()
            }) {
                reported = reported.max(0.10 + 0.80 * fraction.clamp(0.0, 100.0) / 100.0);
                progress.report_fraction(reported)?;
            }
            std::thread::sleep(Duration::from_millis(120));
        }
    })();
    if result.is_err() {
        let _ = child.kill();
        let _ = child.wait();
    }
    result
}

fn log_tail(file: &mut fs::File) -> Result<String> {
    file.seek(SeekFrom::Start(file.metadata()?.len().saturating_sub(4096)))?;
    let mut bytes = Vec::with_capacity(4096);
    file.take(4096).read_to_end(&mut bytes)?;
    Ok(String::from_utf8_lossy(&bytes).into_owned())
}

fn import_stem(input: &Path, path: &Path, length: usize, progress: &JobProgress) -> Result<Audio> {
    // Converting the model rate back to the project rate may round the tail by a frame.
    let (audio, _) =
        codec::decode_controlled(input, length + 8, ResamplingQuality::High, |_, _| {
            progress.check()
        })?;
    if audio.len().abs_diff(length) > 8 {
        return Err("A stem has the wrong duration.".into());
    }
    if audio.len() == length {
        // Keep the model's WAV when the decoded audio is already sample-aligned.
        progress.check()?;
        fs::copy(input, path)?;
        return Ok(audio);
    }
    let (wav, decoded) = codec::prepare_source(path, length, |write| {
        let mut block = [[0.0; 2]; BLOCK];
        for at in (0..length).step_by(BLOCK) {
            progress.check()?;
            let count = (length - at).min(BLOCK);
            let available = audio.len().saturating_sub(at).min(count);
            if available > 0 {
                audio.read_into(at, &mut block[..available])?;
            }
            block[available..count].fill([0.0; 2]);
            write(&block[..count])?;
        }
        Ok(())
    })?;
    wav.persist_new(path)?;
    Ok(decoded)
}

#[cfg(test)]
mod tests {
    use super::*;
    use waverust_core::Preferences;

    #[test]
    fn four_stems_align_and_undo_as_one_edit() {
        let root = tempfile::tempdir().unwrap();
        let directory = tempfile::tempdir_in(root.path()).unwrap();
        let mut studio = Studio::with_preferences(Preferences::default());
        let path = root.path().join("Source.wav");
        let (wav, audio) =
            codec::prepare_source(&path, 64, |write| write(&[[0.1; 2]; 64])).unwrap();
        wav.persist_new(&path).unwrap();
        studio.audio.insert(path.clone(), Arc::new(audio));
        let id = studio.insert_clip_at_row(Clip::new(path, 240, 32, 16), 0, 240);
        let original = studio.clip(id).unwrap().clone();
        let last = studio.session.add_track("Existing track".into());
        let stems = ["Vocals", "Drums", "Bass", "Other"].map(|name| {
            let path = directory.path().join(format!("{name}.wav"));
            let (wav, audio) =
                codec::prepare_source(&path, 16, |write| write(&[[0.1; 2]; 16])).unwrap();
            wav.persist_new(&path).unwrap();
            (path, Arc::new(audio))
        });

        studio.complete_stem_separation(original.clone(), directory, stems);
        assert!(studio.clip(id).unwrap().effects.silent);
        assert_eq!(studio.session.tracks.len(), 6);
        for track in &studio.session.tracks[1..5] {
            let clip = &track.clips[0];
            assert_eq!((clip.start, clip.offset, clip.length), (240, 0, 16));
            assert!(clip.path.is_file());
        }
        let project = root.path().join("stems.wave");
        storage::project::save(&project, &studio.session).unwrap();
        let (reopened, library, _) = storage::project::open_project(&project, None).unwrap();
        assert_eq!(reopened.tracks.len(), 6);
        assert_eq!(library.len(), 5);
        assert_eq!(reopened.tracks.last().unwrap().id, last);
        studio.undo_or_redo(true);
        assert_eq!(studio.session.tracks.len(), 2);
        assert_eq!(studio.clip(id), Some(&original));
        studio.undo_or_redo(false);
        assert_eq!(studio.session.tracks.len(), 6);
        assert!(studio.clip(id).unwrap().effects.silent);
    }

    #[test]
    #[ignore = "requires the local Demucs runtime and WAVERUST_STEM_TEST_AUDIO"]
    fn demucs_job_generates_four_stems() {
        let input = PathBuf::from(std::env::var_os("WAVERUST_STEM_TEST_AUDIO").unwrap());
        let (source, _) =
            codec::decode_controlled(&input, MAX_STEM_FRAMES, ResamplingQuality::High, |_, _| {
                Ok(())
            })
            .unwrap();
        let length = source.len();
        let directory = tempfile::tempdir().unwrap();
        let mut studio = Studio::with_preferences(Preferences::default());
        studio.path = Some(directory.path().join("stem-test.wave"));
        studio.audio.insert(input.clone(), Arc::new(source));
        let id = studio.insert_clip_at_row(Clip::new(input, 480, 0, length), 0, 480);
        let start = std::time::Instant::now();
        studio.separate_stems(id);
        while studio.pending.is_some() && start.elapsed() < Duration::from_secs(180) {
            studio.poll();
            std::thread::sleep(Duration::from_millis(50));
        }
        assert_eq!(studio.session.tracks.len(), 5, "{:?}", studio.events.last());
        assert!(studio.clip(id).unwrap().effects.silent);
        assert!(studio.session.tracks[1..].iter().all(|track| {
            let item = &track.clips[0];
            item.start == 480
                && item.length == length
                && studio.audio.get(&item.path).is_some_and(|stem| {
                    let peaks = stem.extrema(0, length);
                    peaks.max.into_iter().any(|peak| peak > 0.0)
                })
        }));
        println!(
            "Separated {:.1} seconds of input into four timeline stems in {:.2} seconds",
            length as f64 / f64::from(SAMPLE_RATE),
            start.elapsed().as_secs_f64()
        );
    }
}
