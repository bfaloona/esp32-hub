//! Frames between the hub and the MeshCore companion of the `meshcore` crate.
//!
//! The command builders write the frames the companion reads, and [`parse`] reads the frames it
//! writes back. The codes come from `meshcore::companion`; the byte layouts follow the
//! companion's own writers in the same crate.

use alloc::string::String;
use alloc::vec::Vec;

use meshcore::companion::{
    CMD_APP_START, CMD_GET_DEVICE_TIME, CMD_SEND_CHANNEL_TXT_MSG, CMD_SET_ADVERT_NAME,
    CMD_SET_AUTOADD_CONFIG, CMD_SET_OTHER_PARAMS, CMD_SYNC_NEXT_MESSAGE, PUSH_CODE_LOG_RX_DATA,
    PUSH_CODE_MSG_WAITING, RESP_CODE_CHANNEL_MSG_RECV, RESP_CODE_CHANNEL_MSG_RECV_V3,
    RESP_CODE_CURR_TIME, RESP_CODE_ERR, RESP_CODE_NO_MORE_MESSAGES, RESP_CODE_OK,
    RESP_CODE_SELF_INFO, TXT_TYPE_PLAIN,
};

/// The protocol version the hub says it speaks when it starts the session.
const APP_VERSION: u8 = 3;

/// The companion's radio settings and name, from its reply to [`app_start`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SelfInfo {
    pub tx_power_dbm: i8,
    pub max_tx_power_dbm: i8,
    pub freq_hz: u32,
    pub bw_hz: u32,
    pub sf: u8,
    pub cr: u8,
    pub name: String,
}

/// One frame from the companion.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FromCompanion {
    Ok,
    Err(u8),
    SelfInfo(SelfInfo),
    CurrentTime(u32),
    ChannelMessage {
        channel: u8,
        hops: u8,
        sent_unix: u32,
        text: Vec<u8>,
    },
    NoMoreMessages,
    MessageWaiting,
    RawPacket {
        snr_x4: i8,
        rssi: i8,
        bytes: Vec<u8>,
    },
    /// A code the hub does not read, or a frame too short for its code.
    Other(u8),
}

/// Starts the session; the companion answers with its self-info.
pub fn app_start() -> Vec<u8> {
    // The companion ignores an app start shorter than 8 bytes: code, version, 6 reserved bytes.
    let mut f = alloc::vec![CMD_APP_START, APP_VERSION];
    f.extend_from_slice(&[0; 6]);
    f
}

/// Sends plain text on a channel, stamped with the sender's clock.
pub fn send_channel_text(channel: u8, sent_unix: u32, text: &str) -> Vec<u8> {
    let mut f = alloc::vec![CMD_SEND_CHANNEL_TXT_MSG, TXT_TYPE_PLAIN, channel];
    f.extend_from_slice(&sent_unix.to_le_bytes());
    f.extend_from_slice(text.as_bytes());
    f
}

pub fn get_device_time() -> Vec<u8> {
    alloc::vec![CMD_GET_DEVICE_TIME]
}

pub fn set_advert_name(name: &str) -> Vec<u8> {
    let mut f = alloc::vec![CMD_SET_ADVERT_NAME];
    f.extend_from_slice(name.as_bytes());
    f
}

/// Adds contacts only when an app asks (`manual_add_contacts` = 1). The other settings of
/// this command keep their values: the frame is only 2 bytes.
pub fn set_manual_add_contacts() -> Vec<u8> {
    alloc::vec![CMD_SET_OTHER_PARAMS, 1]
}

/// Auto-adds no node type, even with manual adding off.
pub fn set_auto_add_none() -> Vec<u8> {
    alloc::vec![CMD_SET_AUTOADD_CONFIG, 0]
}

/// Asks for the next queued message; the companion answers with one or with "no more".
pub fn sync_next_message() -> Vec<u8> {
    alloc::vec![CMD_SYNC_NEXT_MESSAGE]
}

/// Reads one frame from the companion.
pub fn parse(frame: &[u8]) -> FromCompanion {
    let Some((&code, body)) = frame.split_first() else {
        // The companion never sends an empty frame; it reads as an unknown code, not as Ok.
        return FromCompanion::Other(0);
    };
    let parsed = match code {
        RESP_CODE_OK => Some(FromCompanion::Ok),
        RESP_CODE_ERR => body.first().map(|&e| FromCompanion::Err(e)),
        RESP_CODE_SELF_INFO => self_info(body).map(FromCompanion::SelfInfo),
        RESP_CODE_CURR_TIME => le_u32(body, 0).map(FromCompanion::CurrentTime),
        RESP_CODE_CHANNEL_MSG_RECV => channel_message(body),
        // Version 3 puts SNR and two reserved bytes before the version 1 layout.
        RESP_CODE_CHANNEL_MSG_RECV_V3 => body.get(3..).and_then(channel_message),
        RESP_CODE_NO_MORE_MESSAGES => Some(FromCompanion::NoMoreMessages),
        PUSH_CODE_MSG_WAITING => Some(FromCompanion::MessageWaiting),
        PUSH_CODE_LOG_RX_DATA => match body {
            [snr_x4, rssi, bytes @ ..] => Some(FromCompanion::RawPacket {
                snr_x4: *snr_x4 as i8,
                rssi: *rssi as i8,
                bytes: bytes.to_vec(),
            }),
            _ => None,
        },
        _ => None,
    };
    parsed.unwrap_or(FromCompanion::Other(code))
}

/// Self-info after the code: advert type, tx power, max tx power, public key, latitude (4),
/// longitude (4), four settings bytes, frequency in kHz (4), bandwidth in Hz (4), SF, CR, name.
fn self_info(body: &[u8]) -> Option<SelfInfo> {
    const RADIO: usize = 3 + meshcore::PUB_KEY_SIZE + 4 + 4 + 4;
    let freq_hz = le_u32(body, RADIO)?.checked_mul(1000)?;
    let bw_hz = le_u32(body, RADIO + 4)?;
    let (&[sf, cr], name) = body.get(RADIO + 8..)?.split_first_chunk::<2>()?;
    Some(SelfInfo {
        tx_power_dbm: body[1] as i8,
        max_tx_power_dbm: body[2] as i8,
        freq_hz,
        bw_hz,
        sf,
        cr,
        name: String::from_utf8_lossy(name).into_owned(),
    })
}

/// A version 1 channel message after the code: channel, path length, text type, timestamp, text.
fn channel_message(body: &[u8]) -> Option<FromCompanion> {
    let (&[channel, path_len, _txt_type], rest) = body.split_first_chunk::<3>()?;
    let (&sent, text) = rest.split_first_chunk::<4>()?;
    // 0xFF marks a direct route, whose path says nothing about hops. A flood path length keeps
    // the hop count in its low 6 bits and the hash size in the top 2.
    let hops = if path_len == 0xFF { 0 } else { path_len & 0x3f };
    Some(FromCompanion::ChannelMessage {
        channel,
        hops,
        sent_unix: u32::from_le_bytes(sent),
        text: text.to_vec(),
    })
}

fn le_u32(bytes: &[u8], at: usize) -> Option<u32> {
    let chunk = bytes.get(at..)?.first_chunk::<4>()?;
    Some(u32::from_le_bytes(*chunk))
}

#[cfg(test)]
mod tests {
    use super::*;
    use alloc::vec;

    #[test]
    fn hub_text_limit_matches_meshcore() {
        assert_eq!(
            hub_logic::send_rules::MAX_TEXT_LEN,
            meshcore::companion::MAX_TEXT_LEN
        );
    }

    #[test]
    fn contact_frames_turn_auto_add_off() {
        // CMD_SET_OTHER_PARAMS with manual_add_contacts = 1, and no node type auto-added.
        assert_eq!(set_manual_add_contacts(), vec![38, 1]);
        assert_eq!(set_auto_add_none(), vec![58, 0]);
    }

    #[test]
    fn channel_text_frame_layout() {
        let mut want = vec![3, 0, 0, 4, 3, 2, 1];
        want.extend_from_slice(b"Robin: hi");
        assert_eq!(send_channel_text(0, 0x0102_0304, "Robin: hi"), want);
    }

    #[test]
    fn parses_both_channel_message_versions() {
        // Flood path length: 2 hops of 1-byte hashes.
        let tail = [0u8, 2, TXT_TYPE_PLAIN, 0x04, 0x03, 0x02, 0x01];
        let mut v1 = vec![RESP_CODE_CHANNEL_MSG_RECV];
        v1.extend_from_slice(&tail);
        v1.extend_from_slice(b"Robin: hi");
        let mut v3 = vec![RESP_CODE_CHANNEL_MSG_RECV_V3, 40, 0, 0];
        v3.extend_from_slice(&tail);
        v3.extend_from_slice(b"Robin: hi");
        let want = FromCompanion::ChannelMessage {
            channel: 0,
            hops: 2,
            sent_unix: 0x0102_0304,
            text: b"Robin: hi".to_vec(),
        };
        assert_eq!(parse(&v1), want);
        assert_eq!(parse(&v3), want);
    }

    #[test]
    fn parses_self_info_radio_fields() {
        let mut f = vec![RESP_CODE_SELF_INFO, 1, 10, 22];
        f.extend_from_slice(&[0xAB; meshcore::PUB_KEY_SIZE]);
        f.extend_from_slice(&[0; 8 + 4]);
        // As meshcore-rs `companion/cmd.rs` CMD_APP_START writes them: kHz, then Hz.
        f.extend_from_slice(&910_525u32.to_le_bytes());
        f.extend_from_slice(&62_500u32.to_le_bytes());
        f.extend_from_slice(&[7, 5]);
        f.extend_from_slice(b"Robin");
        assert_eq!(
            parse(&f),
            FromCompanion::SelfInfo(SelfInfo {
                tx_power_dbm: 10,
                max_tx_power_dbm: 22,
                freq_hz: 910_525_000,
                bw_hz: 62_500,
                sf: 7,
                cr: 5,
                name: "Robin".into(),
            })
        );
    }

    #[test]
    fn parses_raw_packet_push() {
        let f = [
            PUSH_CODE_LOG_RX_DATA,
            (-20i8) as u8,
            (-90i8) as u8,
            0x15,
            0x00,
            0x42,
        ];
        assert_eq!(
            parse(&f),
            FromCompanion::RawPacket {
                snr_x4: -20,
                rssi: -90,
                bytes: vec![0x15, 0x00, 0x42],
            }
        );
    }

    #[test]
    fn short_frames_are_other() {
        for code in [
            RESP_CODE_ERR,
            RESP_CODE_SELF_INFO,
            RESP_CODE_CURR_TIME,
            RESP_CODE_CHANNEL_MSG_RECV,
            RESP_CODE_CHANNEL_MSG_RECV_V3,
            PUSH_CODE_LOG_RX_DATA,
        ] {
            assert_eq!(parse(&[code]), FromCompanion::Other(code), "code {code}");
        }
        // These codes carry nothing after the code, so one byte is the whole frame.
        assert_eq!(parse(&[RESP_CODE_OK]), FromCompanion::Ok);
        assert_eq!(
            parse(&[RESP_CODE_NO_MORE_MESSAGES]),
            FromCompanion::NoMoreMessages
        );
        assert_eq!(
            parse(&[PUSH_CODE_MSG_WAITING]),
            FromCompanion::MessageWaiting
        );
    }
}
