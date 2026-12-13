#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::sync::{Arc, Mutex};
use std::time::Duration;

use tokio::sync::watch;
use tokio::time::{Instant, advance, sleep};

use super::commands::pump;

type Log = Arc<Mutex<Vec<(u64, [u8; 3])>>>;

/// Runs [`pump`] at 4 Hz and logs each send with its time in milliseconds.
fn start(first: [u8; 3]) -> (watch::Sender<[u8; 3]>, Log, tokio::task::JoinHandle<()>) {
    let (latest, receiver) = watch::channel(first);
    let log: Log = Arc::default();
    let start = Instant::now();
    let sink = Arc::clone(&log);
    let task = tokio::spawn(pump(receiver, Duration::from_millis(250), move |rgb| {
        let sink = Arc::clone(&sink);
        async move {
            let at = u64::try_from(start.elapsed().as_millis()).unwrap();
            sink.lock().unwrap().push((at, rgb));
            Ok(())
        }
    }));
    (latest, log, task)
}

#[tokio::test(start_paused = true)]
async fn the_pump_sends_the_latest_color_at_the_rate() {
    let (latest, log, task) = start([1, 1, 1]);
    for step in 0..20u8 {
        latest.send_replace([step, 0, 0]);
        sleep(Duration::from_millis(50)).await;
    }
    drop(latest);
    task.await.unwrap();
    let log = log.lock().unwrap();
    let times: Vec<u64> = log.iter().map(|(at, _)| *at).collect();
    assert_eq!(times, vec![250, 500, 750, 1000]);
    assert_eq!(log.last().unwrap().1, [19, 0, 0]);
}

#[tokio::test(start_paused = true)]
async fn the_pump_sends_a_held_color_again_after_10_s() {
    let (latest, log, task) = start([9, 9, 9]);
    advance(Duration::from_millis(300)).await;
    sleep(Duration::from_secs(11)).await;
    drop(latest);
    task.await.unwrap();
    let log = log.lock().unwrap();
    assert_eq!(log.len(), 2);
    assert!(log.iter().all(|(_, rgb)| *rgb == [9, 9, 9]));
}

#[tokio::test(start_paused = true)]
async fn the_pump_stops_at_the_first_failure() {
    let (latest, receiver) = watch::channel([0, 0, 0]);
    let count = Arc::new(Mutex::new(0));
    let seen = Arc::clone(&count);
    let task = tokio::spawn(pump(receiver, Duration::from_millis(250), move |_| {
        *seen.lock().unwrap() += 1;
        async { Err("lost".to_owned()) }
    }));
    latest.send_replace([5, 5, 5]);
    task.await.unwrap();
    assert_eq!(*count.lock().unwrap(), 1);
}
