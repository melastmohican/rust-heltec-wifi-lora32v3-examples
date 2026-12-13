//! OLED demo. Port of `SimpleDemo.ino`, using `ssd1306` + `embedded-graphics` instead of
//! Heltec's `HT_SSD1306Wire`. Cycles through fonts, text alignment, shapes, circles, a
//! progress bar and the WiFi logo, three seconds each.

#![no_std]
#![no_main]

use core::fmt::Write;

use defmt::info;
use embassy_executor::Spawner;
use embassy_time::{Duration, Instant, Timer};
use embedded_graphics::image::{Image, ImageRaw};
use embedded_graphics::mono_font::MonoTextStyle;
use embedded_graphics::mono_font::ascii::{FONT_6X10, FONT_9X15, FONT_10X20};
use embedded_graphics::pixelcolor::BinaryColor;
use embedded_graphics::prelude::*;
use embedded_graphics::primitives::{Circle, Line, PrimitiveStyle, Rectangle};
use embedded_graphics::text::{Alignment, Baseline, Text, TextStyleBuilder};
use esp_backtrace as _;
use esp_hal::clock::CpuClock;
use esp_hal::timer::timg::TimerGroup;
use esp_println as _;
use heapless::String;
use rust_heltec_wifi_lora32v3_examples::images::{WIFI_LOGO, WIFI_LOGO_HEIGHT, WIFI_LOGO_WIDTH};
use rust_heltec_wifi_lora32v3_examples::{self as board, Oled};

esp_bootloader_esp_idf::esp_app_desc!();

const DEMO_COUNT: u32 = 7;
const DEMO_DURATION: Duration = Duration::from_secs(3);

const ON: BinaryColor = BinaryColor::On;
const OFF: BinaryColor = BinaryColor::Off;

fn text(display: &mut Oled, s: &str, x: i32, y: i32, align: Alignment, big: u8) {
    let style = match big {
        0 => MonoTextStyle::new(&FONT_6X10, ON),
        1 => MonoTextStyle::new(&FONT_9X15, ON),
        _ => MonoTextStyle::new(&FONT_10X20, ON),
    };
    let ts = TextStyleBuilder::new()
        .alignment(align)
        .baseline(Baseline::Top)
        .build();
    let _ = Text::with_text_style(s, Point::new(x, y), style, ts).draw(display);
}

fn draw_demo(display: &mut Oled, mode: u32, counter: u32) {
    let fill = PrimitiveStyle::with_fill(ON);
    let stroke = PrimitiveStyle::with_stroke(ON, 1);
    match mode {
        0 => {
            // Font faces
            text(display, "Hello world", 0, 0, Alignment::Left, 0);
            text(display, "Hello world", 0, 10, Alignment::Left, 1);
            text(display, "Hello world", 0, 26, Alignment::Left, 2);
        }
        1 => {
            // Text flow
            text(display, "Lorem ipsum", 0, 0, Alignment::Left, 0);
            text(display, "dolor sit amet,", 0, 10, Alignment::Left, 0);
            text(display, "consetetur sadipscing", 0, 20, Alignment::Left, 0);
            text(display, "elitr, sed diam", 0, 30, Alignment::Left, 0);
            text(display, "nonumy eirmod tempor", 0, 40, Alignment::Left, 0);
        }
        2 => {
            // Text alignment
            let mut s: String<40> = String::new();
            text(display, "Left aligned (0,0)", 0, 0, Alignment::Left, 0);
            write!(s, "Center aligned (64,27)").unwrap();
            text(display, &s, 64, 27, Alignment::Center, 0);
            s.clear();
            write!(s, "Right aligned (128,52)").unwrap();
            text(display, &s, 128, 52, Alignment::Right, 0);
        }
        3 => {
            // Pixels, rectangles, lines
            for i in 0..10 {
                let _ = Pixel(Point::new(i, i), ON).draw(display);
                let _ = Pixel(Point::new(10 - i, i), ON).draw(display);
            }
            let _ = Rectangle::new(Point::new(12, 12), Size::new(20, 20))
                .into_styled(stroke)
                .draw(display);
            let _ = Rectangle::new(Point::new(14, 14), Size::new(17, 17))
                .into_styled(fill)
                .draw(display);
            let _ = Line::new(Point::new(0, 40), Point::new(19, 40))
                .into_styled(stroke)
                .draw(display);
            let _ = Line::new(Point::new(40, 0), Point::new(40, 19))
                .into_styled(stroke)
                .draw(display);
        }
        4 => {
            // Circles: outlines on the left, nested filled/cleared discs on the right
            for i in 1..8i32 {
                let _ = Circle::with_center(Point::new(32, 32), (i * 3 * 2) as u32)
                    .into_styled(stroke)
                    .draw(display);
                let colour = if i % 2 == 0 { OFF } else { ON };
                let _ = Circle::with_center(Point::new(96, 32), ((32 - i * 3) * 2) as u32)
                    .into_styled(PrimitiveStyle::with_fill(colour))
                    .draw(display);
            }
        }
        5 => {
            // Progress bar
            let progress = (counter / 5) % 100;
            let mut s: String<8> = String::new();
            write!(s, "{}%", progress).unwrap();
            text(display, &s, 64, 15, Alignment::Center, 0);
            let _ = Rectangle::new(Point::new(0, 32), Size::new(120, 10))
                .into_styled(stroke)
                .draw(display);
            let _ = Rectangle::new(Point::new(2, 34), Size::new(116 * progress / 100, 6))
                .into_styled(fill)
                .draw(display);
        }
        _ => {
            // XBM image
            let raw: ImageRaw<BinaryColor> = ImageRaw::new(&WIFI_LOGO, WIFI_LOGO_WIDTH);
            let _ = Image::new(&raw, Point::new(34, 14)).draw(display);
            let _ = WIFI_LOGO_HEIGHT;
        }
    }
}

#[esp_rtos::main]
async fn main(_spawner: Spawner) -> ! {
    let p = esp_hal::init(esp_hal::Config::default().with_cpu_clock(CpuClock::max()));
    let timg0 = TimerGroup::new(p.TIMG0);
    esp_rtos::start(timg0.timer0, p.FROM_CPU_INTR0);

    let (mut oled, _pins) = board::init_oled(p.I2C0, p.GPIO17, p.GPIO18, p.GPIO21, p.GPIO36).await;
    info!("OLED demo running");

    let mut mode = 0;
    let mut counter = 0u32;
    let mut last_switch = Instant::now();
    loop {
        oled.clear_buffer();
        draw_demo(&mut oled, mode, counter);
        let _ = oled.flush();

        if last_switch.elapsed() > DEMO_DURATION {
            mode = (mode + 1) % DEMO_COUNT;
            last_switch = Instant::now();
        }
        counter += 1;
        Timer::after_millis(10).await;
    }
}
