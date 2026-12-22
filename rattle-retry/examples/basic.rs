// Runnable example. With plain rustc (no Cargo):
//   rustc --edition 2021 --crate-type rlib --crate-name rattle_retry src/lib.rs -o /tmp/librattle_retry.rlib
//   rustc --edition 2021 examples/basic.rs --extern rattle_retry=/tmp/librattle_retry.rlib -o /tmp/rattle-retry-basic
//   /tmp/rattle-retry-basic
//
// NOTE: the library never sleeps. This example only prints the delays a
// real caller would sleep for; it does not wait them out.

use rattle_retry::{ErrorKind, RetryDecision, RetryPolicy};

fn main() {
    // 5 total attempts, 100 ms base doubling, capped at 2 s,
    // ±20% deterministic jitter (seed 42), 10 s overall deadline.
    let policy = RetryPolicy::new(5, 100)
        .with_max_delay_ms(2_000)
        .with_jitter(0.2, 42)
        .with_deadline_ms(10_000);

    println!("{}", policy);
    println!(
        "Worst-case total waiting: {} ms across {} retries",
        policy.worst_case_total_delay_ms(),
        policy.max_retries()
    );

    // Simulate a flaky operation: transient failures, then a rate limit
    // with a server Retry-After, then success. `elapsed_ms` is what a
    // real caller's clock would report; here it just accumulates delays.
    let failures = [
        ErrorKind::Transient,
        ErrorKind::from_http_status(503, None),
        ErrorKind::from_http_status(429, Some(3_000)),
        ErrorKind::Transient,
    ];

    let mut elapsed_ms = 0u64;
    for (index, kind) in failures.iter().enumerate() {
        let attempt = index as u32 + 1;
        match policy.decide(attempt, elapsed_ms, *kind) {
            RetryDecision::Retry {
                delay_ms,
                next_attempt,
            } => {
                println!(
                    "Attempt {} failed ({}). Caller would sleep {} ms, then try attempt {}.",
                    attempt, kind, delay_ms, next_attempt
                );
                // A real caller sleeps here, e.g.
                // std::thread::sleep(Duration::from_millis(delay_ms));
                elapsed_ms += delay_ms;
            }
            RetryDecision::Stop { reason } => {
                println!("Attempt {} failed ({}). Stopping: {}.", attempt, kind, reason);
                return;
            }
        }
    }
    println!(
        "Attempt {} succeeded. Total waiting (simulated): {} ms.",
        failures.len() + 1,
        elapsed_ms
    );

    // Permanent errors and exhausted attempts stop immediately.
    assert!(!policy.should_retry(1, 0, ErrorKind::Permanent));
    assert!(!policy.should_retry(5, 0, ErrorKind::Transient));
    println!("Permanent-error and max-attempts stops verified.");
}
