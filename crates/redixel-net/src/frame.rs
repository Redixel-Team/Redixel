use std::fmt;

use redixel_core::ClientId;

/// Most payload bytes in one reliable frame. A length comes straight off the wire,
/// so without it four bytes from a corrupt or hostile peer could ask for 4 GiB.
pub(crate) const MAX_FRAME_LEN: usize = 4 * 1024 * 1024;

/// A frame whose header announces more than the receiver takes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct FrameTooLarge {
    len:   usize,
    limit: usize,
}

impl fmt::Display for FrameTooLarge {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "it announced a {}-byte reliable message, over the {}-byte limit",
            self.len, self.limit
        )
    }
}

/// The payload length a frame's `[u32 len LE]` header announces, if it is at most
/// `limit`. Shared by every backend, like [`parse_welcome`].
pub(crate) fn payload_len(header: [u8; 4], limit: usize) -> Result<usize, FrameTooLarge> {
    let len: usize = u32::from_le_bytes(header) as usize;
    if len > limit {
        return Err(FrameTooLarge { len, limit });
    }
    Ok(len)
}

/// Parses a client's hello frame — `[u64 protocol_id LE]`, the first one it sends —
/// or `None` if `bytes` is too short to contain it.
#[cfg(not(target_arch = "wasm32"))]
pub(crate) fn parse_hello(bytes: &[u8]) -> Option<u64> {
    bytes
        .get(0..8)
        .and_then(|b: &[u8]| b.try_into().ok())
        .map(u64::from_le_bytes)
}

/// Parses the server's welcome frame — `[u64 ClientId LE][f64 tickrate LE]`,
/// sent immediately after a client's hello — into the assigned id and the
/// server's authoritative tickrate. Pure and platform-agnostic so every
/// backend (native, wasm) shares one parser for the wire format. `None` if
/// `bytes` is too short to contain both fields, or the tickrate or its step isn't
/// finite and positive (a malformed or hostile server must not be able to wedge the
/// fixed-update loop with a non-positive or NaN/infinite step).
pub(crate) fn parse_welcome(bytes: &[u8]) -> Option<(ClientId, f64)> {
    let id: ClientId = bytes
        .get(0..8)
        .and_then(|b: &[u8]| b.try_into().ok())
        .map(u64::from_le_bytes)?;

    let tickrate: f64 = bytes
        .get(8..16)
        .and_then(|b: &[u8]| b.try_into().ok())
        .map(f64::from_le_bytes)?;
    // The step of a subnormal tickrate overflows to infinity
    (tickrate.is_finite() && tickrate > 0.0 && (1.0 / tickrate).is_finite()).then_some((id, tickrate))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn payload_len_accepts_up_to_the_limit() {
        assert_eq!(payload_len([0; 4], 0), Ok(0));
        assert_eq!(payload_len(1000u32.to_le_bytes(), 1000), Ok(1000));
        assert_eq!(
            payload_len(1001u32.to_le_bytes(), 1000),
            Err(FrameTooLarge {
                len:   1001,
                limit: 1000,
            })
        );
        assert!(payload_len([0xFF; 4], MAX_FRAME_LEN).is_err());
    }

    #[test]
    fn parse_hello_takes_the_first_eight_bytes_and_no_fewer() {
        let bytes: [u8; 9] = [1, 2, 3, 4, 5, 6, 7, 8, 9];
        assert_eq!(parse_hello(&bytes), Some(0x0807_0605_0403_0201));
        assert_eq!(parse_hello(&bytes[..8]), Some(0x0807_0605_0403_0201));
        assert_eq!(parse_hello(&bytes[..7]), None);
        assert_eq!(parse_hello(&[]), None);
    }

    #[test]
    fn parse_welcome_round_trips() {
        let mut bytes: Vec<u8> = Vec::new();
        bytes.extend_from_slice(&42u64.to_le_bytes());
        bytes.extend_from_slice(&60.0f64.to_le_bytes());
        assert_eq!(parse_welcome(&bytes), Some((42, 60.0)));
    }

    #[test]
    fn parse_welcome_rejects_short_frame() {
        assert_eq!(parse_welcome(&[1, 2, 3]), None);
        assert_eq!(parse_welcome(&[]), None);
    }

    #[test]
    fn parse_welcome_rejects_non_positive_tickrate() {
        let mut bytes: Vec<u8> = Vec::new();
        bytes.extend_from_slice(&1u64.to_le_bytes());
        bytes.extend_from_slice(&0.0f64.to_le_bytes());
        assert_eq!(parse_welcome(&bytes), None);
    }

    #[test]
    fn parse_welcome_rejects_a_tickrate_too_small_to_have_a_finite_step() {
        let mut bytes: Vec<u8> = Vec::new();
        bytes.extend_from_slice(&1u64.to_le_bytes());
        bytes.extend_from_slice(&1e-309f64.to_le_bytes());
        assert_eq!(parse_welcome(&bytes), None);
    }
}
