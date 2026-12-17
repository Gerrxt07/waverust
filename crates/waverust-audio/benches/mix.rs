use std::{hint::black_box, path::PathBuf, sync::Arc, time::Instant};
use waverust_audio::{Mix, output::BLOCK};
use waverust_core::{Audio, Clip, Library, SAMPLE_RATE, Session, Track};

const ITERATIONS: usize = 10_000;

fn main() {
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
}
