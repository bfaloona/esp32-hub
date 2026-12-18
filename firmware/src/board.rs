//! What the meshcore-rs companion asks of the board: its name, its transmit power and, on the
//! Heltec V4, the front-end switching around each transmission.

use meshcore_fw_core::companion::Board;

/// The SX1262's own output. The M2 has no amplifier after the chip, so 22 dBm is its maximum.
#[cfg(not(feature = "board-heltec-v4"))]
pub const TX_POWER_DBM: i8 = 22;
/// The SX1262's own output. The Heltec V4's front-end amplifier raises 10 dBm to about 22 dBm.
#[cfg(feature = "board-heltec-v4")]
pub const TX_POWER_DBM: i8 = 10;

/// The M2 needs no switching: DIO2 drives its RF switch.
#[cfg(not(feature = "board-heltec-v4"))]
pub struct HubBoard;

#[cfg(feature = "board-heltec-v4")]
pub struct HubBoard {
    pub fem: crate::fem::Fem<'static>,
}

impl Board for HubBoard {
    fn manufacturer(&self) -> &str {
        if cfg!(feature = "board-heltec-v4") {
            "Heltec V4"
        } else {
            "Elecrow ThinkNode M2"
        }
    }

    fn release_board(&self) -> u8 {
        0
    }

    fn max_tx_power_dbm(&self) -> i8 {
        TX_POWER_DBM
    }

    fn has_led(&self) -> bool {
        false
    }

    /// The main loop reads the battery; the companion gets its latest value.
    async fn battery_mv(&mut self) -> u16 {
        crate::battery::LAST_MV.load(core::sync::atomic::Ordering::Relaxed)
    }

    #[cfg(feature = "board-heltec-v4")]
    fn on_tx_start(&mut self) {
        self.fem.tx_mode();
    }

    #[cfg(feature = "board-heltec-v4")]
    fn on_tx_end(&mut self) {
        self.fem.rx_mode();
    }
}
