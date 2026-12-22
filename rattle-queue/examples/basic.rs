// Runnable example. With plain rustc (no Cargo):
//   rustc --edition 2021 --crate-type rlib --crate-name rattle_queue src/lib.rs -o /tmp/librattle_queue.rlib
//   rustc --edition 2021 examples/basic.rs --extern rattle_queue=/tmp/librattle_queue.rlib -o /tmp/rattle-queue-basic
//   /tmp/rattle-queue-basic

use rattle_queue::{LoopMode, Queue, Source, Track};

fn main() {
    let mut queue = Queue::new();
    queue.add(Track::new(
        "Midnight Drive",
        "Neon Coast",
        225_000,
        "https://example.invalid/midnight-drive",
        "Pawan",
        Source::YouTube,
    ));
    queue.add(Track::new(
        "Monsoon Rain",
        "Asha Verma",
        187_000,
        "https://example.invalid/monsoon-rain",
        "Pawan",
        Source::Spotify,
    ));
    queue.add(Track::live(
        "Lo-fi Radio",
        "Chill Desk",
        "https://example.invalid/lofi-radio",
        "Pawan",
        Source::YouTube,
    ));
    queue.add_next(Track::new(
        "Play Me First",
        "Queue Jumpers",
        154_000,
        "https://example.invalid/play-me-first",
        "Pawan",
        Source::SoundCloud,
    ));

    println!("{}", queue.queue_page(1, 10));

    let now = queue.next().expect("queue is not empty");
    println!("\nNow playing: {}", now);
    println!("{}", queue.now_playing_text(42_000, 20));

    // Loop the whole queue, then skip: the skipped track goes to the back.
    queue.set_loop_mode(LoopMode::Queue);
    let skipped_to = queue.skip().expect("a next track exists");
    println!("\nSkipped to: {}", skipped_to);
    println!("{}", queue.queue_page(1, 10));

    // Deterministic shuffle: same seed, same order, every run.
    queue.shuffle(42);
    println!("\nAfter shuffle(seed=42):");
    println!("{}", queue.queue_page(1, 10));
    queue.unshuffle();
    println!("\nAfter unshuffle (original order restored):");
    println!("{}", queue.queue_page(1, 10));

    // Autoplay: related tracks supplied by the caller, used when the
    // main queue runs out.
    queue.set_loop_mode(LoopMode::Off);
    queue.set_autoplay(true);
    queue.add_autoplay(Track::new(
        "Related Track",
        "Autoplay Band",
        201_000,
        "https://example.invalid/related",
        "Autoplay",
        Source::YouTube,
    ));
    while let Some(track) = queue.next() {
        println!("Playing: {}", track);
    }
    println!("Queue finished. History holds {} tracks.", queue.history().len());
}
