//! Reads the input as a peer's reliable stream, hello included.
#![no_main]

use libfuzzer_sys::fuzz_target;
use redixel_fuzz::peak_memory;
use redixel_net::{
    PeerLimits,
    fuzzing::{MAX_FRAME_LEN, parse_hello, read_frame},
};

/// Memory a frame may take before any of its payload arrives: 16 KiB of room, and
/// the error of a stream that ends early.
const UPFRONT: usize = 17 * 1024;

fuzz_target!(|data: &[u8]| {
    for limit in [MAX_FRAME_LEN, PeerLimits::default().max_message_bytes] {
        let mut rest: &[u8] = data;

        loop {
            let stream: &[u8] = rest;
            let (frame, memory): (Option<Vec<u8>>, usize) = peak_memory(|| read_frame(&mut rest, limit));
            assert!(
                memory <= UPFRONT + 3 * stream.len(),
                "{memory} bytes held for the {} that arrived",
                stream.len()
            );

            let Some(frame): Option<Vec<u8>> = frame else {
                if let Some((&header, payload)) = stream.split_first_chunk()
                    && u32::from_le_bytes(header) as usize > limit
                {
                    assert_eq!(rest, payload, "read on past a header over the limit");
                }
                break;
            };
            assert!(frame.len() <= limit);
            assert_eq!(stream[..4], (frame.len() as u32).to_le_bytes());
            assert_eq!(stream[4..], [&frame, rest].concat());

            match parse_hello(&frame) {
                Some(protocol_id) => assert_eq!(frame[..8], protocol_id.to_le_bytes()),
                None => assert!(frame.len() < 8),
            }
        }
    }
});
