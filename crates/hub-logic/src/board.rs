//! The board state model: which parts of the hub are on, and what each is estimated to draw.
//!
//! The simulator's /board page switches parts on and off so the owner can learn the
//! tradeoffs. The same model is the starting point for the firmware's power logic.
//!
//! Every current figure is an estimate from a datasheet until POC-1b measures the board.
//! A part with no sourced figure is `None`: it shows as "unknown" and stays out of the total.

/// The battery the run time is worked out for, in mAh.
pub const BATTERY_MAH: u32 = 10_000;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
    Hotspot,
    Radio,
    Screen,
    Processor,
    DisplayBoard,
}

impl Part {
    pub const ALL: [Part; 5] = [
        Part::Hotspot,
        Part::Radio,
        Part::Screen,
        Part::Processor,
        Part::DisplayBoard,
    ];

    /// The name used in the /board form.
    pub fn slug(self) -> &'static str {
        match self {
            Part::Hotspot => "hotspot",
            Part::Radio => "radio",
            Part::Screen => "screen",
            Part::Processor => "processor",
            Part::DisplayBoard => "display",
        }
    }

    pub fn from_slug(slug: &str) -> Option<Part> {
        Part::ALL.into_iter().find(|part| part.slug() == slug)
    }

    pub fn name(self) -> &'static str {
        match self {
            Part::Hotspot => "Hotspot",
            Part::Radio => "LoRa radio",
            Part::Screen => "Small screen",
            Part::Processor => "Processor",
            Part::DisplayBoard => "Display board",
        }
    }

    /// The words for the two states. Most parts are on or off; the processor never is off.
    pub fn state_label(self, on: bool) -> &'static str {
        match (self, on) {
            (Part::Processor, true) => "Awake",
            (Part::Processor, false) => "Light sleep",
            (_, true) => "On",
            (_, false) => "Off",
        }
    }

    pub fn about(self) -> &'static str {
        match self {
            Part::Hotspot => "The Wi-Fi network that phones join to reach these pages.",
            Part::Radio => "The SX1262 chip that listens for MeshCore messages.",
            Part::Screen => "The 1.3 inch OLED on the core board.",
            Part::Processor => {
                "The ESP32-S3. In light sleep it pauses until the radio or a timer wakes it."
            }
            Part::DisplayBoard => "The 7 inch touchscreen board. Powering it is expanded mode.",
        }
    }

    /// Estimated current in microamps while the part is on. `None` means no sourced figure.
    pub fn on_ua(self) -> Option<u32> {
        match self {
            // 88 mA for the chip with Wi-Fi listening, less the 32.9 mA counted for the processor.
            Part::Hotspot => Some(88_000 - 32_900),
            Part::Radio => Some(4_600),
            Part::Processor => Some(32_900),
            // The middle of the RT-17 (display board power) sum at the board's 5 V input,
            // backlight at 100 %.
            Part::DisplayBoard => Some(735_000),
            Part::Screen => None,
        }
    }

    /// Estimated current in microamps while the part is off (or in light sleep).
    pub fn off_ua(self) -> Option<u32> {
        match self {
            Part::Radio => Some(1),
            Part::Processor => Some(240),
            Part::Hotspot | Part::Screen | Part::DisplayBoard => Some(0),
        }
    }

    /// Where the figure comes from, and what it leaves out.
    pub fn source(self) -> &'static str {
        match self {
            Part::Hotspot => {
                "ESP32-S3 Series Datasheet v2.2, table 5-7: 88 mA for the chip with Wi-Fi \
                 listening, less the 32.9 mA counted under Processor. Transmit bursts peak at \
                 283 to 340 mA. Espressif publishes no average for a hotspot, so the real \
                 figure is higher."
            }
            Part::Radio => {
                "Semtech SX1261/2 datasheet rev 1.2, table 3-5: 4.6 mA receiving LoRa at \
                 125 kHz with the DC-DC regulator (8.8 mA with the LDO regulator; which one \
                 the board uses is not known). Sleep is 0.6 µA."
            }
            Part::Screen => {
                "No sourced figure. The SH1106 driver datasheet gives only maximum values \
                 with no panel attached."
            }
            Part::Processor => {
                "ESP32-S3 Series Datasheet v2.2, table 5-9: 32.9 mA at 240 MHz with both \
                 cores idle and Wi-Fi off. Table 5-10: 240 µA in light sleep. The board's \
                 module has extra memory (PSRAM), which the datasheet says can draw more."
            }
            Part::DisplayBoard => {
                "RT-17 (display board power) sums the parts' datasheets: about 0.52 to 0.95 A at \
                 the board's 5 V input with the backlight at 100 %, most of it the backlight. \
                 Elecrow's wiki says 8 to 10 W. Not measured, and the video stream has no \
                 published figure, so the real figure is likely higher. The total uses the \
                 middle, 735 mA, at 5 V; the battery current is higher still. With the screen \
                 off and the chip in light sleep, the estimate is 1.5 to 10 mA."
            }
        }
    }

    /// What the real board would do on this switch. Logged as a teaching line.
    pub fn teach(self, on: bool) -> &'static str {
        match (self, on) {
            (Part::Hotspot, true) => {
                "hotspot on: the real board would start its Wi-Fi network so phones can join"
            }
            (Part::Hotspot, false) => {
                "hotspot off (standby): the real board would stop its Wi-Fi network. Phones lose the pages; the radio keeps storing messages"
            }
            (Part::Radio, true) => "LoRa radio on: the real board would set the SX1262 to receive",
            (Part::Radio, false) => {
                "LoRa radio off: the real board would put the SX1262 to sleep. Messages sent meanwhile are missed"
            }
            (Part::Screen, true) => "small screen on: the real board would light the OLED",
            (Part::Screen, false) => {
                "small screen off: the real board would blank the OLED. Status stays on the web pages"
            }
            (Part::Processor, true) => {
                "processor awake: the real board would run at full speed again"
            }
            (Part::Processor, false) => {
                "processor in light sleep: the real board would pause until the radio or a timer wakes it. Wi-Fi powers down, so the hotspot stops"
            }
            (Part::DisplayBoard, true) => {
                "display board on (expanded mode): the real board would switch power to the display board"
            }
            (Part::DisplayBoard, false) => {
                "display board off (core mode): the real board would cut power to the display board"
            }
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    /// The display board is on.
    Expanded,
    /// Only the core board runs, with the hotspot up.
    Core,
    /// Core board only, hotspot down. The radio still listens.
    Standby,
}

impl Mode {
    pub fn name(self) -> &'static str {
        match self {
            Mode::Expanded => "expanded mode",
            Mode::Core => "core mode",
            Mode::Standby => "standby",
        }
    }
}

/// Elecrow's whole-board figures, for comparison with the per-part total.
pub const ELECROW_SCREEN_OFF_UA: u32 = 136_000;
pub const ELECROW_SOURCE: &str = "Elecrow ThinkNode M2 datasheet V1.0, section 8, at 4.2 V: 136 mA with the screen off, \
     188 mA receiving, 217 mA sending, 260 mA with everything on. Elecrow does not say what \
     was running. Section 6 of the same datasheet gives different receive and send figures.";

pub struct Board {
    on: [bool; Part::ALL.len()],
}

impl Default for Board {
    /// Core mode: everything on the core board is on, the display board is off.
    fn default() -> Self {
        Board {
            on: [true, true, true, true, false],
        }
    }
}

impl Board {
    /// The switch position. See [`Board::hotspot_up`] for whether the hotspot can run.
    pub fn is_on(&self, part: Part) -> bool {
        self.on[part as usize]
    }

    pub fn set(&mut self, part: Part, on: bool) {
        self.on[part as usize] = on;
    }

    /// The hotspot needs its switch on and the processor awake: light sleep powers Wi-Fi down.
    pub fn hotspot_up(&self) -> bool {
        self.is_on(Part::Hotspot) && self.is_on(Part::Processor)
    }

    pub fn mode(&self) -> Mode {
        if self.is_on(Part::DisplayBoard) {
            Mode::Expanded
        } else if self.hotspot_up() {
            Mode::Core
        } else {
            Mode::Standby
        }
    }

    /// The estimate for one part in its current state, in microamps.
    pub fn part_ua(&self, part: Part) -> Option<u32> {
        let running = match part {
            Part::Hotspot => self.hotspot_up(),
            _ => self.is_on(part),
        };
        if running { part.on_ua() } else { part.off_ua() }
    }

    /// The sum of the parts that have a figure, in microamps.
    pub fn total_ua(&self) -> u32 {
        Part::ALL
            .into_iter()
            .filter_map(|part| self.part_ua(part))
            .sum()
    }

    /// Parts that are on but have no figure, so the total leaves them out.
    pub fn unknown_parts(&self) -> impl Iterator<Item = Part> {
        Part::ALL
            .into_iter()
            .filter(|&part| self.part_ua(part).is_none())
    }
}

/// Hours a battery lasts at a steady current. Ignores regulator loss and battery aging.
pub fn run_time_hours(battery_mah: u32, current_ua: u32) -> u32 {
    if current_ua == 0 {
        return u32::MAX;
    }
    let current_ua = u64::from(current_ua);
    // Rounded to the nearest hour.
    ((u64::from(battery_mah) * 1000 + current_ua / 2) / current_ua) as u32
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_new_board_is_in_core_mode() {
        assert_eq!(Board::default().mode(), Mode::Core);
    }

    #[test]
    fn total_adds_the_parts_that_are_on() {
        // Processor 32.9 + hotspot 55.1 + radio 4.6 mA. The screen has no figure.
        assert_eq!(Board::default().total_ua(), 92_600);
    }

    #[test]
    fn a_part_with_no_figure_is_listed_as_unknown() {
        let board = Board::default();
        assert_eq!(
            board.unknown_parts().collect::<alloc::vec::Vec<_>>(),
            [Part::Screen]
        );
    }

    #[test]
    fn run_time_divides_the_battery_by_the_total() {
        assert_eq!(run_time_hours(BATTERY_MAH, 92_600), 108);
    }

    #[test]
    fn hotspot_off_is_standby_and_leaves_its_current_out() {
        let mut board = Board::default();
        board.set(Part::Hotspot, false);
        assert_eq!(board.mode(), Mode::Standby);
        assert_eq!(board.total_ua(), 37_500);
    }

    #[test]
    fn light_sleep_takes_the_hotspot_down_even_with_its_switch_on() {
        let mut board = Board::default();
        board.set(Part::Processor, false);
        assert!(board.is_on(Part::Hotspot));
        assert!(!board.hotspot_up());
        assert_eq!(board.total_ua(), 240 + 4_600);
    }

    #[test]
    fn display_board_on_is_expanded_mode() {
        let mut board = Board::default();
        board.set(Part::DisplayBoard, true);
        assert_eq!(board.mode(), Mode::Expanded);
    }
}
