//! Leveled logger + ring buffer demo.
//! Run: rustc --edition 2021 examples/basic.rs -o /tmp/logging-basic
//! (with the library available as an extern crate), or adapt the
//! `use` line to your build. For a quick standalone check, the
//! library tests in src/lib.rs cover the same paths.

use rattle_logging::{Format, Level, LogRecord, Logger, RingBuffer};

fn main() {
    // 2024-02-29 12:00:00 UTC (leap day), shown in IST (+05:30).
    let epoch = 1_709_164_800 + 12 * 3600;

    // Plain logger: Info and above, colours on, IST timestamps.
    let logger = Logger::new(Level::Info).with_colors(true).with_offset(330);
    if let Some(line) = logger.log_msg(
        Level::Info,
        "app::main",
        "server started",
        epoch,
        123,
        &[("port", "8080"), ("env", "prod")],
    ) {
        println!("{}", line);
        // -> 2024-02-29 17:30:00.123 INFO  app::main: server started port=8080 env=prod
    }
    // Filtered out (below min level) -> None, caller does no IO.
    assert_eq!(logger.log_msg(Level::Debug, "app::main", "noise", epoch, 0, &[]), None);

    // Target filters: allow app::, deny the secret subtree.
    let filtered = Logger::new(Level::Trace)
        .allow_target("app::")
        .deny_target("app::secret");
    println!("app::main enabled: {}", filtered.enabled(Level::Info, "app::main"));
    println!("app::secret enabled: {}", filtered.enabled(Level::Info, "app::secret::keys"));

    // JSON logger for structured output.
    let json = Logger::new(Level::Trace).with_format(Format::Json);
    let record = LogRecord::new(Level::Warn, epoch, 0, "net", "slow \"upstream\"")
        .field("ms", "1200");
    println!("{}", json.log(&record).unwrap());

    // Ring buffer sink: keep only the last 3 records.
    let mut sink = RingBuffer::new(3);
    for (level, msg) in [
        (Level::Info, "boot"),
        (Level::Debug, "cache warm"),
        (Level::Warn, "disk 80%"),
        (Level::Error, "write failed"),
    ] {
        sink.push(LogRecord::new(level, epoch, 0, "app", msg));
    }
    println!("buffered: {} (capacity {})", sink.len(), sink.capacity());
    println!("errors buffered: {}", sink.count_by_level(Level::Error));
    for record in sink.drain() {
        println!("drained: {} {}", record.level, record.message);
    }
}
