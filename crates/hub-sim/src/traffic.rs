//! Fake mesh traffic. A scripted set of packets, built as real MeshCore bytes, so the hub
//! parses them the same way it will parse packets from the radio. All names are invented.

use std::time::{SystemTime, UNIX_EPOCH};

use hub_logic::meshcore::{PUBLIC_CHANNEL_KEY, encode_advert, encode_group_text};

/// Seconds between scripted packets.
const INTERVAL_S: u32 = 6;
/// Packets sent right at startup, so the pages are not empty on first view.
const WARM_UP: usize = 6;

enum Step {
    /// A node announces itself: key seed, node type (1 chat, 2 repeater), name.
    Advert(u8, u8, &'static str),
    /// A public channel message: sender, text, repeater path.
    Message(&'static str, &'static str, &'static [u8]),
    /// The message before this one again. Flooding delivers a packet once per repeater path.
    CopyOfLast,
    /// A message on some other channel. The hub has no key for it.
    OtherChannel,
}

use Step::*;

const SCRIPT: &[Step] = &[
    Advert(0x21, 2, "Cedar Relay"),
    Advert(0x34, 1, "Juniper"),
    Message("Juniper", "Radio check from the ridge. Anyone copy?", &[]),
    Message(
        "Marlow",
        "Copy you, Juniper. Two bars down by the creek.",
        &[0x21],
    ),
    Advert(0x47, 1, "Marlow"),
    Message(
        "Wren",
        "Power is out on the east side. We are fine, just dark.",
        &[0x21, 0x5a],
    ),
    CopyOfLast,
    Message(
        "Tamsin",
        "The community hall has hot coffee and outlets until 8.",
        &[0x5a],
    ),
    Advert(0x5a, 2, "Hilltop Repeater"),
    Message(
        "Juniper",
        "Thanks Tamsin. Heading over with the kids' tablets.",
        &[],
    ),
    OtherChannel,
    Message(
        "Ridgeback",
        "Bridge road is open again, one lane.",
        &[0x5a, 0x21, 0x63],
    ),
    Message("Marlow", "Anyone have a spare propane fitting?", &[0x21]),
    Message(
        "Wren",
        "I do. Leaving it on the porch of the blue house.",
        &[0x21, 0x5a],
    ),
    Advert(0x63, 1, "Ridgeback"),
    Message(
        "Ridgeback",
        "Odd characters test: 5 > 3 & <b>this is not bold</b>",
        &[0x63],
    ),
    Message("Tamsin", "Next check-in at the top of the hour.", &[0x5a]),
];

pub struct Traffic {
    next: usize,
    last_sent_s: u32,
    last_message: Option<Vec<u8>>,
}

impl Traffic {
    pub fn new() -> Self {
        Traffic {
            next: 0,
            last_sent_s: 0,
            last_message: None,
        }
    }

    /// The packets that "arrive" at this uptime. Call once a second.
    pub fn due(&mut self, uptime_s: u32) -> Vec<Vec<u8>> {
        let mut packets = Vec::new();
        if self.next < WARM_UP {
            while self.next < WARM_UP {
                packets.extend(self.step());
            }
            self.last_sent_s = uptime_s;
        } else if uptime_s.saturating_sub(self.last_sent_s) >= INTERVAL_S {
            packets.extend(self.step());
            self.last_sent_s = uptime_s;
        }
        packets
    }

    fn step(&mut self) -> Option<Vec<u8>> {
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |d| d.as_secs() as u32);
        // The script repeats for as long as the simulator runs.
        let step = &SCRIPT[self.next % SCRIPT.len()];
        self.next += 1;
        match step {
            Advert(seed, kind, name) => Some(encode_advert(&[*seed; 32], now, *kind, name)),
            Message(sender, text, path) => {
                let packet = encode_group_text(&PUBLIC_CHANNEL_KEY, now, sender, text, path);
                self.last_message = Some(packet.clone());
                Some(packet)
            }
            CopyOfLast => self.last_message.clone(),
            OtherChannel => Some(encode_group_text(
                &[0x5c; 16],
                now,
                "Stranger",
                "not for the public channel",
                &[],
            )),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use hub_logic::meshcore::parse;

    #[test]
    fn warms_up_at_once_then_sends_one_packet_per_interval() {
        let mut traffic = Traffic::new();

        let warm_up = traffic.due(0);
        assert_eq!(warm_up.len(), WARM_UP);
        for packet in &warm_up {
            parse(packet, &PUBLIC_CHANNEL_KEY).expect("the hub must be able to read fake traffic");
        }

        assert!(traffic.due(INTERVAL_S - 1).is_empty());
        // The step after the warm-up is a second copy of the message before it.
        assert_eq!(traffic.due(INTERVAL_S), [warm_up[WARM_UP - 1].clone()]);
        assert!(traffic.due(INTERVAL_S + 1).is_empty());
    }
}
