//! The captive-portal DNS answer: every name a phone looks up resolves to the hotspot, so the
//! phone's check for a captive network reaches the hotspot's web server, which redirects it to the
//! start page.
//!
//! `edge_captive::reply` builds each answer: an A question gets the hotspot's address, any other
//! type gets no records, and a packet that is not DNS gets no answer.

use core::net::Ipv4Addr;
use core::time::Duration;

/// A short time to live: a phone that leaves the hotspot should not keep the hotspot's address
/// for real names for long.
pub const TTL: Duration = Duration::from_secs(30);
/// A plain DNS message over UDP is at most 512 bytes (RFC 1035 § 4.2.1).
pub const MESSAGE_BYTES: usize = 512;

/// Build the answer to one DNS packet, or `None` when the packet gets no reply. The answer
/// goes in `out`; the return value is its length.
pub fn answer(query: &[u8], address: Ipv4Addr, out: &mut [u8; MESSAGE_BYTES]) -> Option<usize> {
    // `reply` does not check the QR bit (RFC 1035 § 4.1.1, the top bit of byte 2). Answering
    // a response could start a loop with another DNS server, so only questions get a reply.
    if query.get(2).is_none_or(|flags| flags & 0x80 != 0) {
        return None;
    }
    // A malformed packet, or one whose answer does not fit, gets no reply.
    edge_captive::reply(query, &address.octets(), TTL, out).ok()
}

#[cfg(test)]
mod tests {
    use super::*;
    use alloc::vec::Vec;

    const ADDRESS: Ipv4Addr = Ipv4Addr::new(192, 168, 4, 1);

    /// A query for `connectivitycheck.gstatic.com`, with the given type.
    fn query(qtype: u16) -> Vec<u8> {
        let mut q = Vec::new();
        q.extend_from_slice(&[0x12, 0x34]); // id
        q.extend_from_slice(&[0x01, 0x00]); // flags: a question (QR clear), recursion desired
        q.extend_from_slice(&[0, 1]); // one question
        q.extend_from_slice(&[0; 6]); // no answer, authority or additional records
        for label in ["connectivitycheck", "gstatic", "com"] {
            q.push(label.len() as u8); // label length
            q.extend_from_slice(label.as_bytes());
        }
        q.push(0); // end of the name
        q.extend_from_slice(&qtype.to_be_bytes()); // question type
        q.extend_from_slice(&[0, 1]); // class IN
        q
    }

    #[test]
    fn an_a_question_gets_the_hotspot_address() {
        let mut out = [0u8; MESSAGE_BYTES];
        let len = answer(&query(1), ADDRESS, &mut out).expect("an answer");
        assert_eq!(out[..2], [0x12, 0x34]);
        assert_eq!(out[len - 4..len], [192, 168, 4, 1]);
        // The TTL is the four bytes before the data length (2) and the address (4).
        assert_eq!(out[len - 10..len - 6], 30u32.to_be_bytes());
    }

    #[test]
    fn an_aaaa_question_gets_no_records() {
        let mut out = [0u8; MESSAGE_BYTES];
        let len = answer(&query(28), ADDRESS, &mut out).expect("an answer");
        assert_eq!(out[6..8], [0, 0], "no answer records");
        assert_eq!(len, query(28).len());
    }

    #[test]
    fn a_response_gets_no_answer() {
        let mut q = query(1);
        q[2] |= 0x80; // QR set: this packet is a response
        assert_eq!(answer(&q, ADDRESS, &mut [0u8; MESSAGE_BYTES]), None);
    }

    #[test]
    fn a_packet_too_short_or_cut_gets_no_answer() {
        let mut out = [0u8; MESSAGE_BYTES];
        assert_eq!(answer(&[], ADDRESS, &mut out), None);
        assert_eq!(answer(&[0; 3], ADDRESS, &mut out), None);
        let q = query(1);
        assert_eq!(answer(&q[..20], ADDRESS, &mut out), None);
    }

    #[test]
    fn a_twelve_byte_packet_with_qr_clear_still_gets_a_reply() {
        // As the firmware does today: only the QR bit and `reply` decide.
        let mut out = [0u8; MESSAGE_BYTES];
        assert!(answer(&[0; 12], ADDRESS, &mut out).is_some());
    }
}
