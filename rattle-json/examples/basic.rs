// Runnable example. With plain rustc (no Cargo):
//   rustc --edition 2021 --crate-type rlib --crate-name rattle_json src/lib.rs -o /tmp/librattle_json.rlib
//   rustc --edition 2021 examples/basic.rs --extern rattle_json=/tmp/librattle_json.rlib -o /tmp/rattle-json-basic
//   /tmp/rattle-json-basic

use rattle_json::{parse, Value};

fn main() {
    let input = r#"{"name":"Pawan","age":25,"tags":["rust","json"],"active":true}"#;
    let value = parse(input).expect("valid JSON");

    println!("name   = {}", value.get("name").and_then(Value::as_str).unwrap_or("?"));
    println!("age    = {:?}", value.get("age").and_then(Value::as_i64));
    println!("compact: {}", value.to_string());
    println!("pretty:\n{}", value.to_pretty(2));

    let built = Value::object(vec![
        ("library".to_string(), Value::from("rattle-json")),
        ("version".to_string(), Value::from(1i64)),
        ("stable".to_string(), Value::from(false)),
    ]);
    println!("built: {}", built.to_string());

    match parse("{not json}") {
        Ok(_) => println!("unexpected success"),
        Err(e) => println!("expected error: {}", e),
    }
}
