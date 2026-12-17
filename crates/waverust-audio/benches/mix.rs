use std::{hint::black_box, path::PathBuf, sync::Arc, time::Instant};
use waverust_audio::{Mix, output::BLOCK};
use waverust_core::{Audio, Clip, Library, SAMPLE_RATE, Session, Track};

const ITERATIONS: usize = 10_000;

fn main() -> waverust_audio::Result<()> {
    if std::env::args().any(|arg| arg == "--device") {
        return device_latency();
    }
    let path = PathBuf::from("benchmark.wav");
    let audio = Library::from([(path.clone(), Arc::new(Audio::new(vec![[0.01; 2]; BLOCK])))]);
    let budget = BLOCK as f64 / f64::from(SAMPLE_RATE);

    for count in [1, 8, 32, 128] {
        let session = Session::with_tracks(
            (0..count)
                .map(|index| {
                    let mut track = Track::new(format!("Track {index}"), index);
                    let mut clip = Clip::new(path.clone(), 0, 0, BLOCK);
                    clip.fade_in = BLOCK / 4;
                    clip.fade_out = BLOCK / 4;
                    track.clips.push(clip);
                    track
                })
                .collect(),
        );
        let mix = Mix::new(&session, &audio);
        let mut block = [[0.0; 2]; BLOCK];
        let mut timings = Vec::with_capacity(ITERATIONS);
        for _ in 0..ITERATIONS {
            let start = Instant::now();
            black_box(&mix).render(0, black_box(&mut block));
            timings.push(start.elapsed());
        }
        timings.sort_unstable();
        let median = timings[ITERATIONS / 2].as_secs_f64();
        let p99 = timings[ITERATIONS * 99 / 100].as_secs_f64();
        println!(
            "{count:>3} active tracks | {BLOCK} frames | median {:>7.2} us | p99 {:>7.2} us | p99 {:>5.2}% of block budget",
            median * 1e6,
            p99 * 1e6,
            100.0 * p99 / budget,
        );
    }
    Ok(())
}

fn device_latency() -> waverust_audio::Result<()> {
    use std::{thread, time::Duration};
    use waverust_audio::{AudioEngine, Output};

    let path = PathBuf::from("silent.wav");
    let audio = Library::from([(path.clone(), Arc::new(Audio::new(vec![[0.0; 2]; BLOCK])))]);
    let mut track = Track::new("Silent benchmark".into(), 0);
    track.clips.push(Clip::new(path, 0, 0, BLOCK));
    let mix = Mix::new(&Session::with_tracks(vec![track]), &audio);
    let mut output = Output::open()?;
    let started = Instant::now();
    output.play(mix, 0, true);
    let first_callback = loop {
        if let Some(error) = output.take_error() {
            return Err(error.into());
        }
        if output.position().is_some_and(|position| position > 0) {
            break started.elapsed();
        }
        if started.elapsed() > Duration::from_secs(2) {
            return Err("No device audio callback within two seconds".into());
        }
        thread::sleep(Duration::from_millis(1));
    };
    thread::sleep(Duration::from_millis(500));
    if let Some(error) = output.take_error() {
        return Err(error.into());
    }
    let stats = output.stats().ok_or("No device statistics")?;
    println!(
        "Device | first callback within {first_callback:?} | max reported device lead {:?} | {} underrun callbacks",
        stats.max_device_lead, stats.underrun_callbacks,
    );
    Ok(())
}
