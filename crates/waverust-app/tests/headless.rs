use std::path::PathBuf;
use std::sync::Arc;
use waverust_app::{AppEvent, ImportTarget, NoopDialogs, Studio};
use waverust_audio::{AudioEngine, Mix, NullOutput};
use waverust_core::{
    Action, Audio, Clip, Library, Pattern, Preferences, SAMPLE_RATE, Track, built_in,
};
use waverust_storage as storage;

#[test]
fn copying_and_ripple_deleting_a_range_preserve_source_offsets() {
    let dialogs = NoopDialogs;
    let mut studio = Studio::with_preferences(Preferences::default());
    let track_id = studio.session.add_track("Take".into());
    studio.track = Some(track_id);
    studio
        .session
        .insert_clip(track_id, Clip::new(PathBuf::from("take.wav"), 20, 100, 60))
        .unwrap();
    studio.select_range(30, 50);
    studio.run(Action::Copy, &dialogs);
    studio.run(Action::RippleDelete, &dialogs);
    let clips = &studio.session.tracks[0].clips;
    assert_eq!(
        (clips[0].start, clips[0].offset, clips[0].length),
        (20, 100, 10)
    );
    assert_eq!(
        (clips[1].start, clips[1].offset, clips[1].length),
        (30, 130, 30)
    );
    assert_ne!(clips[0].id, clips[1].id);
    studio.run(Action::Paste, &dialogs);
    assert_eq!(studio.session.tracks[0].clips.len(), 3);
    assert_eq!(studio.session.tracks[0].clips[2].offset, 110);
    assert_eq!(studio.session.tracks[0].clips[2].length, 20);
    studio.run(Action::Undo, &dialogs);
    studio.run(Action::Undo, &dialogs);
    assert_eq!(studio.session.tracks[0].clips[0].length, 60);
}

#[test]
fn kit_round_trips_as_editable_pattern_and_audio_tracks() -> waverust_audio::Result<()> {
    let mut studio = Studio::with_preferences(Preferences::default());
    let lanes = Pattern::kit();
    for lane in &lanes {
        if let Some(sound) = built_in(&lane.sample) {
            studio.audio.insert(lane.sample.clone(), Arc::new(sound));
        }
    }
    let pattern = Pattern { bars: 1, lanes };
    let tracks = pattern.tracks(&studio.audio, studio.session.bpm, 0, 1);
    studio.session.tracks.extend(tracks);
    studio.session.ensure_ids();
    studio.session.pattern = pattern;
    let folder = tempfile::tempdir()?;
    let path = folder.path().join("beat.wave");
    storage::save(&path, &studio.session)?;
    let (reopened, audio) = storage::open(&path)?;
    assert_eq!(reopened.pattern.lanes.len(), 3);
    assert_eq!(reopened.tracks.len(), 3);
    let mix = Mix::new(&reopened, &audio);
    let mut intro = [[0.0; 2]; 512];
    mix.render(0, &mut intro);
    assert!(intro.iter().any(|frame| frame[0].abs() > 0.1));
    Ok(())
}

#[test]
fn moves_two_tracks_as_one_edit_and_preserves_sample_alignment() {
    let dialogs = NoopDialogs;
    let mut studio = Studio::with_preferences(Preferences::default());
    let make_clip =
        |start, offset, length| Clip::new(PathBuf::from("sample.wav"), start, offset, length);
    let ref_id = studio.session.add_track("Reference".into());
    let first_id = studio.session.add_track("First".into());
    let second_id = studio.session.add_track("Second".into());
    studio
        .session
        .insert_clip(ref_id, make_clip(8_000, 0, 1000))
        .unwrap();
    let c1 = studio
        .session
        .insert_clip(first_id, make_clip(2_000, 211, 500))
        .unwrap();
    let c2 = studio
        .session
        .insert_clip(second_id, make_clip(2_123, 19, 400))
        .unwrap();

    studio.pick_clips(1, None, true);
    studio.pick_clips(2, None, true);
    let movement = studio.plan_clip_move(c1, 0, 5_530, Some(40), false);
    assert_eq!(movement.guide, Some(8_000));
    studio.apply_clip_move(c1, movement);
    assert_eq!(studio.clip(c1).unwrap().end(), 8_000);
    assert_eq!(studio.clip(c2).unwrap().start, 7_623);
    assert_eq!(studio.clip(c1).unwrap().offset, 211);
    assert_eq!(studio.clip(c2).unwrap().offset, 19);
    studio.run(Action::NudgeRight, &dialogs);
    assert_eq!(studio.clip(c2).unwrap().start, 7_671);
    studio.run(Action::Undo, &dialogs);
    studio.run(Action::Undo, &dialogs);
    assert_eq!(studio.clip(c1).unwrap().start, 2_000);
    assert_eq!(studio.clip(c2).unwrap().start, 2_123);
}

#[test]
fn beat_and_clip_edge_snapping_and_free_moves_are_independent() {
    let mut studio = Studio::with_preferences(Preferences::default());
    let track = studio.session.add_track("Snap".into());
    let fixed = studio
        .session
        .insert_clip(track, Clip::new(PathBuf::from("a.wav"), 20_000, 0, 1000))
        .unwrap();
    let moving = studio
        .session
        .insert_clip(track, Clip::new(PathBuf::from("b.wav"), 0, 0, 1000))
        .unwrap();
    studio.pick_clips(0, Some(moving), false);
    studio.preferences.auto_overlap = true;
    studio.preferences.snap_to_beat = false;
    studio.preferences.snap_to_clip_edges = true;
    let _ = fixed;
    // 120 BPM at 48 kHz has beats every 24 000 frames.
    let edge = studio.plan_clip_move(moving, 0, 19_900, Some(250), false);
    assert_eq!(edge.guide, Some(20_000));
    assert_eq!(edge.frames, 20_000);
    studio.preferences.snap_to_beat = true;
    studio.preferences.snap_to_clip_edges = false;
    let beat = studio.plan_clip_move(moving, 0, 23_700, Some(600), false);
    assert_eq!(beat.guide, Some(24_000));
    assert_eq!(beat.frames, 24_000);
    studio.preferences.snap_to_bar = true;
    studio.session.anchor = 2_000;
    studio.session.bpm = 120.0;
    assert_eq!(studio.snap(25_990), 2_000);
    assert_eq!(studio.snap(97_950), 98_000);
    studio.preferences.snap_to_beat = false;
    assert_eq!(studio.snap(97_950), 97_950);
    studio.preferences.snap_to_clip_edges = true;
    let clip_only = studio.plan_clip_move(moving, 0, 19_900, Some(250), false);
    assert_eq!(clip_only.guide, Some(20_000));
    studio.preferences.snap = false;
    let unsnapped = studio.plan_clip_move(moving, 0, 19_900, Some(250), false);
    assert_eq!(unsnapped.frames, 19_900);
    assert_eq!(unsnapped.guide, None);
}

#[test]
fn stable_ids_survive_track_removal_and_cross_track_moves() {
    let mut studio = Studio::with_preferences(Preferences::default());
    let t0 = studio.session.add_track("One".into());
    let t1 = studio.session.add_track("Two".into());
    let t2 = studio.session.add_track("Three".into());
    let c0 = studio
        .session
        .insert_clip(t0, Clip::new(PathBuf::from("a.wav"), 0, 0, 100))
        .unwrap();
    let c1 = studio
        .session
        .insert_clip(t1, Clip::new(PathBuf::from("b.wav"), 200, 0, 100))
        .unwrap();
    let c2 = studio
        .session
        .insert_clip(t2, Clip::new(PathBuf::from("c.wav"), 400, 0, 100))
        .unwrap();

    // Remove track 0; t1, t2, c1, and c2 retain their exact identifiers.
    studio.remove_track_at(0);
    assert!(studio.clip(c0).is_none());
    assert_eq!(studio.session.track_index(t1), Some(0));
    assert_eq!(studio.session.track_index(t2), Some(1));
    assert_eq!(studio.clip_location(c1), Some((0, 0)));
    assert_eq!(studio.clip_location(c2), Some((1, 0)));

    // Move c1 from track row 0 to row 1; c1 keeps its stable ClipId.
    studio.pick_clips(0, Some(c1), false);
    let movement = studio.plan_clip_move(c1, 1, 50, None, false);
    studio.apply_clip_move(c1, movement);
    assert_eq!(studio.clip_location(c1), Some((1, 1)));
    assert_eq!(studio.clip(c1).unwrap().start, 250);
    assert_eq!(studio.selected, Some(c1));
    assert_eq!(studio.track, Some(t2));
}

#[test]
fn headless_playback_and_import_emit_events() -> waverust_audio::Result<()> {
    let dialogs = NoopDialogs;
    let notified = Arc::new(std::sync::atomic::AtomicBool::new(false));
    let notified_flag = Arc::clone(&notified);
    let notifier = Arc::new(waverust_app::FnNotifier(move || {
        notified_flag.store(true, std::sync::atomic::Ordering::SeqCst);
    }));

    let mut studio = Studio::with_ports(
        Preferences::default(),
        Box::new(|| {
            let mut mock = NullOutput::default();
            mock.advance(0);
            Ok(Box::new(mock) as Box<dyn AudioEngine>)
        }),
        notifier,
    );

    let temp = tempfile::tempdir()?;
    let wav_path = temp.path().join("tone.wav");
    let length = SAMPLE_RATE as usize / 2;
    let lib = Library::from([(
        wav_path.clone(),
        Arc::new(Audio::new(vec![[0.2, -0.2]; length])),
    )]);
    let mut t = Track::new("Tone".into(), 0);
    t.clips.push(Clip::new(wav_path.clone(), 0, 0, length));
    let mix = Mix::new(&waverust_core::Session::with_tracks(vec![t]), &lib);
    storage::export(&wav_path, &mix)?;

    studio.import(vec![wav_path], ImportTarget::NewTracks { frame: 0 });
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(2);
    while studio.pending.is_some() && std::time::Instant::now() < deadline {
        studio.poll();
        std::thread::sleep(std::time::Duration::from_millis(1));
    }
    assert!(studio.pending.is_none());
    assert!(notified.load(std::sync::atomic::Ordering::SeqCst));
    assert_eq!(studio.session.tracks.len(), 1);
    let events = studio.drain_events();
    assert!(events.contains(&AppEvent::AudioImported(1)));

    studio.run(Action::Play, &dialogs);
    assert!(studio.playing);
    studio.run(Action::Stop, &dialogs);
    assert!(!studio.playing);
    assert_eq!(studio.cursor, 0);
    studio.undo_or_redo(true);
    assert!(studio.session.tracks.is_empty());
    studio.undo_or_redo(false);
    assert_eq!(studio.session.tracks[0].clips[0].length, length);
    Ok(())
}

#[test]
fn clip_effects_apply_only_to_the_selected_range_and_undo_cleanly() {
    use waverust_app::effects::EffectEdit;
    use waverust_audio::Mix;
    use waverust_core::{Audio, Clip, Track};
    let mut studio = Studio::with_preferences(waverust_core::Preferences::default());
    let path: std::path::PathBuf = "effect.wav".into();
    studio.audio.insert(
        path.clone(),
        std::sync::Arc::new(Audio::new(vec![[0.25; 2]; 8])),
    );
    studio.session.tracks.push(Track::new("Track".into(), 0));
    let clip = studio.insert_clip_at_row(Clip::new(path, 0, 0, 8), 0, 0);
    studio.edit_clip_effects(clip, EffectEdit::Silence, Some((2, 5)));
    let mut out = [[0.0; 2]; 8];
    Mix::new(&studio.session, &studio.audio).render(0, &mut out);
    assert_eq!(
        out,
        [
            [0.25; 2], [0.25; 2], [0.0; 2], [0.0; 2], [0.0; 2], [0.25; 2], [0.25; 2], [0.25; 2]
        ]
    );
    studio.undo_or_redo(true);
    Mix::new(&studio.session, &studio.audio).render(0, &mut out);
    assert_eq!(out, [[0.25; 2]; 8]);
}

#[test]
fn generated_silence_reopens_without_a_source_file() -> waverust_audio::Result<()> {
    let mut studio = Studio::with_preferences(waverust_core::Preferences::default());
    studio.range = Some((10, 100));
    studio.generate_silence();
    let dir = tempfile::tempdir()?;
    let project = dir.path().join("silence.wave");
    waverust_storage::save(&project, &studio.session)?;
    let (session, library) = waverust_storage::open(&project)?;
    assert_eq!(session.end(), 100);
    assert!(library.is_empty());
    assert!(session.tracks[0].clips[0].effects.silent);
    Ok(())
}

#[test]
fn undo_redo_keeps_track_and_clip_ids_after_reorder_and_cross_track_move() {
    let mut studio = Studio::with_preferences(Preferences::default());
    let first = studio.session.add_track("First".into());
    let second = studio.session.add_track("Second".into());
    let clip = studio
        .session
        .insert_clip(first, Clip::new("source.wav".into(), 10, 0, 20))
        .unwrap();
    assert!(studio.reorder_track(0, 1));
    studio.pick_clips(1, Some(clip), false);
    let movement = studio.plan_clip_move(clip, -1, 100, None, true);
    studio.apply_clip_move(clip, movement);
    assert_eq!(studio.clip_location(clip), Some((0, 0)));
    studio.undo_or_redo(true);
    assert_eq!(studio.clip_location(clip), Some((1, 0)));
    studio.undo_or_redo(true);
    assert_eq!(studio.session.tracks[0].id, first);
    assert_eq!(studio.clip(clip).unwrap().start, 10);
    studio.undo_or_redo(false);
    assert_eq!(studio.session.tracks[0].id, second);
    studio.undo_or_redo(false);
    assert_eq!(studio.clip_location(clip), Some((0, 0)));
    assert_eq!(studio.clip(clip).unwrap().start, 110);
}

#[test]
fn master_gesture_has_one_undo_step_and_limits_evict_old_snapshots() {
    use waverust_core::history::Gesture;
    let mut studio = Studio::with_preferences(Preferences::default());
    studio.set_history_limit(2);
    for value in [-1.0, -4.0, -8.0] {
        studio.edit_master_db(value, Some(Gesture::Master));
    }
    studio.end_undo_gesture();
    studio.undo_or_redo(true);
    assert_eq!(studio.preferences.master_db, 0.0);
    studio.undo_or_redo(false);
    assert_eq!(studio.preferences.master_db, -8.0);
    studio.edit_master_db(-9.0, None);
    studio.edit_master_db(-11.0, None);
    studio.undo_or_redo(true);
    studio.undo_or_redo(true);
    studio.undo_or_redo(true);
    assert_eq!(studio.preferences.master_db, -8.0);
}

#[test]
fn spectrogram_analyzes_selected_source_range_in_background() {
    let mut studio = Studio::with_preferences(Preferences::default());
    let path: PathBuf = "spectrum.wav".into();
    let audio = (0..4096)
        .map(|i| {
            let signal =
                (std::f32::consts::TAU * 1500.0 * i as f32 / SAMPLE_RATE as f32).sin() * 0.5;
            [signal, -signal]
        })
        .collect();
    studio
        .audio
        .insert(path.clone(), Arc::new(Audio::new(audio)));
    let id = studio.insert_clip_at_row(Clip::new(path, 0, 0, 4096), 0, 1000);
    studio.selected = Some(id);
    studio.range = Some((1500, 3500));
    studio.run(Action::Spectrogram, &NoopDialogs);
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(2);
    while studio.pending.is_some() && std::time::Instant::now() < deadline {
        studio.poll();
        std::thread::sleep(std::time::Duration::from_millis(1));
    }
    let data = studio
        .spectrogram
        .as_ref()
        .expect("spectrogram job completes");
    assert_eq!((data.timeline_start, data.frames), (1500, 2000));
    let bin = data.columns[1]
        .iter()
        .enumerate()
        .max_by(|a, b| a.1.total_cmp(b.1))
        .unwrap()
        .0;
    assert_eq!(bin, 32);
    assert!(!studio.dirty);
}

#[test]
fn processed_clip_reopens_and_can_be_undone() -> waverust_audio::Result<()> {
    let dir = tempfile::tempdir()?;
    let dst = dir.path().join("Processed.wav");
    let source = PathBuf::from("Original.wav");
    let mut studio = Studio::with_preferences(Preferences::default());
    studio
        .audio
        .insert(source.clone(), Arc::new(Audio::new(vec![[0.25; 2]; 8000])));
    let track = studio.session.add_track("Test".into());
    let start = 90 * 60 * SAMPLE_RATE as usize;
    let id = studio
        .session
        .insert_clip(track, Clip::new(source.clone(), start, 500, 7000))
        .unwrap();
    let original = studio.clip(id).unwrap().clone();
    studio.render_clip(id, 6000, 2.0, dst.clone());
    let until = std::time::Instant::now() + std::time::Duration::from_secs(5);
    while studio.pending.is_some() && std::time::Instant::now() < until {
        std::thread::sleep(std::time::Duration::from_millis(5));
        studio.poll();
    }
    assert_eq!(studio.status, "Rendered clip ready");
    let rendered = studio.clip(id).unwrap();
    assert_eq!(
        (
            &rendered.path,
            rendered.start,
            rendered.offset,
            rendered.length
        ),
        (&dst, start, 0, 6000)
    );
    let project = dir.path().join("Long set.wave");
    storage::save(&project, &studio.session)?;
    let (loaded, audio) = storage::open(&project)?;
    assert_eq!(loaded.end(), start + 6000);
    assert_eq!(loaded.clip(id), Some(rendered));
    assert_eq!(
        audio[&dst].read_range(0..6000)?,
        studio.audio[&dst].read_range(0..6000)?
    );
    studio.run(Action::Undo, &NoopDialogs);
    assert_eq!(studio.clip(id), Some(&original));
    studio.run(Action::Redo, &NoopDialogs);
    assert_eq!(studio.clip(id), loaded.clip(id));
    Ok(())
}

#[test]
fn crossfade_two_selected_tracks_as_one_edit() {
    let mut studio = Studio::with_preferences(Preferences::default());
    let first = studio.session.add_track("Outgoing".into());
    let second = studio.session.add_track("Incoming".into());
    let a = studio
        .session
        .insert_clip(first, Clip::new("out.wav".into(), 0, 0, 100))
        .unwrap();
    let b = studio
        .session
        .insert_clip(second, Clip::new("in.wav".into(), 75, 0, 100))
        .unwrap();
    studio.pick_clips(0, Some(a), false);
    studio.pick_clips(1, Some(b), true);
    studio.crossfade_clip(studio.selected.unwrap());
    assert_eq!(studio.clip(a).unwrap().fade_out, 25);
    assert_eq!(studio.clip(b).unwrap().fade_in, 25);
    studio.run(Action::Undo, &NoopDialogs);
    assert_eq!(studio.clip(a).unwrap().fade_out, 0);
    assert_eq!(studio.clip(b).unwrap().fade_in, 0);
}

#[test]
fn selection_fade_spans_clips_and_gaps_and_survives_save() -> waverust_audio::Result<()> {
    use waverust_app::FadeSide;

    let dir = tempfile::tempdir()?;
    let source = dir.path().join("Source.wav");
    let (wav, audio) =
        storage::codec::prepare_source(&source, 16, |write| write(&[[0.25; 2]; 16]))?;
    wav.persist_new(&source)?;
    let mut studio = Studio::with_preferences(Preferences::default());
    studio.audio.insert(source.clone(), Arc::new(audio));
    let target = studio.session.add_track("Process".into());
    let reference = studio.session.add_track("Reference".into());
    studio
        .session
        .insert_clip(target, Clip::new(source.clone(), 0, 3, 5))
        .unwrap();
    let mut reversed = Clip::new(source.clone(), 6, 4, 7);
    reversed.effects.reversed = true;
    let reversed = studio.session.insert_clip(target, reversed).unwrap();
    studio
        .session
        .insert_clip(reference, Clip::new(source, 0, 0, 13))
        .unwrap();

    let render = |session: &waverust_core::Session, library: &Library| {
        let mut out = [[0.0; 2]; 13];
        Mix::new(session, library).render(0, &mut out);
        out.map(|frame| frame[0])
    };
    let original = render(&studio.session, &studio.audio);
    studio.track = Some(target);
    studio.select_range(11, 2);
    studio.fade_selection(FadeSide::In);
    let fade_in = render(&studio.session, &studio.audio);
    assert_eq!(
        fade_in.map(|sample| sample * 32.0),
        [
            16.0, 16.0, 8.0, 9.0, 10.0, 8.0, 12.0, 13.0, 14.0, 15.0, 16.0, 16.0, 16.0
        ]
    );
    studio.undo_or_redo(true);
    assert_eq!(render(&studio.session, &studio.audio), original);
    studio.track = Some(target);
    studio.select_range(2, 11);
    studio.fade_selection(FadeSide::Out);
    let fade_out = render(&studio.session, &studio.audio);
    assert_eq!(
        fade_out.map(|sample| sample * 32.0),
        [
            16.0, 16.0, 16.0, 15.0, 14.0, 8.0, 12.0, 11.0, 10.0, 9.0, 8.0, 16.0, 16.0
        ]
    );

    studio.session.split_clip(reversed, 8).unwrap();
    let project = dir.path().join("Fades.wave");
    storage::save(&project, &studio.session)?;
    let (session, library) = storage::open(&project)?;
    assert_eq!(render(&session, &library), fade_out);
    Ok(())
}

#[test]
fn track_effects_survive_reopen_and_render_only_their_own_track() -> waverust_audio::Result<()> {
    use waverust_core::model::{Dynamics, TrackEffects};

    let dir = tempfile::tempdir()?;
    let source = dir.path().join("Source.wav");
    let (wav, audio) =
        storage::codec::prepare_source(&source, 2048, |write| write(&[[0.25, -0.125]; 2048]))?;
    wav.persist_new(&source)?;
    let mut studio = Studio::with_preferences(Preferences::default());
    studio.audio.insert(source.clone(), Arc::new(audio));
    let processed = studio.session.add_track("Processed".into());
    let dry = studio.session.add_track("Dry".into());
    for id in [processed, processed, dry] {
        studio
            .session
            .insert_clip(id, Clip::new(source.clone(), 0, 0, 2048))
            .unwrap();
    }
    let effects = TrackEffects {
        dynamics: Dynamics {
            limiter: true,
            ceiling_db: -12.0,
            ..Default::default()
        },
        ..Default::default()
    };
    studio.edit_track_effects(processed, effects, false);
    assert_eq!(
        studio.session.track(dry).unwrap().effects,
        TrackEffects::default()
    );
    assert_eq!(studio.session.dynamics, Dynamics::default());
    studio.undo_or_redo(true);
    assert_eq!(
        studio.session.track(processed).unwrap().effects,
        TrackEffects::default()
    );
    studio.undo_or_redo(false);
    assert_eq!(studio.session.track(processed).unwrap().effects, effects);

    let project = dir.path().join("Track FX.wave");
    storage::save(&project, &studio.session)?;
    let (session, library) = storage::open(&project)?;
    assert_eq!(session.track(processed).unwrap().effects, effects);
    let mix = Mix::new(&session, &library);
    let path = dir.path().join("Mix.wav");
    storage::export(&path, &mix)?;
    let output = storage::decode(&path, 2048)?;
    let frame = output.read_range(1024..1025)?[0];
    let expected = 0.25 + 10.0_f32.powf(-12.0 / 20.0);
    assert!((frame[0] - expected).abs() < 0.0001);
    assert!((frame[1] + expected * 0.5).abs() < 0.0001);
    Ok(())
}

#[test]
fn clip_names_are_independent_of_audio_and_survive_split_copy_and_reopen()
-> waverust_audio::Result<()> {
    let dir = tempfile::tempdir()?;
    let source = dir.path().join("Source.wav");
    let (wav, audio) =
        storage::codec::prepare_source(&source, 32, |write| write(&[[0.25; 2]; 32]))?;
    wav.persist_new(&source)?;
    let mut studio = Studio::with_preferences(Preferences::default());
    studio.audio.insert(source.clone(), Arc::new(audio));
    let track = studio.session.add_track("Track".into());
    let first = studio
        .session
        .insert_clip(track, Clip::new(source.clone(), 0, 0, 32))
        .unwrap();
    studio.rename_clip(first, "Intro");
    studio.undo_or_redo(true);
    assert_eq!(studio.clip(first).unwrap().display_name(), "Source");
    studio.undo_or_redo(false);
    let (second, _) = studio.session.split_clip(first, 16).unwrap();
    assert_eq!(studio.clip(second).unwrap().display_name(), "Intro");
    studio.rename_clip(second, "Break");
    studio.pick_clips(0, Some(second), false);
    studio.run(Action::Copy, &NoopDialogs);
    studio.preferences.snap = false;
    studio.cursor = 32;
    studio.run(Action::Paste, &NoopDialogs);
    let project = dir.path().join("Named.wave");
    storage::save(&project, &studio.session)?;
    let (session, _) = storage::open(&project)?;
    let clips = &session.tracks[0].clips;
    assert_eq!(
        clips.iter().map(Clip::display_name).collect::<Vec<_>>(),
        ["Intro", "Break", "Break"]
    );
    assert!(clips.iter().all(|clip| clip.path == source));
    studio.rename_clip(second, "  ");
    assert_eq!(studio.clip(second).unwrap().display_name(), "Source");
    Ok(())
}

#[test]
fn merging_adjacent_cut_pieces_preserves_source_and_undo() {
    let mut studio = Studio::with_preferences(Preferences::default());
    let track = studio.session.add_track("Track".into());
    let source = PathBuf::from("Intro.wav");
    let id = studio
        .session
        .insert_clip(track, Clip::new(source.clone(), 10, 5, 64))
        .unwrap();
    let (right, _) = studio.session.split_clip(id, 42).unwrap();
    studio.pick_clips(0, Some(id), false);
    studio.pick_clips(0, Some(right), true);
    studio.run(Action::MergeClips, &NoopDialogs);
    let joined = studio.clip(id).unwrap();
    assert_eq!(
        (&joined.path, joined.start, joined.offset, joined.length),
        (&source, 10, 5, 64)
    );
    assert_eq!(studio.session.tracks[0].clips.len(), 1);
    assert!(studio.pending.is_none());
    studio.undo_or_redo(true);
    assert_eq!(studio.session.tracks[0].clips.len(), 2);
}

#[test]
fn merge_creates_internal_audio_without_a_dialog_and_reopens() -> waverust_audio::Result<()> {
    let dir = tempfile::tempdir()?;
    let project = dir.path().join("Mix.wave");
    let mut studio = Studio::with_preferences(Preferences::default());
    studio.path = Some(project.clone());
    let track = studio.session.add_track("Track".into());
    for (name, start, sample) in [("First.wav", 2, 0.25), ("Second.wav", 8, 0.5)] {
        let path = PathBuf::from(name);
        studio
            .audio
            .insert(path.clone(), Arc::new(Audio::new(vec![[sample; 2]; 4])));
        studio
            .session
            .insert_clip(track, Clip::new(path, start, 0, 4))
            .unwrap();
    }
    studio.track = Some(track);
    studio.select_range(3, 10);
    studio.run(Action::MergeClips, &NoopDialogs);
    let until = std::time::Instant::now() + std::time::Duration::from_secs(3);
    while studio.pending.is_some() && std::time::Instant::now() < until {
        std::thread::sleep(std::time::Duration::from_millis(5));
        studio.poll();
    }
    assert_eq!(studio.status, "Clips merged");
    let [clip] = studio.session.tracks[0].clips.as_slice() else {
        panic!("expected one clip")
    };
    assert_eq!((clip.start, clip.length), (2, 10));
    assert!(
        clip.path
            .starts_with(project.with_extension("wave.audio").canonicalize()?)
    );
    let dst = clip.path.clone();
    storage::save(&project, &studio.session)?;
    let (session, audio) = storage::open(&project)?;
    assert_eq!(session.tracks[0].clips[0].path, dst);
    assert_eq!(
        audio[&dst].read_range(0..10)?,
        [[0.25; 2]; 4]
            .into_iter()
            .chain([[0.0; 2]; 2])
            .chain([[0.5; 2]; 4])
            .collect::<Vec<_>>()
    );
    Ok(())
}

#[test]
fn stretch_is_editable_without_export_and_portable_project_keeps_original()
-> waverust_audio::Result<()> {
    let folder = tempfile::tempdir()?;
    let original = folder.path().join("tone.wav");
    let length = SAMPLE_RATE as usize / 4;
    let audio = Arc::new(Audio::new(
        (0..length)
            .map(|i| {
                let sample =
                    (std::f32::consts::TAU * 220.0 * i as f32 / SAMPLE_RATE as f32).sin() * 0.3;
                [sample; 2]
            })
            .collect(),
    ));
    let mut studio = Studio::with_preferences(Preferences::default());
    studio.path = Some(folder.path().join("source.wave"));
    studio.audio.insert(original.clone(), audio);
    let id = studio.insert_clip_at_row(Clip::new(original.clone(), 100, 0, length), 0, 100);
    let mut source_track = Track::new("Source".into(), 0);
    source_track
        .clips
        .push(Clip::new(original.clone(), 0, 0, length));
    storage::export(
        &original,
        &Mix::new(
            &waverust_core::Session::with_tracks(vec![source_track]),
            &studio.audio,
        ),
    )?;
    let wait = |studio: &mut Studio| {
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
        while studio.pending.is_some() && std::time::Instant::now() < deadline {
            studio.poll();
            std::thread::sleep(std::time::Duration::from_millis(1));
        }
        assert!(studio.pending.is_none());
    };
    studio.stretch_clip(id, 150.0, 3.0);
    wait(&mut studio);
    let clip = studio.session.clip(id).unwrap();
    assert_eq!(clip.length, length * 3 / 2);
    assert_eq!(clip.stretch.as_ref().unwrap().path, original);
    assert_eq!(clip.stretch.as_ref().unwrap().semitones, 3.0);
    let mut cut = clip.clone();
    let right = cut.split(clip.start + clip.length / 2).unwrap();
    assert!(cut.stretch.is_some() && right.stretch.is_some());
    assert_eq!(
        cut.stretch.as_ref().unwrap().length + right.stretch.as_ref().unwrap().length,
        length
    );
    let copy_folder = tempfile::tempdir()?;
    let copy = copy_folder.path().join("portable.wave");
    storage::project::save_portable(&copy, &studio.session)?;
    let (reopened, library) = storage::open(&copy)?;
    assert!(reopened.validate(&library));
    assert!(
        reopened
            .clip(id)
            .unwrap()
            .stretch
            .as_ref()
            .unwrap()
            .path
            .starts_with(copy_folder.path().canonicalize()?)
    );
    studio.stretch_clip(id, 100.0, 0.0);
    wait(&mut studio);
    assert_eq!(studio.session.clip(id).unwrap().length, length);
    studio.run(Action::Undo, &NoopDialogs);
    assert_eq!(studio.session.clip(id).unwrap().length, length * 3 / 2);
    studio.run(Action::Undo, &NoopDialogs);
    assert_eq!(studio.session.clip(id).unwrap().path, original);
    assert!(studio.session.clip(id).unwrap().stretch.is_none());
    Ok(())
}

#[test]
fn transient_snapping_aligns_the_attack_and_painting_does_not_duplicate() {
    let mut studio = Studio::with_preferences(Preferences::default());
    studio.preferences.snap_to_beat = false;
    studio.preferences.snap_to_clip_edges = false;
    let path = PathBuf::from("pulse.wav");
    studio
        .audio
        .insert(path.clone(), Arc::new(Audio::new(vec![[0.1; 2]; 3000])));
    let anchor = studio.insert_clip_at_row(Clip::new(path.clone(), 0, 0, 3000), 0, 0);
    studio.session.clip_mut(anchor).unwrap().transients = vec![1000];
    let sample = studio.insert_clip_at_row(Clip::new(path.clone(), 900, 0, 20), 1, 900);
    let movement = studio.plan_clip_move(sample, 0, 50, Some(100), false);
    assert_eq!(movement.guide, Some(1000));
    assert_eq!(movement.frames, 100);
    studio.paint_sample = Some(path);
    studio.preferences.snap = false;
    studio.paint_clip(1, 4000);
    let count = studio.session.tracks[1].clips.len();
    studio.paint_clip(1, 4000);
    assert_eq!(studio.session.tracks[1].clips.len(), count);
}

#[test]
fn kick_replacement_and_warp_preserve_undo_and_source() -> waverust_audio::Result<()> {
    let folder = tempfile::tempdir()?;
    let path = folder.path().join("kick.wav");
    let length = 4800;
    let mut studio = Studio::with_preferences(Preferences::default());
    studio.path = Some(folder.path().join("project.wave"));
    studio.audio.insert(
        path.clone(),
        Arc::new(Audio::new(
            (0..length)
                .map(|i| {
                    let value = (i as f32 * 0.1).sin() * 0.1;
                    [value; 2]
                })
                .collect(),
        )),
    );
    let id = studio.insert_clip_at_row(Clip::new(path.clone(), 0, 0, length), 0, 0);
    storage::export(&path, &Mix::new(&studio.session, &studio.audio))?;
    studio.session.clip_mut(id).unwrap().transients = vec![100, 2500];
    let mut reversed = studio.session.clip(id).unwrap().effects.clone();
    reversed.reversed = true;
    studio.edit_clip_effects(
        id,
        waverust_app::effects::EffectEdit::Parameters(reversed),
        None,
    );
    assert_eq!(studio.session.clip(id).unwrap().transients, [2299, 4699]);
    studio.undo_or_redo(true);
    assert_eq!(studio.session.clip(id).unwrap().transients, [100, 2500]);
    let wait = |studio: &mut Studio| {
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
        while studio.pending.is_some() && std::time::Instant::now() < deadline {
            studio.poll();
            std::thread::sleep(std::time::Duration::from_millis(1));
        }
        assert!(studio.pending.is_none());
    };
    studio.replace_kicks(id, path.clone(), true);
    wait(&mut studio);
    assert_eq!(studio.session.tracks.len(), 2);
    assert_eq!(
        studio.session.tracks[1]
            .clips
            .iter()
            .map(|clip| clip.start)
            .collect::<Vec<_>>(),
        [100, 2500]
    );
    assert!(studio.session.clip(id).unwrap().effects.silent);
    studio.undo_or_redo(true);
    assert_eq!(studio.session.tracks.len(), 1);
    assert!(!studio.session.clip(id).unwrap().effects.silent);
    use waverust_core::model::WarpMarker;
    let markers = vec![
        WarpMarker {
            source: 0,
            target: 0,
        },
        WarpMarker {
            source: 2400,
            target: 3600,
        },
        WarpMarker {
            source: 4800,
            target: 4800,
        },
    ];
    studio.warp_clip(id, markers.clone());
    wait(&mut studio);
    let clip = studio.session.clip(id).unwrap();
    assert_eq!(clip.stretch.as_ref().unwrap().warp, markers);
    assert_eq!(clip.stretch.as_ref().unwrap().path, path);
    assert!(studio.session.validate(&studio.audio));
    let save = folder.path().join("warp.wave");
    storage::save(&save, &studio.session)?;
    let (reopened, library) = storage::open(&save)?;
    assert!(reopened.validate(&library));
    studio.undo_or_redo(true);
    assert!(studio.session.clip(id).unwrap().stretch.is_none());
    Ok(())
}

#[test]
fn sample_folder_index_is_bounded_to_audio_and_skips_symlink_cycles() -> waverust_audio::Result<()>
{
    let folder = tempfile::tempdir()?;
    std::fs::write(folder.path().join("kick.WAV"), b"index only")?;
    std::fs::write(folder.path().join("notes.txt"), b"not audio")?;
    #[cfg(unix)]
    std::os::unix::fs::symlink(folder.path(), folder.path().join("cycle"))?;
    let mut studio = Studio::with_preferences(Preferences::default());
    studio.preferences.sample_folders = vec![folder.path().to_path_buf()];
    studio.scan_samples();
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
    while studio.pending.is_some() && std::time::Instant::now() < deadline {
        studio.poll();
        std::thread::sleep(std::time::Duration::from_millis(1));
    }
    assert!(studio.pending.is_none());
    assert_eq!(
        studio.sample_index,
        [folder.path().canonicalize()?.join("kick.WAV")]
    );
    Ok(())
}
