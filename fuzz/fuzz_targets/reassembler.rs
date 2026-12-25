//! Feeds a reassembler a sequence of datagrams.
//!
//! Each 10 bytes of input make a datagram: its length and its header. The payload
//! is made up, so that a short input can reach the limits of a message. The seeds in `corpus/` are a message of exactly
//! each limit.
#![no_main]

use libfuzzer_sys::fuzz_target;
use redixel_fuzz::peak_memory;
use redixel_net::{
    PeerLimits,
    fuzzing::{HEADER_LEN, MAX_FRAGMENTS, MAX_MESSAGE_LEN, Reassembler, split},
};

/// Keeps the longest input well under the time limit.
const MAX_DATAGRAMS: usize = 256;

/// The table of fragments, which grows by at most doubling and is copied to do so.
const TABLE: usize = 4 * MAX_FRAGMENTS as usize * size_of::<Option<Vec<u8>>>();

fuzz_target!(|data: &[u8]| {
    let server: usize = PeerLimits::default().max_message_bytes;
    let mut datagram: Vec<u8> = vec![0; u16::MAX as usize];

    for (mut reassembler, limit) in [
        (Reassembler::new(), MAX_MESSAGE_LEN),
        (Reassembler::with_max_len(server), server),
    ] {
        let ((), memory): ((), usize) = peak_memory(|| {
            for record in data.as_chunks::<{ 2 + HEADER_LEN }>().0.iter().take(MAX_DATAGRAMS) {
                let len: usize = u16::from_le_bytes([record[0], record[1]]) as usize;
                datagram[..HEADER_LEN].copy_from_slice(&record[2..]);

                let Some((seq, index, count, payload)): Option<(u32, u16, u16, &[u8])> = split(&datagram[..len]) else {
                    assert!(len < HEADER_LEN);
                    continue;
                };
                let Some(message): Option<Vec<u8>> = reassembler.push(seq, index, count, payload) else {
                    continue;
                };

                assert!(message.len() <= limit, "a {}-byte message over the limit", message.len());
            }
        });

        // The fragments of a message, and the message they are joined into
        assert!(memory <= 2 * limit + TABLE, "{memory} bytes held for a limit of {limit}");
    }
});
