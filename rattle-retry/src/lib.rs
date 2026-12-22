//! rattle-retry — a dependency-free retry policy calculator.
//!
//! Written in plain Rust (std only, zero external crates) so the logic can be
//! compiled and tested with `rustc` today, and kept compatible with the
//! Rust-like dialect used by Rattle (anthropics/rattle, research preview).
//!
//! Status: logic tested with rustc (plain Rust, std only); not yet
//! compiled/verified with the Rattle compiler.
//!
//! # No sleeping here
//! This library **never sleeps, spawns threads, reads a clock, or performs
//! I/O**. It only calculates: how long to wait before the next attempt
//! ([`RetryPolicy::delay_for_attempt`]) and whether another attempt is
//! allowed at all ([`RetryPolicy::should_retry`] /
//! [`RetryPolicy::decide`]). The caller owns the actual waiting
//! (`std::thread::sleep`, an async timer, a scheduler, ...) and the clock
//! that produces `elapsed_ms`.
//!
//! # Attempt numbering
//! `attempt` is the 1-based number of the attempt that just failed
//! (equivalently: how many attempts have been made so far). Attempt `0` is
//! clamped to `1`. `max_attempts` counts total tries including the first,
//! so a policy with `max_attempts = 5` allows at most 4 retries / delays.
//!
//! # Contracts note
//! Some functions carry Rattle-style `requires:` / `ensures:` lines in their
//! doc comments. These are documentation only — they are **not** proved by
//! rustc and have **not** been verified by the Rattle compiler.
//!
//! # Example
//! ```
//! // (illustrative; see examples/basic.rs for a runnable program)
//! // let policy = rattle_retry::RetryPolicy::new(5, 100); // exact, no jitter
//! // assert_eq!(policy.delay_for_attempt(1), 100);
//! // assert_eq!(policy.delay_for_attempt(2), 200);
//! ```

use std::fmt;

/// Classification of a failure, deciding whether a retry makes sense.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ErrorKind {
    /// Temporary failure (timeout, connection reset, HTTP 5xx, ...).
    /// Retrying after backoff may succeed.
    Transient,
    /// Failure that retrying cannot fix (bad request, auth, not found).
    /// Never retried, regardless of remaining attempts or deadline.
    Permanent,
    /// Rate limited (e.g. HTTP 429). `retry_after_ms`, when present, is the
    /// server-supplied wait and **overrides** the computed backoff delay
    /// (including the `max_delay_ms` cap — the server asked for that wait).
    /// The policy deadline still applies on top of it.
    RateLimited { retry_after_ms: Option<u64> },
}

impl ErrorKind {
    /// Convenience constructor: rate limited without a server hint.
    pub fn rate_limited() -> ErrorKind {
        ErrorKind::RateLimited {
            retry_after_ms: None,
        }
    }

    /// Convenience constructor: rate limited with a server `Retry-After`.
    pub fn rate_limited_after(retry_after_ms: u64) -> ErrorKind {
        ErrorKind::RateLimited {
            retry_after_ms: Some(retry_after_ms),
        }
    }

    /// Whether this kind of failure may be retried at all.
    pub fn is_retryable(&self) -> bool {
        !matches!(self, ErrorKind::Permanent)
    }

    /// Classify an HTTP status code.
    ///
    /// `429` -> [`ErrorKind::RateLimited`] (carrying `retry_after_ms`),
    /// `408` and `5xx` -> [`ErrorKind::Transient`], everything else
    /// (including other `4xx`, and success codes that should not be
    /// retried) -> [`ErrorKind::Permanent`].
    ///
    /// requires: true
    /// ensures: result.is_retryable() == (status == 408 || status == 429 || status >= 500)
    pub fn from_http_status(status: u16, retry_after_ms: Option<u64>) -> ErrorKind {
        match status {
            429 => ErrorKind::RateLimited { retry_after_ms },
            408 => ErrorKind::Transient,
            500..=599 => ErrorKind::Transient,
            _ => ErrorKind::Permanent,
        }
    }
}

impl fmt::Display for ErrorKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ErrorKind::Transient => write!(f, "transient"),
            ErrorKind::Permanent => write!(f, "permanent"),
            ErrorKind::RateLimited {
                retry_after_ms: Some(ms),
            } => write!(f, "rate-limited (retry after {} ms)", ms),
            ErrorKind::RateLimited {
                retry_after_ms: None,
            } => write!(f, "rate-limited"),
        }
    }
}

/// Why a retry was refused. Returned inside [`RetryDecision::Stop`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StopReason {
    /// `attempt >= max_attempts`: no tries left.
    MaxAttemptsReached,
    /// The error kind is [`ErrorKind::Permanent`].
    PermanentError,
    /// Waiting the next delay would exceed the policy deadline
    /// (`elapsed_ms + delay > deadline_ms`), or it already passed.
    DeadlineExceeded,
}

impl fmt::Display for StopReason {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            StopReason::MaxAttemptsReached => write!(f, "max attempts reached"),
            StopReason::PermanentError => write!(f, "permanent error"),
            StopReason::DeadlineExceeded => write!(f, "deadline exceeded"),
        }
    }
}

/// The full decision after a failed attempt. [`RetryPolicy::should_retry`]
/// is the boolean shortcut over this.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RetryDecision {
    /// Retry after waiting `delay_ms` (the caller sleeps). `next_attempt`
    /// is the 1-based number of the upcoming try.
    Retry { delay_ms: u64, next_attempt: u32 },
    /// Do not retry; `reason` says why.
    Stop { reason: StopReason },
}

impl RetryDecision {
    pub fn should_retry(&self) -> bool {
        matches!(self, RetryDecision::Retry { .. })
    }

    /// The delay to wait, or `None` when stopping.
    pub fn delay_ms(&self) -> Option<u64> {
        match self {
            RetryDecision::Retry { delay_ms, .. } => Some(*delay_ms),
            RetryDecision::Stop { .. } => None,
        }
    }
}

/// Exponential-backoff retry policy. Pure data + pure functions.
///
/// Defaults ([`RetryPolicy::default`]): 5 total attempts, 100 ms base delay
/// doubling each time, capped at 5_000 ms, ±20% deterministic jitter
/// (seed 0), no deadline.
///
/// Invalid values are not panicked on: calculations sanitize them
/// (multiplier `< 1.0` or non-finite acts as `1.0`, jitter is clamped to
/// `0.0..=1.0`, `base_delay_ms > max_delay_ms` is capped by the max).
/// Call [`RetryPolicy::validate`] to detect such misconfiguration.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RetryPolicy {
    /// Total tries including the first. `1` means "never retry".
    pub max_attempts: u32,
    /// Delay after the first failed attempt, before jitter, in ms.
    pub base_delay_ms: u64,
    /// Hard cap for any computed (non-`Retry-After`) delay, in ms.
    pub max_delay_ms: u64,
    /// Growth factor per attempt. `2.0` doubles, `1.0` is constant.
    pub multiplier: f64,
    /// Jitter width as a fraction of the delay: `0.2` means the actual
    /// delay lands in `[0.8 * delay, 1.2 * delay]` (then capped).
    /// `0.0` disables jitter and delays are exact.
    pub jitter_fraction: f64,
    /// Seed for deterministic jitter. Same seed + same attempt always
    /// gives the same delay, on every run and every machine. Change the
    /// seed per client/operation to spread retries out; this is not a
    /// cryptographic random source.
    pub jitter_seed: u64,
    /// Optional overall budget in ms, measured by the caller from the
    /// first attempt. A retry is refused when
    /// `elapsed_ms + next_delay > deadline_ms`.
    pub deadline_ms: Option<u64>,
}

impl Default for RetryPolicy {
    fn default() -> RetryPolicy {
        RetryPolicy {
            max_attempts: 5,
            base_delay_ms: 100,
            max_delay_ms: 5_000,
            multiplier: 2.0,
            jitter_fraction: 0.2,
            jitter_seed: 0,
            deadline_ms: None,
        }
    }
}

impl RetryPolicy {
    /// A policy with the given attempt budget and base delay, no jitter
    /// (exact delays), doubling, capped at 30_000 ms, no deadline.
    pub fn new(max_attempts: u32, base_delay_ms: u64) -> RetryPolicy {
        RetryPolicy {
            max_attempts,
            base_delay_ms,
            max_delay_ms: 30_000,
            multiplier: 2.0,
            jitter_fraction: 0.0,
            jitter_seed: 0,
            deadline_ms: None,
        }
    }

    pub fn with_max_delay_ms(mut self, max_delay_ms: u64) -> RetryPolicy {
        self.max_delay_ms = max_delay_ms;
        self
    }

    pub fn with_multiplier(mut self, multiplier: f64) -> RetryPolicy {
        self.multiplier = multiplier;
        self
    }

    /// Enable deterministic jitter: `fraction` in `0.0..=1.0`, plus seed.
    pub fn with_jitter(mut self, fraction: f64, seed: u64) -> RetryPolicy {
        self.jitter_fraction = fraction;
        self.jitter_seed = seed;
        self
    }

    pub fn with_deadline_ms(mut self, deadline_ms: u64) -> RetryPolicy {
        self.deadline_ms = Some(deadline_ms);
        self
    }

    /// Report configuration problems instead of silently sanitizing them.
    /// An empty result means the policy is well-formed.
    pub fn validate(&self) -> Vec<&'static str> {
        let mut problems = Vec::new();
        if self.max_attempts == 0 {
            problems.push("max_attempts must be at least 1");
        }
        if self.max_delay_ms == 0 {
            problems.push("max_delay_ms must be greater than 0");
        }
        if self.base_delay_ms > self.max_delay_ms {
            problems.push("base_delay_ms exceeds max_delay_ms (delays will be capped)");
        }
        if !self.multiplier.is_finite() || self.multiplier < 1.0 {
            problems.push("multiplier must be finite and at least 1.0");
        }
        if !self.jitter_fraction.is_finite()
            || self.jitter_fraction < 0.0
            || self.jitter_fraction > 1.0
        {
            problems.push("jitter_fraction must be within 0.0..=1.0");
        }
        if self.deadline_ms == Some(0) {
            problems.push("deadline_ms must be greater than 0 when set");
        }
        problems
    }

    fn effective_multiplier(&self) -> f64 {
        if self.multiplier.is_finite() && self.multiplier >= 1.0 {
            self.multiplier
        } else {
            1.0
        }
    }

    fn effective_jitter(&self) -> f64 {
        if self.jitter_fraction.is_finite() {
            self.jitter_fraction.clamp(0.0, 1.0)
        } else {
            0.0
        }
    }

    /// The un-jittered exponential delay after failed `attempt` (1-based,
    /// `0` clamps to `1`): `base * multiplier^(attempt-1)`, rounded to the
    /// nearest ms and capped at `max_delay_ms`.
    ///
    /// requires: true
    /// ensures: result <= self.max_delay_ms
    pub fn base_delay_for_attempt(&self, attempt: u32) -> u64 {
        let attempt = attempt.max(1);
        let grown = self.base_delay_ms as f64
            * self
                .effective_multiplier()
                .powf((attempt - 1) as f64);
        if !grown.is_finite() || grown >= self.max_delay_ms as f64 {
            self.max_delay_ms
        } else {
            (grown.round() as u64).min(self.max_delay_ms)
        }
    }

    /// Deterministic unit value in `[0.0, 1.0)` from seed + attempt
    /// (SplitMix64 finalizer; stable across runs/platforms).
    fn jitter_unit(&self, attempt: u32) -> f64 {
        let mut z = self
            .jitter_seed
            .wrapping_add((attempt.max(1) as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15));
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^= z >> 31;
        // Top 53 bits -> [0, 1), exactly representable in f64.
        (z >> 11) as f64 / (1u64 << 53) as f64
    }

    /// Delay to wait after failed `attempt` (1-based, `0` clamps to `1`)
    /// before trying again: exponential backoff, capped, with
    /// deterministic seeded jitter applied.
    ///
    /// With `jitter_fraction = f > 0` the result lies in
    /// `[base_delay * (1 - f), base_delay * (1 + f)]` and never exceeds
    /// `max_delay_ms`. With `f = 0` it equals
    /// [`RetryPolicy::base_delay_for_attempt`] exactly.
    ///
    /// This only *calculates* the delay; the caller sleeps.
    ///
    /// requires: true
    /// ensures: result <= self.max_delay_ms
    /// ensures: self.jitter_fraction == 0.0 ==> result == self.base_delay_for_attempt(attempt)
    pub fn delay_for_attempt(&self, attempt: u32) -> u64 {
        let base = self.base_delay_for_attempt(attempt);
        let f = self.effective_jitter();
        if f == 0.0 || base == 0 {
            return base;
        }
        let factor = (1.0 - f) + 2.0 * f * self.jitter_unit(attempt);
        ((base as f64 * factor).round() as u64).min(self.max_delay_ms)
    }

    /// Delay for a specific failure, or `None` if it must not be retried.
    ///
    /// A rate-limit `retry_after_ms` overrides the computed backoff
    /// entirely (even above `max_delay_ms`); without one, rate limiting
    /// uses normal backoff. Permanent errors return `None`.
    ///
    /// requires: true
    /// ensures: kind == ErrorKind::Permanent ==> result.is_none()
    pub fn delay_for_error(&self, attempt: u32, kind: ErrorKind) -> Option<u64> {
        match kind {
            ErrorKind::Permanent => None,
            ErrorKind::RateLimited {
                retry_after_ms: Some(ms),
            } => Some(ms),
            ErrorKind::Transient | ErrorKind::RateLimited { .. } => {
                Some(self.delay_for_attempt(attempt))
            }
        }
    }

    /// Full decision after failed `attempt` (1-based) with `elapsed_ms`
    /// already spent since the first attempt.
    ///
    /// Stops, in this order, when: the error is permanent, no attempts
    /// remain (`attempt >= max_attempts`), or waiting the next delay
    /// would exceed `deadline_ms` (when set). Landing exactly on the
    /// deadline (`elapsed + delay == deadline`) is allowed.
    ///
    /// requires: true
    /// ensures: kind == ErrorKind::Permanent ==> !result.should_retry()
    /// ensures: attempt >= self.max_attempts ==> !result.should_retry()
    pub fn decide(&self, attempt: u32, elapsed_ms: u64, kind: ErrorKind) -> RetryDecision {
        let attempt = attempt.max(1);
        let delay_ms = match self.delay_for_error(attempt, kind) {
            Some(delay) => delay,
            None => {
                return RetryDecision::Stop {
                    reason: StopReason::PermanentError,
                }
            }
        };
        if attempt >= self.max_attempts {
            return RetryDecision::Stop {
                reason: StopReason::MaxAttemptsReached,
            };
        }
        if let Some(deadline) = self.deadline_ms {
            if elapsed_ms.saturating_add(delay_ms) > deadline {
                return RetryDecision::Stop {
                    reason: StopReason::DeadlineExceeded,
                };
            }
        }
        RetryDecision::Retry {
            delay_ms,
            next_attempt: attempt + 1,
        }
    }

    /// Boolean shortcut over [`RetryPolicy::decide`]: may another attempt
    /// be made after failed `attempt`, given `elapsed_ms` so far and the
    /// failure `kind`? Use `decide` when you also need the delay/reason.
    pub fn should_retry(&self, attempt: u32, elapsed_ms: u64, kind: ErrorKind) -> bool {
        self.decide(attempt, elapsed_ms, kind).should_retry()
    }

    /// Number of retries (delays) this policy can ever produce:
    /// `max_attempts - 1`, saturating at 0.
    pub fn max_retries(&self) -> u32 {
        self.max_attempts.saturating_sub(1)
    }

    /// Sum of the actual deterministic delays for every retry, assuming
    /// every attempt fails transiently. Excludes attempt execution time
    /// and any server `Retry-After` overrides.
    pub fn total_delay_ms(&self) -> u64 {
        (1..self.max_attempts)
            .map(|attempt| self.delay_for_attempt(attempt))
            .fold(0u64, u64::saturating_add)
    }

    /// Worst-case total waiting time: every retry at the top of its
    /// jitter range, capped at `max_delay_ms`. Use this to size a
    /// deadline. Excludes attempt execution time and `Retry-After`
    /// overrides (a server can always ask for longer).
    ///
    /// requires: true
    /// ensures: result >= self.total_delay_ms()
    pub fn worst_case_total_delay_ms(&self) -> u64 {
        let f = self.effective_jitter();
        (1..self.max_attempts)
            .map(|attempt| {
                let top = self.base_delay_for_attempt(attempt) as f64 * (1.0 + f);
                (top.ceil() as u64).min(self.max_delay_ms)
            })
            .fold(0u64, u64::saturating_add)
    }
}

impl fmt::Display for RetryPolicy {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "retry: up to {} attempts, {} ms base x{} capped at {} ms, jitter ±{:.0}% (seed {})",
            self.max_attempts,
            self.base_delay_ms,
            self.multiplier,
            self.max_delay_ms,
            self.jitter_fraction * 100.0,
            self.jitter_seed
        )?;
        if let Some(deadline) = self.deadline_ms {
            write!(f, ", deadline {} ms", deadline)?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn exact() -> RetryPolicy {
        // No jitter: delays are exact.
        RetryPolicy::new(10, 100).with_max_delay_ms(10_000)
    }

    #[test]
    fn growth_sequence_exact_without_jitter() {
        let p = exact();
        let delays: Vec<u64> = (1..=6).map(|a| p.delay_for_attempt(a)).collect();
        assert_eq!(delays, vec![100, 200, 400, 800, 1600, 3200]);
    }

    #[test]
    fn growth_with_fractional_multiplier() {
        let p = exact().with_multiplier(1.5);
        assert_eq!(p.delay_for_attempt(1), 100);
        assert_eq!(p.delay_for_attempt(2), 150);
        assert_eq!(p.delay_for_attempt(3), 225);
        assert_eq!(p.delay_for_attempt(4), 338); // 337.5 rounds to 338
    }

    #[test]
    fn constant_delay_with_multiplier_one() {
        let p = exact().with_multiplier(1.0);
        assert_eq!(p.delay_for_attempt(1), 100);
        assert_eq!(p.delay_for_attempt(9), 100);
    }

    #[test]
    fn delay_is_capped_at_max() {
        let p = RetryPolicy::new(10, 100).with_max_delay_ms(500);
        assert_eq!(p.delay_for_attempt(3), 400);
        assert_eq!(p.delay_for_attempt(4), 500); // 800 capped
        assert_eq!(p.delay_for_attempt(10), 500);
        assert_eq!(p.delay_for_attempt(1_000_000), 500); // no overflow/hang
    }

    #[test]
    fn attempt_zero_clamps_to_one() {
        let p = exact();
        assert_eq!(p.delay_for_attempt(0), p.delay_for_attempt(1));
    }

    #[test]
    fn jitter_stays_within_bounds() {
        let p = exact().with_jitter(0.2, 42);
        for attempt in 1..=8u32 {
            let base = p.base_delay_for_attempt(attempt) as f64;
            let delay = p.delay_for_attempt(attempt) as f64;
            assert!(delay >= (base * 0.8).floor() - 1.0, "attempt {}", attempt);
            assert!(delay <= (base * 1.2).ceil() + 1.0, "attempt {}", attempt);
            assert!(delay <= p.max_delay_ms as f64);
        }
    }

    #[test]
    fn jitter_never_exceeds_cap() {
        // Base already at cap: +jitter must still respect max_delay_ms.
        let p = RetryPolicy::new(5, 1_000)
            .with_max_delay_ms(1_000)
            .with_jitter(0.5, 7);
        for attempt in 1..=4u32 {
            assert!(p.delay_for_attempt(attempt) <= 1_000);
            assert!(p.delay_for_attempt(attempt) >= 500);
        }
    }

    #[test]
    fn jitter_is_deterministic_for_seed_and_attempt() {
        let a = exact().with_jitter(0.3, 1234);
        let b = exact().with_jitter(0.3, 1234);
        for attempt in 1..=6u32 {
            assert_eq!(a.delay_for_attempt(attempt), b.delay_for_attempt(attempt));
            // Repeated calls are stable too (no hidden state).
            assert_eq!(a.delay_for_attempt(attempt), a.delay_for_attempt(attempt));
        }
    }

    #[test]
    fn jitter_varies_with_seed() {
        let a = exact().with_jitter(0.5, 1);
        let b = exact().with_jitter(0.5, 2);
        let seq_a: Vec<u64> = (1..=6).map(|n| a.delay_for_attempt(n)).collect();
        let seq_b: Vec<u64> = (1..=6).map(|n| b.delay_for_attempt(n)).collect();
        assert_ne!(seq_a, seq_b);
    }

    #[test]
    fn max_attempts_stops_retrying() {
        let p = RetryPolicy::new(3, 100);
        assert!(p.should_retry(1, 0, ErrorKind::Transient));
        assert!(p.should_retry(2, 0, ErrorKind::Transient));
        assert!(!p.should_retry(3, 0, ErrorKind::Transient));
        assert!(!p.should_retry(4, 0, ErrorKind::Transient));
        assert_eq!(
            p.decide(3, 0, ErrorKind::Transient),
            RetryDecision::Stop {
                reason: StopReason::MaxAttemptsReached
            }
        );
    }

    #[test]
    fn single_attempt_policy_never_retries() {
        let p = RetryPolicy::new(1, 100);
        assert!(!p.should_retry(1, 0, ErrorKind::Transient));
        assert_eq!(p.max_retries(), 0);
        assert_eq!(p.total_delay_ms(), 0);
        assert_eq!(p.worst_case_total_delay_ms(), 0);
    }

    #[test]
    fn permanent_error_never_retries() {
        let p = RetryPolicy::new(10, 100);
        assert!(!p.should_retry(1, 0, ErrorKind::Permanent));
        assert_eq!(p.delay_for_error(1, ErrorKind::Permanent), None);
        assert_eq!(
            p.decide(1, 0, ErrorKind::Permanent),
            RetryDecision::Stop {
                reason: StopReason::PermanentError
            }
        );
    }

    #[test]
    fn deadline_stops_retry_that_would_overrun() {
        // Delays: 100, 200, 400... Deadline 1_000 ms.
        let p = RetryPolicy::new(10, 100).with_deadline_ms(1_000);
        assert!(p.should_retry(1, 0, ErrorKind::Transient)); // 0+100 <= 1000
        assert!(p.should_retry(2, 800, ErrorKind::Transient)); // 800+200 == 1000, allowed
        assert!(!p.should_retry(2, 801, ErrorKind::Transient)); // 801+200 > 1000
        assert!(!p.should_retry(1, 1_500, ErrorKind::Transient)); // already past
        assert_eq!(
            p.decide(2, 801, ErrorKind::Transient),
            RetryDecision::Stop {
                reason: StopReason::DeadlineExceeded
            }
        );
    }

    #[test]
    fn no_deadline_means_elapsed_is_ignored() {
        let p = RetryPolicy::new(3, 100);
        assert!(p.should_retry(1, u64::MAX, ErrorKind::Transient));
    }

    #[test]
    fn retry_after_overrides_backoff_and_cap() {
        let p = RetryPolicy::new(5, 100).with_max_delay_ms(500);
        let kind = ErrorKind::rate_limited_after(60_000);
        assert_eq!(p.delay_for_error(1, kind), Some(60_000)); // above cap, honored
        assert_eq!(
            p.decide(1, 0, kind),
            RetryDecision::Retry {
                delay_ms: 60_000,
                next_attempt: 2
            }
        );
    }

    #[test]
    fn retry_after_still_respects_deadline_and_attempts() {
        let p = RetryPolicy::new(2, 100).with_deadline_ms(10_000);
        let kind = ErrorKind::rate_limited_after(60_000);
        assert!(!p.should_retry(1, 0, kind)); // 60s wait busts 10s deadline
        let p2 = RetryPolicy::new(1, 100);
        assert!(!p2.should_retry(1, 0, kind)); // no attempts left
    }

    #[test]
    fn rate_limited_without_hint_uses_backoff() {
        let p = exact();
        assert_eq!(
            p.delay_for_error(2, ErrorKind::rate_limited()),
            Some(p.delay_for_attempt(2))
        );
        assert!(p.should_retry(1, 0, ErrorKind::rate_limited()));
    }

    #[test]
    fn decide_reports_next_attempt_and_delay() {
        let p = exact();
        assert_eq!(
            p.decide(2, 100, ErrorKind::Transient),
            RetryDecision::Retry {
                delay_ms: 200,
                next_attempt: 3
            }
        );
    }

    #[test]
    fn http_status_classification() {
        assert_eq!(
            ErrorKind::from_http_status(429, Some(30_000)),
            ErrorKind::rate_limited_after(30_000)
        );
        assert_eq!(ErrorKind::from_http_status(429, None), ErrorKind::rate_limited());
        assert_eq!(ErrorKind::from_http_status(503, None), ErrorKind::Transient);
        assert_eq!(ErrorKind::from_http_status(500, None), ErrorKind::Transient);
        assert_eq!(ErrorKind::from_http_status(408, None), ErrorKind::Transient);
        assert_eq!(ErrorKind::from_http_status(404, None), ErrorKind::Permanent);
        assert_eq!(ErrorKind::from_http_status(401, None), ErrorKind::Permanent);
        assert_eq!(ErrorKind::from_http_status(200, None), ErrorKind::Permanent);
        assert!(ErrorKind::Transient.is_retryable());
        assert!(!ErrorKind::Permanent.is_retryable());
    }

    #[test]
    fn total_and_worst_case_delay_estimates() {
        // Attempts 5, delays 100+200+400+800 = 1500, no jitter.
        let p = RetryPolicy::new(5, 100).with_max_delay_ms(10_000);
        assert_eq!(p.max_retries(), 4);
        assert_eq!(p.total_delay_ms(), 1_500);
        assert_eq!(p.worst_case_total_delay_ms(), 1_500);

        // With ±20% jitter worst case is each delay at +20%.
        let j = p.with_jitter(0.2, 9);
        assert_eq!(j.worst_case_total_delay_ms(), 120 + 240 + 480 + 960);
        assert!(j.worst_case_total_delay_ms() >= j.total_delay_ms());

        // Cap applies to the worst case too.
        let capped = RetryPolicy::new(5, 100)
            .with_max_delay_ms(300)
            .with_jitter(0.2, 9);
        assert_eq!(capped.worst_case_total_delay_ms(), 120 + 240 + 300 + 300);
    }

    #[test]
    fn validate_flags_bad_policy_and_accepts_good() {
        assert!(RetryPolicy::default().validate().is_empty());
        assert!(exact().validate().is_empty());
        let bad = RetryPolicy {
            max_attempts: 0,
            base_delay_ms: 1_000,
            max_delay_ms: 500,
            multiplier: 0.5,
            jitter_fraction: 2.0,
            jitter_seed: 0,
            deadline_ms: Some(0),
        };
        assert_eq!(bad.validate().len(), 5);
    }

    #[test]
    fn invalid_values_are_sanitized_not_panicked() {
        let p = RetryPolicy::new(3, 100)
            .with_multiplier(f64::NAN)
            .with_jitter(f64::INFINITY, 1);
        assert_eq!(p.delay_for_attempt(2), 100); // multiplier acts as 1.0, no jitter
        let shrinking = RetryPolicy::new(3, 100).with_multiplier(0.5);
        assert_eq!(shrinking.delay_for_attempt(3), 100);
    }

    #[test]
    fn default_policy_shape() {
        let p = RetryPolicy::default();
        assert_eq!(p.max_attempts, 5);
        assert_eq!(p.base_delay_for_attempt(1), 100);
        assert_eq!(p.base_delay_for_attempt(2), 200);
        // Default jitter keeps attempt 1 within ±20% of 100.
        assert!((80..=120).contains(&p.delay_for_attempt(1)));
        assert!(p.validate().is_empty());
    }

    #[test]
    fn display_mentions_key_numbers() {
        let text = format!("{}", RetryPolicy::new(3, 100).with_deadline_ms(9_000));
        assert!(text.contains("3 attempts"));
        assert!(text.contains("deadline 9000 ms"));
        assert_eq!(format!("{}", ErrorKind::Permanent), "permanent");
        assert_eq!(
            format!("{}", ErrorKind::rate_limited_after(5_000)),
            "rate-limited (retry after 5000 ms)"
        );
    }
}
