//! The core board's 128 x 64 OLED on I2C: an SSD1306 on the Heltec V4, an SH1106 on the
//! ThinkNode M2. Both take the same page and column commands; the SH1106's memory is
//! 132 columns wide with the panel at column 2, and their start-up lists differ.
//!
//! A screen that does not answer must not stop the hub: start-up gives `None`, and a failed
//! frame is drawn again on the next change.

use alloc::string::String;
use alloc::vec::Vec;
use core::convert::Infallible;

use embassy_time::{Duration, with_timeout};
use embedded_graphics::mono_font::MonoTextStyle;
use embedded_graphics::mono_font::ascii::FONT_6X10;
use embedded_graphics::pixelcolor::BinaryColor;
use embedded_graphics::prelude::*;
use embedded_graphics::text::{Baseline, Text};
use esp_hal::Async;
use esp_hal::i2c::master::I2c;
use log::info;

const ADDRESS: u8 = 0x3C;
const WIDTH: usize = 128;
const PAGES: usize = 8;
/// One line per 16 pixel rows: four lines of the 10 pixel font, with space between.
const LINE_HEIGHT: i32 = 16;
/// Longer than a full page write takes at 400 kHz (about 3 ms).
const WRITE_TIMEOUT: Duration = Duration::from_millis(20);

/// The first byte of each I2C write: what the rest of the write is.
const COMMANDS: u8 = 0x00;
const DATA: u8 = 0x40;
const DISPLAY_OFF: u8 = 0xAE;
const DISPLAY_ON: u8 = 0xAF;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Controller {
    /// Heltec V4.
    Ssd1306,
    /// ThinkNode M2.
    Sh1106,
}

impl Controller {
    /// Start-up commands, ending with the display on. Clock, multiplex 64, no offset, start
    /// line 0, charge pump or DC-DC, mirrored to match the panel, contrast, precharge, VCOMH.
    fn start_up(self) -> &'static [u8] {
        match self {
            // 0x20 0x02: page addressing, the SH1106's only mode.
            Controller::Ssd1306 => &[
                0xAE, 0xD5, 0x80, 0xA8, 0x3F, 0xD3, 0x00, 0x40, 0x8D, 0x14, 0x20, 0x02, 0xA1, 0xC8,
                0xDA, 0x12, 0x81, 0xCF, 0xD9, 0xF1, 0xDB, 0x40, 0xA4, 0xA6, 0xAF,
            ],
            Controller::Sh1106 => &[
                0xAE, 0xD5, 0x80, 0xA8, 0x3F, 0xD3, 0x00, 0x40, 0xAD, 0x8B, 0xA1, 0xC8, 0xDA, 0x12,
                0x81, 0x80, 0xD9, 0x22, 0xDB, 0x35, 0xA4, 0xA6, 0xAF,
            ],
        }
    }

    fn first_column(self) -> u8 {
        match self {
            Controller::Ssd1306 => 0,
            Controller::Sh1106 => 2,
        }
    }
}

/// The picture in the controller's layout: each byte is 8 rows of one column of a page.
struct Frame([u8; WIDTH * PAGES]);

impl OriginDimensions for Frame {
    fn size(&self) -> Size {
        Size::new(WIDTH as u32, (PAGES * 8) as u32)
    }
}

impl DrawTarget for Frame {
    type Color = BinaryColor;
    type Error = Infallible;

    fn draw_iter<I>(&mut self, pixels: I) -> Result<(), Infallible>
    where
        I: IntoIterator<Item = Pixel<BinaryColor>>,
    {
        for Pixel(point, color) in pixels {
            let (Ok(x), Ok(y)) = (usize::try_from(point.x), usize::try_from(point.y)) else {
                continue;
            };
            if x >= WIDTH || y >= PAGES * 8 {
                continue;
            }
            let byte = &mut self.0[y / 8 * WIDTH + x];
            let bit = 1 << (y % 8);
            if color.is_on() {
                *byte |= bit;
            } else {
                *byte &= !bit;
            }
        }
        Ok(())
    }
}

pub struct Screen {
    i2c: I2c<'static, Async>,
    controller: Controller,
    frame: Frame,
    /// What the panel shows now. Set only after a whole frame went through.
    shown: Option<Vec<String>>,
    /// A failed write was logged; stay quiet until a frame goes through again.
    failing: bool,
}

impl Screen {
    /// Start the controller. `None`, with one log line, if it does not answer.
    pub async fn start(i2c: I2c<'static, Async>, controller: Controller) -> Option<Screen> {
        let mut screen = Screen {
            i2c,
            controller,
            frame: Frame([0; WIDTH * PAGES]),
            shown: None,
            failing: false,
        };
        match screen.commands(controller.start_up()).await {
            Ok(()) => {
                info!("[screen] OLED found ({controller:?} at 0x{ADDRESS:02X})");
                Some(screen)
            }
            Err(error) => {
                info!(
                    "[screen] OLED not found ({controller:?} at 0x{ADDRESS:02X}: {error}); no screen"
                );
                None
            }
        }
    }

    /// Show the lines, one per 16 pixel rows. An empty list turns the panel off.
    /// Does nothing when the lines are already shown.
    pub async fn show(&mut self, lines: &[String]) {
        if self.shown.as_deref() == Some(lines) {
            return;
        }
        let result = if lines.is_empty() {
            self.commands(&[DISPLAY_OFF]).await
        } else {
            self.draw(lines).await
        };
        match result {
            Ok(()) => {
                self.shown = Some(lines.to_vec());
                self.failing = false;
            }
            Err(error) => {
                self.shown = None;
                if !self.failing {
                    info!(
                        "[screen] OLED stopped answering ({error}); trying again on the next change"
                    );
                    self.failing = true;
                }
            }
        }
    }

    async fn draw(&mut self, lines: &[String]) -> Result<(), &'static str> {
        self.frame.0.fill(0);
        let style = MonoTextStyle::new(&FONT_6X10, BinaryColor::On);
        for (row, line) in (0..).zip(lines) {
            let at = Point::new(0, row * LINE_HEIGHT);
            let Ok(_) = Text::with_baseline(line, at, style, Baseline::Top).draw(&mut self.frame);
        }
        let column = self.controller.first_column();
        let mut data = [0u8; 1 + WIDTH];
        data[0] = DATA;
        for page in 0..PAGES {
            self.commands(&[0xB0 | page as u8, column & 0x0F, 0x10 | column >> 4])
                .await?;
            data[1..].copy_from_slice(&self.frame.0[page * WIDTH..][..WIDTH]);
            self.write(&data).await?;
        }
        self.commands(&[DISPLAY_ON]).await
    }

    async fn commands(&mut self, commands: &[u8]) -> Result<(), &'static str> {
        let mut bytes = [0u8; 32];
        bytes[0] = COMMANDS;
        bytes[1..=commands.len()].copy_from_slice(commands);
        self.write(&bytes[..=commands.len()]).await
    }

    async fn write(&mut self, bytes: &[u8]) -> Result<(), &'static str> {
        match with_timeout(WRITE_TIMEOUT, self.i2c.write_async(ADDRESS, bytes)).await {
            Ok(Ok(())) => Ok(()),
            Ok(Err(_)) => Err("no answer on I2C"),
            Err(_) => Err("I2C timed out"),
        }
    }
}
