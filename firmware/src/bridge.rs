//! The hub's side of the companion's TCP link: it is the companion's only app. It sends
//! command frames into `FRAMES_IN`, reads replies and pushes from `TCP_OUT`, and hands what it
//! reads to the hub. Every decision stays in `hub-logic`.

use alloc::vec::Vec;
use core::sync::atomic::Ordering;

use embassy_sync::blocking_mutex::raw::CriticalSectionRawMutex;
use embassy_sync::signal::Signal;
use embassy_time::{Duration, Instant, Timer, with_deadline, with_timeout};
use hub_logic::Hub;
use hub_logic::meshcore::matches_us_preset;
use hub_logic::send_rules::HUB_NODE_NAME;
use hub_meshcore_rs::companion::{self, FromCompanion, SelfInfo};
use log::{info, warn};
use meshcore_fw_core::frames::{FRAMES_IN, Link, TCP_CONNECTED, TCP_OUT};

use crate::SharedHub;
use crate::board::TX_POWER_DBM;
use crate::kept::Kept;

/// The longest the bridge waits for the reply to one command.
const REPLY_WAIT: Duration = Duration::from_secs(5);
/// How often the bridge looks for posts and clock changes when the companion is quiet.
const IDLE_WAKE: Duration = Duration::from_secs(1);
/// Messages read per pass; the rest wait for the next pass, so posts are not held up.
const SYNC_BATCH: usize = 16;

/// Drive the companion for the hub: start the session, check its radio, then pass posts out
/// and messages in for as long as the board runs.
#[embassy_executor::task]
pub async fn run(hub: &'static SharedHub, kept: Option<Kept>) {
    // The companion sends pushes to TCP_OUT only while this is set.
    TCP_CONNECTED.store(true, Ordering::Relaxed);
    with_hub(hub, |h| h.set_companion_messages(true)).await;

    let mut bridge = Bridge {
        hub,
        // The companion keeps messages that arrived before the bridge started.
        messages_waiting: true,
        kept,
    };
    let can_post = bridge.start().await;

    loop {
        if let Ok(frame) = with_timeout(IDLE_WAKE, TCP_OUT.receive()).await {
            bridge.push(&frame).await;
        }
        if bridge.messages_waiting {
            bridge.sync_messages().await;
        }
        bridge.save().await;
        if can_post {
            bridge.send_posts().await;
        }
        PASS_DONE.signal(());
    }
}

/// Set at the end of each pass of the bridge's loop: the posts went out and the messages were
/// synced and saved. The sleep step waits for it, because a wake starts from nothing.
pub static PASS_DONE: Signal<CriticalSectionRawMutex, ()> = Signal::new();

impl Bridge {
    /// Send the posts the hub queued, one at a time.
    async fn send_posts(&mut self) {
        let hub = self.hub;
        let bridge = self;
        while let Some(out) = with_hub(hub, |h| h.take_outgoing()).await.flatten() {
            let reply = bridge
                .command(companion::send_channel_text(0, out.sent_unix, &out.text))
                .await;
            let ok = reply == Some(FromCompanion::Ok);
            with_hub(hub, |h| h.on_post_result(out.id, ok)).await;
            bridge.save().await;
            if ok {
                info!("[mesh  ] post sent: {} bytes", out.text.len());
            } else {
                warn!("[mesh  ] post failed: {}", Shown(&reply));
            }
        }
    }
}

/// Run one call on the hub. The guard drops before the caller awaits anything else, so the
/// web tasks never wait on a companion reply.
async fn with_hub<T>(hub: &SharedHub, f: impl FnOnce(&mut Hub) -> T) -> Option<T> {
    hub.lock().await.as_mut().map(f)
}

struct Bridge {
    hub: &'static SharedHub,
    messages_waiting: bool,
    /// `None` without a usable `hub` flash region, or after a failed save: messages then
    /// stay in memory only.
    kept: Option<Kept>,
}

impl Bridge {
    /// Save the messages the hub kept since the last call to flash.
    async fn save(&mut self) {
        if self.kept.is_none() {
            return;
        }
        let unsaved = with_hub(self.hub, |h| h.take_unsaved())
            .await
            .unwrap_or_default();
        if let Some(kept) = self.kept.as_mut()
            && kept.save_all(&unsaved).is_err()
        {
            self.kept = None;
        }
    }

    /// Open the session and check the companion's radio. Returns whether posting may start.
    async fn start(&mut self) -> bool {
        // The companion task may still be loading its store, so the first miss is expected.
        let info = self
            .retry_until(
                companion::app_start,
                2,
                "the companion has not started the session",
                |reply| match reply {
                    FromCompanion::SelfInfo(info) => Ok(info),
                    other => Err(other),
                },
            )
            .await;
        let freq_khz = info.freq_hz / 1000;
        let can_post = radio_is_ours(&info);
        if can_post {
            info!(
                "[mesh  ] companion ready: {} on {freq_khz} kHz, SF {}, {} Hz, {} dBm",
                info.name, info.sf, info.bw_hz, info.tx_power_dbm
            );
        } else if matches_us_preset(info.freq_hz, info.bw_hz, info.sf, info.cr) {
            warn!(
                "[mesh  ] the companion's transmit power is {} dBm, not {TX_POWER_DBM}; posting stays off",
                info.tx_power_dbm
            );
        } else {
            warn!(
                "[mesh  ] the companion's radio is not the US preset ({freq_khz} kHz, SF {}, {} Hz); posting stays off",
                info.sf, info.bw_hz
            );
        }
        if info.name != HUB_NODE_NAME {
            match self
                .command(companion::set_advert_name(HUB_NODE_NAME))
                .await
            {
                Some(FromCompanion::Ok) => {}
                reply => warn!("[mesh  ] the node name was not set: {}", Shown(&reply)),
            }
        }
        // The hub reads channel messages and its own node list, never the companion's contacts.
        // Each new node the companion adds grows that list, and growing it needs one heap
        // block of twice its size: about 38 KB at 99 entries, which the heap did not have
        // (panic in `allocate_contact_slot` on the Heltec V4, 2026-12-17). So no new contacts.
        for frame in [
            companion::set_manual_add_contacts(),
            companion::set_auto_add_none(),
        ] {
            match self.command(frame).await {
                Some(FromCompanion::Ok) => {}
                reply => warn!(
                    "[mesh  ] the companion may still add contacts: {}",
                    Shown(&reply)
                ),
            }
        }
        // The hub answers posts with 503 until it knows the time, so keep asking.
        let unix = self
            .retry_until(
                companion::get_device_time,
                1,
                "the companion's clock was not read",
                |reply| match reply {
                    FromCompanion::CurrentTime(unix) => Ok(unix),
                    other => Err(other),
                },
            )
            .await;
        with_hub(self.hub, |h| h.on_companion_clock(unix)).await;
        if can_post {
            with_hub(self.hub, |h| h.set_mesh_ready(true)).await;
        }
        can_post
    }

    /// Send the command until `wanted` takes the reply. Warns once, on miss number `warn_at`,
    /// so a companion that is only slow to start does not fill the log.
    async fn retry_until<T>(
        &mut self,
        frame: impl Fn() -> Vec<u8>,
        warn_at: u32,
        failure: &str,
        wanted: impl Fn(FromCompanion) -> Result<T, FromCompanion>,
    ) -> T {
        let mut misses = 0u32;
        loop {
            let reply = match self.command(frame()).await.map(&wanted) {
                Some(Ok(value)) => return value,
                Some(Err(other)) => Some(other),
                None => None,
            };
            misses += 1;
            if misses == warn_at {
                warn!("[mesh  ] {failure}: {}", Shown(&reply));
            }
            Timer::after(IDLE_WAKE).await;
        }
    }

    /// Send one command and wait for its reply, handling the pushes that arrive meanwhile.
    /// `None` when the companion did not take the command or did not answer in time.
    async fn command(&mut self, frame: Vec<u8>) -> Option<FromCompanion> {
        // A reply that came after an earlier command timed out would pass for this one's.
        while let Ok(stale) = TCP_OUT.try_receive() {
            self.push(&stale).await;
        }
        // One deadline for the whole exchange: a stream of pushes cannot stretch the wait, and
        // a companion that never started (its input full) cannot hold the bridge.
        let deadline = Instant::now() + REPLY_WAIT;
        with_deadline(deadline, FRAMES_IN.send((Link::Tcp, frame)))
            .await
            .ok()?;
        loop {
            let frame = with_deadline(deadline, TCP_OUT.receive()).await.ok()?;
            if !is_push(&frame) {
                return Some(companion::parse(&frame));
            }
            self.push(&frame).await;
        }
    }

    /// Handle a frame nobody asked for. A late reply to an earlier command is dropped.
    async fn push(&mut self, frame: &[u8]) {
        if !is_push(frame) {
            return;
        }
        match companion::parse(frame) {
            FromCompanion::RawPacket { bytes, .. } => {
                let (hops, heard) = hub_meshcore_rs::heard(&bytes);
                with_hub(self.hub, |h| h.on_heard(bytes.len(), hops, heard)).await;
            }
            // Read after the current command ends, so replies never interleave.
            FromCompanion::MessageWaiting => self.messages_waiting = true,
            _ => {}
        }
    }

    /// Take the companion's queued messages; the hub keeps the Public channel's.
    async fn sync_messages(&mut self) {
        self.messages_waiting = false;
        for _ in 0..SYNC_BATCH {
            match self.command(companion::sync_next_message()).await {
                Some(FromCompanion::ChannelMessage {
                    channel: 0,
                    hops,
                    sent_unix,
                    text,
                }) => {
                    with_hub(self.hub, |h| h.on_channel_message(hops, sent_unix, &text)).await;
                }
                Some(FromCompanion::NoMoreMessages) => return,
                // Another channel or a direct message: not for the hub's pages.
                Some(FromCompanion::ChannelMessage { .. } | FromCompanion::Other(_)) => {}
                reply => {
                    warn!("[mesh  ] reading messages stopped: {}", Shown(&reply));
                    // Try again shortly rather than at once against a companion that is stuck.
                    Timer::after(IDLE_WAKE).await;
                    break;
                }
            }
        }
        self.messages_waiting = true;
    }
}

/// The companion sends pushes with codes from 0x80 to every app; lower codes reply to the
/// last command.
fn is_push(frame: &[u8]) -> bool {
    frame.first().is_some_and(|&code| code >= 0x80)
}

/// Posting needs the US preset and this board's transmit power (the companion's stored
/// settings override the build's, so a store from another firmware could change them).
fn radio_is_ours(info: &SelfInfo) -> bool {
    matches_us_preset(info.freq_hz, info.bw_hz, info.sf, info.cr)
        && info.tx_power_dbm == TX_POWER_DBM
}

/// A reply for a log line, with a timeout named as one.
struct Shown<'a>(&'a Option<FromCompanion>);

impl core::fmt::Display for Shown<'_> {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self.0 {
            Some(reply) => write!(f, "{reply:?}"),
            None => write!(f, "no reply in {} s", REPLY_WAIT.as_secs()),
        }
    }
}
