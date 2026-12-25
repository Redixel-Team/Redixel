//! What the fuzz targets in `fuzz/` reach of the private parsers. Only cargo-fuzz
//! compiles it, so none of this is part of the crate's API.

use std::{
    pin::pin,
    task::{Context, Poll, Waker},
};

use redixel_core::ClientId;

pub use crate::seq::{HEADER_LEN, MAX_FRAGMENTS, MAX_MESSAGE_LEN, Plan, Reassembler, frame, split};
use crate::{frame, webtransport};

pub const MAX_FRAME_LEN: usize = frame::MAX_FRAME_LEN;

/// Reads the next reliable frame of a stream that holds `bytes` and then ends,
/// advancing `bytes` past what was read.
pub fn read_frame(bytes: &mut &[u8], limit: usize) -> Option<Vec<u8>> {
    let reading = pin!(webtransport::read_frame(bytes, limit));
    match reading.poll(&mut Context::from_waker(Waker::noop())) {
        Poll::Ready(frame) => frame,
        Poll::Pending => unreachable!("a slice always has its bytes ready"),
    }
}

pub fn parse_hello(bytes: &[u8]) -> Option<u64> {
    frame::parse_hello(bytes)
}

pub fn parse_welcome(bytes: &[u8]) -> Option<(ClientId, f64)> {
    frame::parse_welcome(bytes)
}
