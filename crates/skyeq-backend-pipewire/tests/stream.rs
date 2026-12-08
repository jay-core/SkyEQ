//! Runs a real PipeWire stream. Ignored by default because it needs a running
//! PipeWire; run it with `cargo test -p skyeq-backend-pipewire -- --ignored`.
//! It plays silence, so nothing is heard.

use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use skyeq_backend_pipewire::{MAX_FRAMES, play};

#[test]
#[ignore = "needs a running PipeWire; plays 1 s of silence"]
fn a_silent_stream_runs_and_stops() {
    let samples = Arc::new(AtomicU64::new(0));
    let calls = Arc::new(AtomicU64::new(0));
    let largest = Arc::new(AtomicU64::new(0));
    let (count, called, most) = (
        Arc::clone(&samples),
        Arc::clone(&calls),
        Arc::clone(&largest),
    );
    let playback = play("SkyEQ test (silence)", 48_000, None, move |out| {
        out.fill(0.0);
        let n = u64::try_from(out.len()).unwrap();
        count.fetch_add(n, Ordering::Relaxed);
        called.fetch_add(1, Ordering::Relaxed);
        most.fetch_max(n, Ordering::Relaxed);
    })
    .unwrap();
    std::thread::sleep(Duration::from_millis(1000));
    playback.stop();
    let asked = samples.load(Ordering::Relaxed);
    assert!(asked > 0, "PipeWire asked for samples");
    assert!(largest.load(Ordering::Relaxed) <= u64::try_from(2 * MAX_FRAMES).unwrap());
    let after = samples.load(Ordering::Relaxed);
    std::thread::sleep(Duration::from_millis(100));
    assert_eq!(
        samples.load(Ordering::Relaxed),
        after,
        "nothing runs after stop"
    );
    println!(
        "PipeWire asked for {} frames in 1 s, in {} calls of at most {} frames",
        asked / 2,
        calls.load(Ordering::Relaxed),
        largest.load(Ordering::Relaxed) / 2
    );
}
