//! Reads the input as the server's welcome.
#![no_main]

use libfuzzer_sys::fuzz_target;
use redixel_net::fuzzing::parse_welcome;

fuzz_target!(|data: &[u8]| {
    let Some((id, tickrate)) = parse_welcome(data) else {
        return;
    };
    assert_eq!(data[..8], id.to_le_bytes());
    assert_eq!(data[8..16], tickrate.to_le_bytes());

    // What the client's fixed-update loop runs on
    let step: f64 = 1.0 / tickrate;
    assert!(
        step.is_finite() && step > 0.0,
        "a tickrate of {tickrate} makes a step of {step}"
    );
});
