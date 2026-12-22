//! rattle-queue — a dependency-free music queue core (built for Noor).
//!
//! Written in plain Rust (std only, zero external crates) so the logic can be
//! compiled and tested with `rustc` today, and kept compatible with the
//! Rust-like dialect used by Rattle (anthropics/rattle, research preview).
//!
//! Status: logic tested with rustc (plain Rust, std only); not yet
//! compiled/verified with the Rattle compiler.
//!
//! This is pure logic only: no audio decoding, no network, no Discord.
//! A bot (e.g. Noor) owns playback and calls [`Queue::next`] /
//! [`Queue::skip`] / [`Queue::previous`] when a track ends or a user acts.
//!
//! # Contracts note
//! Some functions carry Rattle-style `requires:` / `ensures:` lines in their
//! doc comments. These are documentation only — they are **not** proved by
//! rustc and have **not** been verified by the Rattle compiler.
//!
//! # Example
//! ```
//! // (illustrative; see examples/basic.rs for a runnable program)
//! // let mut q = rattle_queue::Queue::new();
//! // q.add(rattle_queue::Track::new("Song", "Artist", 180_000,
//! //     "https://example.invalid/song", "Pawan", rattle_queue::Source::YouTube));
//! // assert_eq!(q.next().unwrap().title, "Song");
//! ```

use std::fmt;

/// Default maximum number of tracks kept in history.
pub const DEFAULT_HISTORY_LIMIT: usize = 50;
/// Default page size for [`Queue::queue_page`].
pub const DEFAULT_PAGE_SIZE: usize = 10;
/// Default width (cells) of the bar in [`progress_bar`].
pub const DEFAULT_BAR_WIDTH: usize = 20;

/// Where a track came from. `Other` keeps the raw source name.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Source {
    YouTube,
    Spotify,
    SoundCloud,
    Bandcamp,
    Local,
    Other(String),
}

impl fmt::Display for Source {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Source::YouTube => write!(f, "YouTube"),
            Source::Spotify => write!(f, "Spotify"),
            Source::SoundCloud => write!(f, "SoundCloud"),
            Source::Bandcamp => write!(f, "Bandcamp"),
            Source::Local => write!(f, "Local"),
            Source::Other(name) => write!(f, "{}", name),
        }
    }
}

/// One track in the queue.
///
/// `duration_ms` is `None` for live streams / unknown duration; such tracks
/// format as `LIVE` (see [`format_duration_ms`]).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Track {
    pub title: String,
    pub author: String,
    pub duration_ms: Option<u64>,
    pub uri: String,
    pub requester: String,
    pub source: Source,
}

impl Track {
    /// A normal track with a known duration in milliseconds.
    pub fn new(
        title: &str,
        author: &str,
        duration_ms: u64,
        uri: &str,
        requester: &str,
        source: Source,
    ) -> Track {
        Track {
            title: title.to_string(),
            author: author.to_string(),
            duration_ms: Some(duration_ms),
            uri: uri.to_string(),
            requester: requester.to_string(),
            source,
        }
    }

    /// A live stream / track with unknown duration.
    pub fn live(title: &str, author: &str, uri: &str, requester: &str, source: Source) -> Track {
        Track {
            title: title.to_string(),
            author: author.to_string(),
            duration_ms: None,
            uri: uri.to_string(),
            requester: requester.to_string(),
            source,
        }
    }

    pub fn is_live(&self) -> bool {
        self.duration_ms.is_none()
    }

    /// `"3:45"`, `"1:02:03"`, or `"LIVE"`.
    pub fn duration_text(&self) -> String {
        format_duration_ms(self.duration_ms)
    }
}

impl fmt::Display for Track {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{} — {} [{}]",
            self.title,
            self.author,
            self.duration_text()
        )
    }
}

/// Repeat behaviour when a track finishes (see [`Queue::next`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum LoopMode {
    /// Play each track once, then stop when the queue is empty.
    #[default]
    Off,
    /// Repeat the current track forever (`skip` breaks out of it).
    Track,
    /// Finished tracks go back to the end of the queue.
    Queue,
}

/// SplitMix64 PRNG: tiny, deterministic, no crates. Used for shuffle so the
/// same seed always produces the same order (testable, reproducible).
#[derive(Debug, Clone)]
pub struct SplitMix64 {
    state: u64,
}

impl SplitMix64 {
    pub fn new(seed: u64) -> SplitMix64 {
        SplitMix64 { state: seed }
    }

    pub fn next_u64(&mut self) -> u64 {
        self.state = self.state.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.state;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    /// Uniform-enough value in `0..bound` (modulo reduction; fine for
    /// shuffling a music queue, not for cryptography).
    ///
    /// requires: `bound > 0` (returns 0 when `bound == 0`)
    /// ensures: result `< bound` whenever `bound > 0`
    pub fn next_below(&mut self, bound: usize) -> usize {
        if bound == 0 {
            return 0;
        }
        (self.next_u64() % bound as u64) as usize
    }
}

/// The music queue: upcoming tracks, the current track, history, loop mode,
/// shuffle state, and a separate autoplay (related-track) placeholder queue.
#[derive(Debug, Clone, Default)]
pub struct Queue {
    upcoming: Vec<Track>,
    current: Option<Track>,
    history: Vec<Track>,
    history_limit: usize,
    loop_mode: LoopMode,
    autoplay: bool,
    autoplay_queue: Vec<Track>,
    shuffled: bool,
    /// Snapshot of `upcoming` taken at the first shuffle, for unshuffle.
    pre_shuffle: Option<Vec<Track>>,
}

impl Queue {
    pub fn new() -> Queue {
        Queue {
            history_limit: DEFAULT_HISTORY_LIMIT,
            ..Queue::default()
        }
    }

    // ---- basic queue operations -------------------------------------------

    /// Append a track to the end of the upcoming queue.
    ///
    /// ensures: `len()` grows by exactly 1; `peek()` is unchanged unless the
    /// queue was empty.
    pub fn add(&mut self, track: Track) {
        self.upcoming.push(track);
    }

    /// Insert a track so it plays next (front of the upcoming queue).
    ///
    /// ensures: `peek()` is the inserted track; `len()` grows by exactly 1.
    pub fn add_next(&mut self, track: Track) {
        self.upcoming.insert(0, track);
    }

    /// Remove the upcoming track at `index` (0 = plays next).
    /// Returns `None` (and changes nothing) when out of range.
    ///
    /// ensures: on `Some(_)`, `len()` shrinks by exactly 1.
    pub fn remove(&mut self, index: usize) -> Option<Track> {
        if index < self.upcoming.len() {
            Some(self.upcoming.remove(index))
        } else {
            None
        }
    }

    /// Move the upcoming track at `from` to position `to`.
    /// Returns `false` (and changes nothing) when either index is out of
    /// range. Moving to the same index is a successful no-op.
    ///
    /// ensures: `len()` is unchanged; the multiset of tracks is unchanged.
    pub fn move_track(&mut self, from: usize, to: usize) -> bool {
        if from >= self.upcoming.len() || to >= self.upcoming.len() {
            return false;
        }
        if from != to {
            let track = self.upcoming.remove(from);
            self.upcoming.insert(to, track);
        }
        true
    }

    /// Clear upcoming tracks (current track, history and autoplay queue are
    /// kept; see [`Queue::clear_history`] / [`Queue::clear_autoplay`]).
    /// Also resets shuffle state.
    pub fn clear(&mut self) {
        self.upcoming.clear();
        self.shuffled = false;
        self.pre_shuffle = None;
    }

    /// Number of upcoming tracks (not counting current/history/autoplay).
    pub fn len(&self) -> usize {
        self.upcoming.len()
    }

    pub fn is_empty(&self) -> bool {
        self.upcoming.is_empty()
    }

    /// The track that will play next, without removing it.
    pub fn peek(&self) -> Option<&Track> {
        self.upcoming.first()
    }

    pub fn peek_at(&self, index: usize) -> Option<&Track> {
        self.upcoming.get(index)
    }

    /// All upcoming tracks, in play order.
    pub fn tracks(&self) -> &[Track] {
        &self.upcoming
    }

    pub fn current(&self) -> Option<&Track> {
        self.current.as_ref()
    }

    pub fn history(&self) -> &[Track] {
        &self.history
    }

    pub fn loop_mode(&self) -> LoopMode {
        self.loop_mode
    }

    pub fn set_loop_mode(&mut self, mode: LoopMode) {
        self.loop_mode = mode;
    }

    /// Total duration of upcoming tracks (live tracks count as 0).
    pub fn queue_duration_ms(&self) -> u64 {
        self.upcoming
            .iter()
            .filter_map(|t| t.duration_ms)
            .sum()
    }

    /// Upcoming duration plus the current track (live counts as 0).
    pub fn total_duration_ms(&self) -> u64 {
        self.queue_duration_ms()
            + self.current.as_ref().and_then(|t| t.duration_ms).unwrap_or(0)
    }

    // ---- history -----------------------------------------------------------

    pub fn history_limit(&self) -> usize {
        self.history_limit
    }

    /// Set the history cap (0 = keep no history). Excess oldest entries are
    /// dropped immediately.
    ///
    /// ensures: `history().len() <= limit` after the call.
    pub fn set_history_limit(&mut self, limit: usize) {
        self.history_limit = limit;
        self.trim_history();
    }

    pub fn clear_history(&mut self) {
        self.history.clear();
    }

    fn push_history(&mut self, track: Track) {
        if self.history_limit == 0 {
            return;
        }
        self.history.push(track);
        self.trim_history();
    }

    fn trim_history(&mut self) {
        while self.history.len() > self.history_limit {
            self.history.remove(0);
        }
    }

    // ---- autoplay ----------------------------------------------------------

    pub fn autoplay(&self) -> bool {
        self.autoplay
    }

    pub fn set_autoplay(&mut self, enabled: bool) {
        self.autoplay = enabled;
    }

    /// Queue a related track for autoplay. These sit in a separate list and
    /// are only consumed by [`Queue::next`] when the main queue runs out
    /// *and* autoplay is enabled. This library does not fetch related
    /// tracks itself — the caller supplies them (placeholder queue).
    pub fn add_autoplay(&mut self, track: Track) {
        self.autoplay_queue.push(track);
    }

    pub fn autoplay_len(&self) -> usize {
        self.autoplay_queue.len()
    }

    pub fn autoplay_tracks(&self) -> &[Track] {
        &self.autoplay_queue
    }

    pub fn clear_autoplay(&mut self) {
        self.autoplay_queue.clear();
    }

    // ---- playback ----------------------------------------------------------

    /// Advance to the next track (call when the current track finishes, or
    /// to start playback). Returns the new current track, or `None` when
    /// nothing is left (current becomes `None`).
    ///
    /// Loop behaviour:
    /// - `Off`: finished track goes to history.
    /// - `Track`: current track repeats; queue and history are untouched.
    /// - `Queue`: finished track goes to history *and* back to the end of
    ///   the upcoming queue.
    ///
    /// When the upcoming queue is empty and autoplay is enabled, the next
    /// track is taken from the autoplay queue instead.
    ///
    /// ensures: on `Some(t)`, `current() == Some(t)`.
    pub fn next(&mut self) -> Option<Track> {
        self.advance(false)
    }

    /// Skip the current track. Like [`Queue::next`], except it breaks out of
    /// `LoopMode::Track` (the skipped track goes to history). `LoopMode::Queue`
    /// is still respected: the skipped track is re-queued at the end.
    pub fn skip(&mut self) -> Option<Track> {
        self.advance(true)
    }

    fn advance(&mut self, force: bool) -> Option<Track> {
        if let Some(current) = self.current.take() {
            if self.loop_mode == LoopMode::Track && !force {
                // Repeat: put it straight back, touch nothing else.
                self.current = Some(current.clone());
                return Some(current);
            }
            if self.loop_mode == LoopMode::Queue {
                self.upcoming.push(current.clone());
            }
            self.push_history(current);
        }
        let next = if !self.upcoming.is_empty() {
            Some(self.upcoming.remove(0))
        } else if self.autoplay && !self.autoplay_queue.is_empty() {
            Some(self.autoplay_queue.remove(0))
        } else {
            None
        };
        self.current = next.clone();
        next
    }

    /// Go back to the most recent history track. The track that was current
    /// is pushed to the front of the upcoming queue, so `next()` returns to
    /// it. Loop mode is ignored. Returns `None` (changing nothing) when
    /// history is empty.
    ///
    /// ensures: on `Some(t)`, `current() == Some(t)` and history shrinks by 1.
    pub fn previous(&mut self) -> Option<Track> {
        let prev = self.history.pop()?;
        if let Some(current) = self.current.take() {
            self.upcoming.insert(0, current);
        }
        self.current = Some(prev.clone());
        Some(prev)
    }

    /// Stop playback: current track is dropped (not added to history).
    /// Upcoming queue and history are kept.
    pub fn stop(&mut self) {
        self.current = None;
    }

    // ---- shuffle -----------------------------------------------------------

    pub fn is_shuffled(&self) -> bool {
        self.shuffled
    }

    /// Shuffle upcoming tracks with a seeded PRNG (Fisher–Yates +
    /// SplitMix64). Deterministic: the same seed on the same queue order
    /// always gives the same result. The current track is not touched.
    ///
    /// The pre-shuffle order is snapshotted on the *first* shuffle only, so
    /// [`Queue::unshuffle`] restores the true original order even after
    /// shuffling twice.
    ///
    /// ensures: `len()` and the multiset of upcoming tracks are unchanged.
    pub fn shuffle(&mut self, seed: u64) {
        if !self.shuffled {
            self.pre_shuffle = Some(self.upcoming.clone());
        }
        let mut rng = SplitMix64::new(seed);
        let n = self.upcoming.len();
        for i in (1..n).rev() {
            let j = rng.next_below(i + 1);
            self.upcoming.swap(i, j);
        }
        self.shuffled = true;
    }

    /// Restore the original (pre-shuffle) order. Tracks removed while
    /// shuffled stay removed; tracks added while shuffled are appended at
    /// the end in their current relative order. No-op when not shuffled.
    ///
    /// ensures: `is_shuffled()` is false afterwards; `len()` is unchanged.
    pub fn unshuffle(&mut self) {
        self.shuffled = false;
        let Some(original) = self.pre_shuffle.take() else {
            return;
        };
        let mut pool = std::mem::take(&mut self.upcoming);
        let mut restored: Vec<Track> = Vec::with_capacity(pool.len());
        for track in original {
            if let Some(pos) = pool.iter().position(|t| *t == track) {
                restored.push(pool.remove(pos));
            }
        }
        restored.extend(pool);
        self.upcoming = restored;
    }

    // ---- text rendering ----------------------------------------------------

    /// One page of the queue as text (1-based `page`, clamped into range;
    /// `page_size == 0` means [`DEFAULT_PAGE_SIZE`]).
    ///
    /// ```text
    /// Queue — page 1/2 • 12 tracks • total 41:07
    /// 1. Song — Artist [3:45] requested by Pawan
    /// ```
    pub fn queue_page(&self, page: usize, page_size: usize) -> String {
        let page_size = if page_size == 0 {
            DEFAULT_PAGE_SIZE
        } else {
            page_size
        };
        if self.upcoming.is_empty() {
            return "Queue is empty.".to_string();
        }
        let total_pages = (self.upcoming.len() + page_size - 1) / page_size;
        let page = page.clamp(1, total_pages);
        let start = (page - 1) * page_size;
        let end = (start + page_size).min(self.upcoming.len());
        let mut out = format!(
            "Queue — page {}/{} • {} tracks • total {}",
            page,
            total_pages,
            self.upcoming.len(),
            format_duration_ms(Some(self.queue_duration_ms()))
        );
        for (i, track) in self.upcoming[start..end].iter().enumerate() {
            out.push_str(&format!(
                "\n{}. {} — {} [{}] requested by {}",
                start + i + 1,
                track.title,
                track.author,
                track.duration_text(),
                track.requester
            ));
        }
        out
    }

    /// Now-playing line with progress bar, e.g.
    /// `▶ Song — Artist\n[=====>--------------] 0:42 / 3:45 (18%)`.
    /// Returns `"Nothing is playing."` when there is no current track.
    pub fn now_playing_text(&self, position_ms: u64, bar_width: usize) -> String {
        match &self.current {
            None => "Nothing is playing.".to_string(),
            Some(track) => format!(
                "▶ {} — {}\n{}",
                track.title,
                track.author,
                progress_bar(position_ms, track.duration_ms, bar_width)
            ),
        }
    }
}

/// Format a duration: `None` (live) → `"LIVE"`, under an hour → `"m:ss"`,
/// otherwise → `"h:mm:ss"`. Sub-second remainder is truncated.
///
/// ensures: output is `"LIVE"` iff `duration_ms` is `None`.
pub fn format_duration_ms(duration_ms: Option<u64>) -> String {
    match duration_ms {
        None => "LIVE".to_string(),
        Some(ms) => {
            let total_secs = ms / 1000;
            let secs = total_secs % 60;
            let mins = (total_secs / 60) % 60;
            let hours = total_secs / 3600;
            if hours > 0 {
                format!("{}:{:02}:{:02}", hours, mins, secs)
            } else {
                format!("{}:{:02}", total_secs / 60, secs)
            }
        }
    }
}

/// Playback progress as a whole percent (0–100), clamped. `None` for live
/// tracks or zero duration.
pub fn progress_percent(position_ms: u64, duration_ms: Option<u64>) -> Option<u64> {
    let duration = duration_ms?;
    if duration == 0 {
        return None;
    }
    Some((position_ms.min(duration) * 100) / duration)
}

/// Text progress bar, e.g. `[=====>--------------] 0:42 / 3:45 (18%)`.
/// `width` is the number of cells inside the brackets (`0` means
/// [`DEFAULT_BAR_WIDTH`]). Position past the end clamps to 100%.
/// Live tracks render `[--------------------] 12:34 / LIVE`.
///
/// ensures: the bracketed section is exactly `width` cells wide
/// (or `DEFAULT_BAR_WIDTH` when `width == 0`).
pub fn progress_bar(position_ms: u64, duration_ms: Option<u64>, width: usize) -> String {
    let width = if width == 0 { DEFAULT_BAR_WIDTH } else { width };
    match progress_percent(position_ms, duration_ms) {
        None => format!(
            "[{}] {} / LIVE",
            "-".repeat(width),
            format_duration_ms(Some(position_ms))
        ),
        Some(percent) => {
            let filled = (percent as usize * width) / 100;
            let mut bar = String::with_capacity(width);
            for i in 0..width {
                if i < filled {
                    bar.push('=');
                } else if i == filled && percent < 100 {
                    bar.push('>');
                } else {
                    bar.push('-');
                }
            }
            format!(
                "[{}] {} / {} ({}%)",
                bar,
                format_duration_ms(Some(position_ms)),
                format_duration_ms(duration_ms),
                percent
            )
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn track(title: &str) -> Track {
        Track::new(
            title,
            "Artist",
            180_000,
            &format!("https://example.invalid/{}", title),
            "Pawan",
            Source::YouTube,
        )
    }

    fn titles(q: &Queue) -> Vec<&str> {
        q.tracks().iter().map(|t| t.title.as_str()).collect()
    }

    fn queue_of(names: &[&str]) -> Queue {
        let mut q = Queue::new();
        for name in names {
            q.add(track(name));
        }
        q
    }

    #[test]
    fn add_peek_len() {
        let mut q = Queue::new();
        assert!(q.is_empty());
        assert_eq!(q.peek(), None);
        q.add(track("A"));
        q.add(track("B"));
        assert_eq!(q.len(), 2);
        assert!(!q.is_empty());
        assert_eq!(q.peek().unwrap().title, "A");
        assert_eq!(q.peek_at(1).unwrap().title, "B");
        assert_eq!(q.peek_at(2), None);
    }

    #[test]
    fn add_next_plays_first() {
        let mut q = queue_of(&["A", "B"]);
        q.add_next(track("X"));
        assert_eq!(titles(&q), vec!["X", "A", "B"]);
        assert_eq!(q.next().unwrap().title, "X");
    }

    #[test]
    fn remove_middle_and_out_of_range() {
        let mut q = queue_of(&["A", "B", "C"]);
        assert_eq!(q.remove(1).unwrap().title, "B");
        assert_eq!(titles(&q), vec!["A", "C"]);
        assert_eq!(q.remove(5), None);
        assert_eq!(q.len(), 2);
        assert_eq!(q.remove(0).unwrap().title, "A");
        assert_eq!(q.remove(0).unwrap().title, "C");
        assert_eq!(q.remove(0), None);
    }

    #[test]
    fn move_track_reorders() {
        let mut q = queue_of(&["A", "B", "C", "D"]);
        assert!(q.move_track(0, 2));
        assert_eq!(titles(&q), vec!["B", "C", "A", "D"]);
        assert!(q.move_track(3, 0));
        assert_eq!(titles(&q), vec!["D", "B", "C", "A"]);
    }

    #[test]
    fn move_track_edge_cases() {
        let mut q = queue_of(&["A", "B"]);
        assert!(q.move_track(1, 1)); // same index: ok no-op
        assert_eq!(titles(&q), vec!["A", "B"]);
        assert!(!q.move_track(0, 2)); // to out of range
        assert!(!q.move_track(2, 0)); // from out of range
        assert_eq!(titles(&q), vec!["A", "B"]);
        let mut empty = Queue::new();
        assert!(!empty.move_track(0, 0));
    }

    #[test]
    fn clear_keeps_current_and_history() {
        let mut q = queue_of(&["A", "B", "C"]);
        q.next(); // A playing
        q.next(); // B playing, A in history
        q.clear();
        assert!(q.is_empty());
        assert_eq!(q.current().unwrap().title, "B");
        assert_eq!(q.history().len(), 1);
    }

    #[test]
    fn next_off_plays_through_and_stops() {
        let mut q = queue_of(&["A", "B"]);
        assert_eq!(q.next().unwrap().title, "A");
        assert_eq!(q.current().unwrap().title, "A");
        assert_eq!(q.next().unwrap().title, "B");
        assert_eq!(q.next(), None);
        assert_eq!(q.current(), None);
        assert_eq!(q.history().len(), 2);
    }

    #[test]
    fn loop_track_repeats_until_skip() {
        let mut q = queue_of(&["A", "B"]);
        q.set_loop_mode(LoopMode::Track);
        assert_eq!(q.next().unwrap().title, "A");
        assert_eq!(q.next().unwrap().title, "A"); // repeat
        assert_eq!(q.next().unwrap().title, "A");
        assert_eq!(q.len(), 1); // B untouched
        assert!(q.history().is_empty());
        assert_eq!(q.skip().unwrap().title, "B"); // skip breaks the loop
        assert_eq!(q.history().len(), 1);
    }

    #[test]
    fn loop_queue_requeues_finished_track() {
        let mut q = queue_of(&["A", "B"]);
        q.set_loop_mode(LoopMode::Queue);
        assert_eq!(q.next().unwrap().title, "A");
        assert_eq!(q.next().unwrap().title, "B");
        assert_eq!(titles(&q), vec!["A"]); // A went to the back
        assert_eq!(q.next().unwrap().title, "A");
        assert_eq!(titles(&q), vec!["B"]);
    }

    #[test]
    fn loop_queue_single_track_repeats() {
        let mut q = queue_of(&["A"]);
        q.set_loop_mode(LoopMode::Queue);
        assert_eq!(q.next().unwrap().title, "A");
        assert_eq!(q.next().unwrap().title, "A");
        assert_eq!(q.next().unwrap().title, "A");
    }

    #[test]
    fn skip_respects_loop_queue() {
        let mut q = queue_of(&["A", "B"]);
        q.set_loop_mode(LoopMode::Queue);
        q.next();
        assert_eq!(q.skip().unwrap().title, "B");
        assert_eq!(titles(&q), vec!["A"]);
    }

    #[test]
    fn previous_walks_history_back() {
        let mut q = queue_of(&["A", "B", "C"]);
        q.next();
        q.next();
        q.next(); // C playing, history [A, B]
        assert_eq!(q.previous().unwrap().title, "B");
        assert_eq!(q.current().unwrap().title, "B");
        assert_eq!(q.peek().unwrap().title, "C"); // C pushed back to front
        assert_eq!(q.previous().unwrap().title, "A");
        assert_eq!(q.previous(), None); // history exhausted
        assert_eq!(q.current().unwrap().title, "A"); // unchanged
        // next() returns towards C again
        assert_eq!(q.next().unwrap().title, "B");
    }

    #[test]
    fn previous_with_empty_history_is_noop() {
        let mut q = queue_of(&["A"]);
        assert_eq!(q.previous(), None);
        q.next();
        assert_eq!(q.previous(), None);
        assert_eq!(q.current().unwrap().title, "A");
    }

    #[test]
    fn history_limit_drops_oldest() {
        let mut q = queue_of(&["A", "B", "C", "D", "E"]);
        q.set_history_limit(2);
        while q.next().is_some() {}
        let hist: Vec<&str> = q.history().iter().map(|t| t.title.as_str()).collect();
        assert_eq!(hist, vec!["D", "E"]);
    }

    #[test]
    fn history_limit_zero_keeps_nothing() {
        let mut q = queue_of(&["A", "B"]);
        q.set_history_limit(0);
        q.next();
        q.next();
        q.next();
        assert!(q.history().is_empty());
        assert_eq!(q.previous(), None);
    }

    #[test]
    fn shrinking_history_limit_trims_immediately() {
        let mut q = queue_of(&["A", "B", "C", "D"]);
        q.next();
        q.next();
        q.next();
        q.next(); // history [A, B, C]
        assert_eq!(q.history().len(), 3);
        q.set_history_limit(1);
        assert_eq!(q.history().len(), 1);
        assert_eq!(q.history()[0].title, "C");
    }

    #[test]
    fn shuffle_same_seed_same_order() {
        let names = ["A", "B", "C", "D", "E", "F", "G", "H"];
        let mut q1 = queue_of(&names);
        let mut q2 = queue_of(&names);
        q1.shuffle(42);
        q2.shuffle(42);
        assert_eq!(titles(&q1), titles(&q2));
        assert!(q1.is_shuffled());
        // still the same set of tracks
        let mut sorted = titles(&q1);
        sorted.sort();
        assert_eq!(sorted, names.to_vec());
    }

    #[test]
    fn shuffle_different_seed_usually_differs() {
        let names = ["A", "B", "C", "D", "E", "F", "G", "H", "I", "J"];
        let mut q1 = queue_of(&names);
        let mut q2 = queue_of(&names);
        q1.shuffle(1);
        q2.shuffle(2);
        assert_ne!(titles(&q1), titles(&q2));
    }

    #[test]
    fn unshuffle_restores_original_order() {
        let names = ["A", "B", "C", "D", "E", "F"];
        let mut q = queue_of(&names);
        q.shuffle(7);
        q.shuffle(99); // second shuffle keeps first snapshot
        q.unshuffle();
        assert_eq!(titles(&q), names.to_vec());
        assert!(!q.is_shuffled());
        q.unshuffle(); // no-op when not shuffled
        assert_eq!(titles(&q), names.to_vec());
    }

    #[test]
    fn unshuffle_with_add_and_remove_while_shuffled() {
        let mut q = queue_of(&["A", "B", "C", "D"]);
        q.shuffle(3);
        q.add(track("Z")); // added while shuffled -> appended at end
        let removed = q.remove(0).unwrap(); // some track removed
        q.unshuffle();
        let result = titles(&q);
        assert_eq!(result.len(), 4);
        assert_eq!(result[3], "Z");
        assert!(!result.contains(&removed.title.as_str()));
        // remaining originals keep original relative order
        let originals: Vec<&str> = result[..3].to_vec();
        let expected: Vec<&str> = ["A", "B", "C", "D"]
            .into_iter()
            .filter(|n| *n != removed.title.as_str())
            .collect();
        assert_eq!(originals, expected);
    }

    #[test]
    fn shuffle_does_not_touch_current() {
        let mut q = queue_of(&["A", "B", "C", "D"]);
        q.next(); // A playing
        q.shuffle(5);
        assert_eq!(q.current().unwrap().title, "A");
        assert_eq!(q.len(), 3);
    }

    #[test]
    fn prng_is_deterministic() {
        let mut a = SplitMix64::new(123);
        let mut b = SplitMix64::new(123);
        for _ in 0..100 {
            assert_eq!(a.next_u64(), b.next_u64());
        }
        let mut c = SplitMix64::new(124);
        let mut a2 = SplitMix64::new(123);
        assert_ne!(a2.next_u64(), c.next_u64());
        assert_eq!(SplitMix64::new(1).next_below(0), 0);
        let mut d = SplitMix64::new(9);
        for _ in 0..100 {
            assert!(d.next_below(7) < 7);
        }
    }

    #[test]
    fn autoplay_only_when_enabled_and_queue_empty() {
        let mut q = queue_of(&["A"]);
        q.add_autoplay(track("R1"));
        q.add_autoplay(track("R2"));
        assert_eq!(q.autoplay_len(), 2);
        assert_eq!(q.next().unwrap().title, "A");
        assert_eq!(q.next(), None); // autoplay off by default
        assert_eq!(q.autoplay_len(), 2); // untouched

        let mut q2 = queue_of(&["A"]);
        q2.set_autoplay(true);
        q2.add_autoplay(track("R1"));
        assert_eq!(q2.next().unwrap().title, "A"); // main queue first
        assert_eq!(q2.next().unwrap().title, "R1"); // then autoplay
        assert_eq!(q2.next(), None);
        assert_eq!(q2.autoplay_len(), 0);
    }

    #[test]
    fn format_duration_variants() {
        assert_eq!(format_duration_ms(None), "LIVE");
        assert_eq!(format_duration_ms(Some(0)), "0:00");
        assert_eq!(format_duration_ms(Some(5_000)), "0:05");
        assert_eq!(format_duration_ms(Some(65_000)), "1:05");
        assert_eq!(format_duration_ms(Some(225_999)), "3:45"); // truncates ms
        assert_eq!(format_duration_ms(Some(3_599_000)), "59:59");
        assert_eq!(format_duration_ms(Some(3_600_000)), "1:00:00");
        assert_eq!(format_duration_ms(Some(3_723_000)), "1:02:03");
        assert_eq!(format_duration_ms(Some(36_000_000)), "10:00:00");
    }

    #[test]
    fn live_track_formatting() {
        let t = Track::live("Stream", "DJ", "https://example.invalid/live", "Pawan", Source::YouTube);
        assert!(t.is_live());
        assert_eq!(t.duration_text(), "LIVE");
        assert_eq!(format!("{}", t), "Stream — DJ [LIVE]");
    }

    #[test]
    fn progress_bar_and_percent() {
        assert_eq!(progress_percent(0, Some(200_000)), Some(0));
        assert_eq!(progress_percent(100_000, Some(200_000)), Some(50));
        assert_eq!(progress_percent(999_999, Some(200_000)), Some(100)); // clamped
        assert_eq!(progress_percent(10_000, None), None);
        assert_eq!(progress_percent(10_000, Some(0)), None);

        let bar = progress_bar(42_000, Some(225_000), 20);
        assert_eq!(bar, "[===>----------------] 0:42 / 3:45 (18%)");
        let done = progress_bar(225_000, Some(225_000), 10);
        assert_eq!(done, "[==========] 3:45 / 3:45 (100%)");
        let start = progress_bar(0, Some(60_000), 10);
        assert_eq!(start, "[>---------] 0:00 / 1:00 (0%)");
        let live = progress_bar(754_000, None, 10);
        assert_eq!(live, "[----------] 12:34 / LIVE");
        // width 0 falls back to the default width
        let default_width = progress_bar(0, Some(60_000), 0);
        assert_eq!(default_width.matches('-').count(), DEFAULT_BAR_WIDTH - 1);
    }

    #[test]
    fn queue_page_listing() {
        let mut q = Queue::new();
        for i in 1..=12 {
            q.add(track(&format!("Song{}", i)));
        }
        let page1 = q.queue_page(1, 10);
        assert!(page1.starts_with("Queue — page 1/2 • 12 tracks • total 36:00"));
        assert!(page1.contains("1. Song1 — Artist [3:00] requested by Pawan"));
        assert!(page1.contains("10. Song10"));
        assert!(!page1.contains("11. Song11"));
        let page2 = q.queue_page(2, 10);
        assert!(page2.contains("11. Song11"));
        assert!(page2.contains("12. Song12"));
        // out-of-range page clamps; page_size 0 uses the default
        assert_eq!(q.queue_page(99, 10), page2);
        assert_eq!(q.queue_page(0, 0), q.queue_page(1, DEFAULT_PAGE_SIZE));
        assert_eq!(Queue::new().queue_page(1, 10), "Queue is empty.");
    }

    #[test]
    fn total_duration_counts() {
        let mut q = queue_of(&["A", "B"]); // 3:00 each
        q.add(Track::live("L", "DJ", "u", "Pawan", Source::Other("Radio".into())));
        assert_eq!(q.queue_duration_ms(), 360_000);
        q.next();
        assert_eq!(q.queue_duration_ms(), 180_000);
        assert_eq!(q.total_duration_ms(), 360_000);
        assert_eq!(format!("{}", Source::Other("Radio".into())), "Radio");
    }

    #[test]
    fn now_playing_text() {
        let mut q = queue_of(&["A"]);
        assert_eq!(q.now_playing_text(0, 20), "Nothing is playing.");
        q.next();
        let text = q.now_playing_text(90_000, 10);
        assert_eq!(text, "▶ A — Artist\n[=====>----] 1:30 / 3:00 (50%)");
        q.stop();
        assert_eq!(q.current(), None);
        assert_eq!(q.now_playing_text(0, 20), "Nothing is playing.");
    }
}
