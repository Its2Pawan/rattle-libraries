// Runnable example. With plain rustc (no Cargo):
//   rustc --edition 2021 --crate-type rlib --crate-name rattle_cache src/lib.rs -o /tmp/librattle_cache.rlib
//   rustc --edition 2021 examples/basic.rs --extern rattle_cache=/tmp/librattle_cache.rlib -o /tmp/rattle-cache-basic
//   /tmp/rattle-cache-basic

use rattle_cache::LruCache;

fn main() {
    // Capacity 3. Time is supplied by us, in milliseconds — the library
    // never reads a clock, so this run is identical every time.
    let mut cache: LruCache<&str, i32> = LruCache::new(3);

    let t0 = 1_000;
    cache.put("alpha", 1, t0);
    cache.put("beta", 2, t0);
    cache.put_with_ttl("gamma", 3, 500, t0); // expires at t=1500
    println!("after 3 puts (LRU -> MRU): {:?}", cache.keys_lru_to_mru());

    // get() promotes: alpha becomes most-recently-used, beta is now LRU.
    println!("get alpha @1100: {:?}", cache.get(&"alpha", 1_100));
    // peek() does not promote: beta stays LRU.
    println!("peek beta @1100: {:?}", cache.peek(&"beta", 1_100));

    // Full cache + new key = evict the LRU entry (beta).
    cache.put("delta", 4, 1_200);
    println!("put delta @1200, order: {:?}", cache.keys_lru_to_mru());
    println!("peek beta @1200: {:?}", cache.peek(&"beta", 1_200));

    // TTL boundary: gamma is live at 1499 and expired at exactly 1500.
    println!("get gamma @1499: {:?}", cache.get(&"gamma", 1_499));
    println!("get gamma @1500: {:?}", cache.get(&"gamma", 1_500));

    // Updating an existing key returns the old value and promotes it.
    println!("update alpha -> 10, old: {:?}", cache.put("alpha", 10, 1_600));

    let stats = cache.stats();
    println!(
        "len={} hits={} misses={} evictions={} expirations={} hit_ratio={:.2}",
        cache.len(),
        stats.hits,
        stats.misses,
        stats.evictions,
        stats.expirations,
        stats.hit_ratio()
    );
}
