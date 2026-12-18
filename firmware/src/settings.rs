//! The hub's own setting in flash: the hotspot password of LF-9 (hotspot password), in the
//! last 4 KiB sector of the `hub` region. The rules are `hub_logic::hotspot`'s.

use hub_logic::hotspot::{self, HotspotPassword, Origin};
use hub_logic::message_log::SECTOR_BYTES;
use log::{info, warn};

use crate::kept::Region;
use crate::mesh::OpenStore;

/// This start's hotspot password: the kept one, or `fresh`, kept if the flash allows.
/// Logs one line on where it came from.
pub fn hotspot_password(opened: Option<&OpenStore>, fresh: HotspotPassword) -> HotspotPassword {
    let Some((store, Some((base, len)))) = opened else {
        warn!("[web   ] no hub partition: a new hotspot password for this start only");
        return fresh;
    };
    let mut sector = Region {
        store: &mut store.borrow_mut(),
        base: base + len - SECTOR_BYTES,
    };
    let (password, origin) = hotspot::load(&mut sector, fresh);
    match origin {
        Origin::Kept => info!("[web   ] hotspot password read from flash"),
        Origin::Made => info!("[web   ] new hotspot password, kept in flash"),
        Origin::Replaced => {
            warn!("[web   ] the kept hotspot password was damaged; a new one is kept in flash")
        }
        Origin::ThisStartOnly(reason) => {
            warn!("[web   ] {reason}: a new hotspot password for this start only")
        }
    }
    password
}
