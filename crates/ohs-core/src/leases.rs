//! Each phone's address on the hotspot and its Wi-Fi address, from the DHCP server's
//! acknowledgements. An app that limits posts can key a phone by its Wi-Fi address, which a
//! new address does not change.

use core::net::Ipv4Addr;

use edge_dhcp::{DhcpOption, MessageType, Packet};
use heapless::LinearMap;

use crate::PhoneKey;

/// One entry per phone, up to `N`. The owner holds the DHCP server for as long as it runs, so
/// the list cannot be checked against the server's live leases: an address freed by a phone
/// that left stays here until a phone gets it again.
pub struct Leases<const N: usize> {
    map: LinearMap<Ipv4Addr, [u8; 6], N>,
}

impl<const N: usize> Default for Leases<N> {
    fn default() -> Self {
        Self::new()
    }
}

impl<const N: usize> Leases<N> {
    pub const fn new() -> Self {
        Self {
            map: LinearMap::new(),
        }
    }

    /// A full list drops its first entry, so a new phone always gets in.
    pub fn record(&mut self, ip: Ipv4Addr, mac: [u8; 6]) {
        let leases = &mut self.map;
        leases.retain(|_, other_mac| *other_mac != mac);
        let full = leases.len() == leases.capacity() && !leases.contains_key(&ip);
        if full {
            let first = leases.keys().next().copied();
            if let Some(first) = first {
                leases.remove(&first);
            }
        }
        let _ = leases.insert(ip, mac);
    }

    /// The phone's Wi-Fi address when it has a lease (`Mac`), else its IP address (a phone set
    /// to a fixed address).
    pub fn phone_key(&self, ip: Ipv4Addr) -> PhoneKey {
        match self.map.get(&ip) {
            Some(mac) => PhoneKey::Mac(*mac),
            None => PhoneKey::Ip(ip.octets()),
        }
    }
}

/// The address and Wi-Fi address in a DHCP ACK, or `None` for any other packet.
pub fn ack_lease(reply: &[u8]) -> Option<(Ipv4Addr, [u8; 6])> {
    let reply = Packet::decode(reply).ok()?;
    let acked = reply
        .options
        .iter()
        .any(|option| matches!(option, DhcpOption::MessageType(MessageType::Ack)));
    if !acked {
        return None;
    }
    let mac = *reply.chaddr.first_chunk::<6>()?;
    Some((reply.yiaddr, mac))
}

#[cfg(test)]
mod tests {
    use super::*;
    use edge_dhcp::Options;

    const IP: Ipv4Addr = Ipv4Addr::new(192, 168, 4, 2);

    fn mac(n: u8) -> [u8; 6] {
        [2, 0, 0, 0, 0, n]
    }

    fn ip(n: u8) -> Ipv4Addr {
        Ipv4Addr::new(192, 168, 4, n)
    }

    #[test]
    fn a_leased_ip_gives_the_mac() {
        let mut leases = Leases::<4>::new();
        leases.record(IP, mac(1));
        assert_eq!(leases.phone_key(IP), PhoneKey::Mac(mac(1)));
    }

    #[test]
    fn an_unleased_ip_gives_the_ip() {
        let leases = Leases::<4>::new();
        assert_eq!(leases.phone_key(IP), PhoneKey::Ip([192, 168, 4, 2]));
    }

    #[test]
    fn a_phone_with_a_new_ip_keeps_one_entry() {
        let mut leases = Leases::<4>::new();
        leases.record(ip(2), mac(1));
        leases.record(ip(3), mac(1));
        assert_eq!(leases.phone_key(ip(3)), PhoneKey::Mac(mac(1)));
        assert_eq!(leases.phone_key(ip(2)), PhoneKey::Ip([192, 168, 4, 2]));
    }

    #[test]
    fn a_full_list_drops_the_first_entry_for_a_new_phone() {
        let mut leases = Leases::<16>::new();
        // From .2: .1 is the hotspot's own address.
        for n in 2..=18 {
            leases.record(ip(n), mac(n));
        }
        // The new phone is in; the first entry is gone (the list's remove moves the last entry
        // into the free place, so later drops are not in age order).
        assert_eq!(leases.phone_key(ip(18)), PhoneKey::Mac(mac(18)));
        assert_eq!(leases.phone_key(ip(2)), PhoneKey::Ip([192, 168, 4, 2]));
        for n in 3..=17 {
            assert_eq!(leases.phone_key(ip(n)), PhoneKey::Mac(mac(n)));
        }
    }

    fn packet(kind: MessageType) -> alloc::vec::Vec<u8> {
        let options = [DhcpOption::MessageType(kind)];
        let mut request = Packet::new_request(mac(9), 1, 0, None, false, Options::new(&options));
        request.yiaddr = IP;
        let mut buf = [0u8; 600];
        let len = request.encode(&mut buf).expect("encodes").len();
        buf[..len].to_vec()
    }

    #[test]
    fn ack_lease_reads_an_ack_and_skips_an_offer() {
        assert_eq!(ack_lease(&packet(MessageType::Ack)), Some((IP, mac(9))));
        assert_eq!(ack_lease(&packet(MessageType::Offer)), None);
        assert_eq!(ack_lease(&[1, 2, 3]), None);
    }
}
