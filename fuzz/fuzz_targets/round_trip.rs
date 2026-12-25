//! Splits a message as a sender does and delivers its datagrams rotated and
//! duplicated.
//!
//! The input is the datagram limit, how far to rotate, and the message.
#![no_main]

use libfuzzer_sys::fuzz_target;
use redixel_net::fuzzing::{MAX_MESSAGE_LEN, Plan, Reassembler, frame, split};

fuzz_target!(|data: &[u8]| {
    let Some((&[limit_low, limit_high, rotate_low, rotate_high], message)): Option<(&[u8; 4], &[u8])> =
        data.split_first_chunk()
    else {
        return;
    };
    let max_datagram: usize = u16::from_le_bytes([limit_low, limit_high]) as usize;
    let Ok(plan) = Plan::new(max_datagram, message) else {
        return;
    };

    let mut datagrams: Vec<Vec<u8>> = Vec::new();
    for (index, fragment) in plan.fragments() {
        let mut datagram: Vec<u8> = Vec::new();
        frame(&mut datagram, 0, index, plan.count(), fragment);
        assert!(datagram.len() <= max_datagram);
        datagrams.push(datagram);
    }
    let rotation: usize = u16::from_le_bytes([rotate_low, rotate_high]) as usize % datagrams.len();
    datagrams.rotate_left(rotation);

    for limit in [Some(MAX_MESSAGE_LEN), Some(message.len()), message.len().checked_sub(1)]
        .into_iter()
        .flatten()
    {
        let mut reassembler: Reassembler = Reassembler::with_max_len(limit);
        // Left incomplete, on the other side of the wraparound
        assert_eq!(reassembler.push(u32::MAX, 0, 2, b"older"), None);

        let mut delivered: Vec<Vec<u8>> = Vec::new();
        for datagram in datagrams.iter().flat_map(|datagram: &Vec<u8>| [datagram, datagram]) {
            let (seq, index, count, fragment): (u32, u16, u16, &[u8]) =
                split(datagram).expect("a framed fragment splits back");
            delivered.extend(reassembler.push(seq, index, count, fragment));
        }

        if limit < message.len() {
            assert!(delivered.is_empty(), "a message over the limit was delivered");
        } else {
            assert_eq!(delivered, [message]);
        }
    }
});
