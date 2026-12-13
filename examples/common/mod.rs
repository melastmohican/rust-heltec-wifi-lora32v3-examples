//! OLED helpers shared by the examples (`mod common;`).
//!
//! OLED (SSD1306, I2C 0x3C): SDA=17, SCL=18, RST=21. Vext (powers the OLED): GPIO36, active low.

#![allow(dead_code)]

pub mod images;

use esp_hal::Blocking;
use esp_hal::gpio::{Level, Output, OutputConfig};
use esp_hal::i2c::master::{Config as I2cConfig, I2c};
use esp_hal::peripherals::{GPIO17, GPIO18, GPIO21, GPIO36, I2C0};
use esp_hal::time::Rate;
use ssd1306::mode::BufferedGraphicsMode;
use ssd1306::prelude::*;
use ssd1306::{I2CDisplayInterface, Ssd1306};

/// The SSD1306 display type used by the OLED examples.
pub type Oled = Ssd1306<
    I2CInterface<I2c<'static, Blocking>>,
    DisplaySize128x64,
    BufferedGraphicsMode<DisplaySize128x64>,
>;

/// Keeps the Vext and OLED reset pins driven for as long as it is alive.
pub struct OledPins {
    _vext: Output<'static>,
    _rst: Output<'static>,
}

/// Power the OLED through Vext, pulse its reset line and bring up the SSD1306.
pub async fn init_oled(
    i2c0: I2C0<'static>,
    sda: GPIO17<'static>,
    scl: GPIO18<'static>,
    rst: GPIO21<'static>,
    vext: GPIO36<'static>,
) -> (Oled, OledPins) {
    // Vext is active low.
    let vext = Output::new(vext, Level::Low, OutputConfig::default());
    embassy_time::Timer::after_millis(100).await;

    let mut rst = Output::new(rst, Level::Low, OutputConfig::default());
    embassy_time::Timer::after_millis(20).await;
    rst.set_high();
    embassy_time::Timer::after_millis(20).await;

    let i2c = I2c::new(
        i2c0,
        I2cConfig::default().with_frequency(Rate::from_khz(400)),
    )
    .unwrap()
    .with_sda(sda)
    .with_scl(scl);

    let mut display = Ssd1306::new(
        I2CDisplayInterface::new(i2c),
        DisplaySize128x64,
        DisplayRotation::Rotate0,
    )
    .into_buffered_graphics_mode();
    display.init().unwrap();
    (
        display,
        OledPins {
            _vext: vext,
            _rst: rst,
        },
    )
}

/// Clear the display and draw up to six lines of text (6x10 font), then flush.
pub fn show_lines(display: &mut Oled, lines: &[&str]) {
    use embedded_graphics::mono_font::MonoTextStyle;
    use embedded_graphics::mono_font::ascii::FONT_6X10;
    use embedded_graphics::pixelcolor::BinaryColor;
    use embedded_graphics::prelude::*;
    use embedded_graphics::text::{Baseline, Text};

    display.clear_buffer();
    let style = MonoTextStyle::new(&FONT_6X10, BinaryColor::On);
    for (i, line) in lines.iter().enumerate() {
        let _ = Text::with_baseline(line, Point::new(0, i as i32 * 10), style, Baseline::Top)
            .draw(display);
    }
    let _ = display.flush();
}
