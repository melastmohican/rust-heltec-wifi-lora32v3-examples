//! PDQ-style graphics benchmark for the Heltec WiFi LoRa 32 V3 OLED, ported from the Waveshare
//! example of the same name (which is inspired by Xark's PDQ graphicstest for Arduino).
//!
//! Runs 13 `embedded-graphics` tests on the 128x64 monochrome SSD1306. Each test draws into the
//! frame buffer, which is timed, and then flushes it to the panel over I2C, which is timed
//! separately as "Display Flush". The results go to the `defmt` log and a three page scorecard
//! that loops on the OLED. Times are microseconds.
//!
//! ```bash
//! cargo run --release --example pdqgraphicstest
//! ```

#![no_std]
#![no_main]

use core::fmt::Write;

use defmt::info;
use embassy_executor::Spawner;
use embassy_time::{Duration, Instant, Timer};
use embedded_graphics::mono_font::MonoTextStyle;
use embedded_graphics::mono_font::ascii::FONT_6X10;
use embedded_graphics::pixelcolor::BinaryColor;
use embedded_graphics::prelude::*;
use embedded_graphics::primitives::{
    Circle, CornerRadii, Line, PrimitiveStyle, Rectangle, RoundedRectangle, Triangle,
};
use embedded_graphics::text::{Baseline, Text};
use esp_backtrace as _;
use esp_hal::clock::CpuClock;
use esp_hal::timer::timg::TimerGroup;
use esp_println as _;
use heapless::String;

mod common;
use common::Oled;

esp_bootloader_esp_idf::esp_app_desc!();

const W: i32 = 128;
const H: i32 = 64;
const ON: BinaryColor = BinaryColor::On;
const OFF: BinaryColor = BinaryColor::Off;

/// Runs `draw`, returns how long it took in microseconds.
fn timed(display: &mut Oled, draw: impl FnOnce(&mut Oled)) -> u32 {
    let start = Instant::now();
    draw(display);
    start.elapsed().as_micros() as u32
}

fn test_fill_screen(d: &mut Oled) {
    for _ in 0..3 {
        d.clear(ON).unwrap();
        d.clear(OFF).unwrap();
    }
}

fn test_text(d: &mut Oled) {
    d.clear(OFF).unwrap();
    let style = MonoTextStyle::new(&FONT_6X10, ON);
    let lines = [
        "Hello World!",
        "1234.56  0xDEADBEEF",
        "Groop, I implore",
        "thee, my foonting",
        "turlingdromes.",
        "see if I don't!",
    ];
    for (i, line) in lines.iter().enumerate() {
        let _ =
            Text::with_baseline(line, Point::new(0, i as i32 * 10), style, Baseline::Top).draw(d);
    }
}

fn test_pixels(d: &mut Oled) {
    for y in 0..H {
        for x in 0..W {
            let on = (x ^ y) & 4 != 0 || (x * y) & 8 != 0;
            Pixel(Point::new(x, y), BinaryColor::from(on))
                .draw(d)
                .unwrap();
        }
    }
}

fn test_lines(d: &mut Oled) {
    d.clear(OFF).unwrap();
    let style = PrimitiveStyle::with_stroke(ON, 1);
    // Fans from each of the four corners.
    let corners = [(0, 0), (W - 1, 0), (0, H - 1), (W - 1, H - 1)];
    for (cx, cy) in corners {
        let mut x = 0;
        while x < W {
            let far_y = if cy == 0 { H - 1 } else { 0 };
            Line::new(Point::new(cx, cy), Point::new(x, far_y))
                .into_styled(style)
                .draw(d)
                .unwrap();
            x += 6;
        }
        let mut y = 0;
        while y < H {
            let far_x = if cx == 0 { W - 1 } else { 0 };
            Line::new(Point::new(cx, cy), Point::new(far_x, y))
                .into_styled(style)
                .draw(d)
                .unwrap();
            y += 6;
        }
    }
}

fn test_fast_lines(d: &mut Oled) {
    d.clear(OFF).unwrap();
    let style = PrimitiveStyle::with_stroke(ON, 1);
    let mut y = 0;
    while y < H {
        Line::new(Point::new(0, y), Point::new(W - 1, y))
            .into_styled(style)
            .draw(d)
            .unwrap();
        y += 5;
    }
    let mut x = 0;
    while x < W {
        Line::new(Point::new(x, 0), Point::new(x, H - 1))
            .into_styled(style)
            .draw(d)
            .unwrap();
        x += 5;
    }
}

/// Alternate on and off per ring so the nested shapes stay visible without gray levels.
fn ring_color(step: i32) -> BinaryColor {
    BinaryColor::from(step % 2 == 0)
}

fn test_filled_rects(d: &mut Oled) {
    d.clear(OFF).unwrap();
    let (cx, cy) = (W / 2, H / 2);
    let mut i = H;
    let mut step = 0;
    while i > 0 {
        let half = i / 2;
        Rectangle::new(
            Point::new(cx - half, cy - half),
            Size::new(i as u32, i as u32),
        )
        .into_styled(PrimitiveStyle::with_fill(ring_color(step)))
        .draw(d)
        .unwrap();
        i -= 4;
        step += 1;
    }
}

fn test_rects(d: &mut Oled) {
    d.clear(OFF).unwrap();
    let (cx, cy) = (W / 2, H / 2);
    let style = PrimitiveStyle::with_stroke(ON, 1);
    let mut i = 2;
    while i < H {
        let half = i / 2;
        Rectangle::new(
            Point::new(cx - half, cy - half),
            Size::new(i as u32, i as u32),
        )
        .into_styled(style)
        .draw(d)
        .unwrap();
        i += 4;
    }
}

fn triangle(cx: i32, cy: i32, i: i32) -> Triangle {
    Triangle::new(
        Point::new(cx, cy - i),
        Point::new(cx - i, cy + i),
        Point::new(cx + i, cy + i),
    )
}

fn test_filled_triangles(d: &mut Oled) {
    d.clear(OFF).unwrap();
    let (cx, cy) = (W / 2 - 1, H / 2 - 1);
    let mut i = 29;
    let mut step = 0;
    while i > 3 {
        triangle(cx, cy, i)
            .into_styled(PrimitiveStyle::with_fill(ring_color(step)))
            .draw(d)
            .unwrap();
        i -= 3;
        step += 1;
    }
}

fn test_triangles(d: &mut Oled) {
    d.clear(OFF).unwrap();
    let (cx, cy) = (W / 2 - 1, H / 2 - 1);
    let style = PrimitiveStyle::with_stroke(ON, 1);
    let mut i = 0;
    while i < 30 {
        triangle(cx, cy, i).into_styled(style).draw(d).unwrap();
        i += 3;
    }
}

fn test_filled_circles(d: &mut Oled, radius: u32) {
    d.clear(OFF).unwrap();
    let r = radius as i32;
    let style = PrimitiveStyle::with_fill(ON);
    let mut x = r;
    while x < W {
        let mut y = r;
        while y < H {
            Circle::new(Point::new(x - r, y - r), radius * 2)
                .into_styled(style)
                .draw(d)
                .unwrap();
            y += r * 2;
        }
        x += r * 2;
    }
}

fn test_circles(d: &mut Oled, radius: u32) {
    d.clear(OFF).unwrap();
    let r = radius as i32;
    let style = PrimitiveStyle::with_stroke(ON, 1);
    let mut x = 0;
    while x < W + r {
        let mut y = 0;
        while y < H + r {
            Circle::new(Point::new(x - r, y - r), radius * 2)
                .into_styled(style)
                .draw(d)
                .unwrap();
            y += r * 2;
        }
        x += r * 2;
    }
}

fn round_rect(cx: i32, cy: i32, i: i32) -> RoundedRectangle {
    let corner = (i / 8) as u32;
    RoundedRectangle::new(
        Rectangle::new(
            Point::new(cx - i / 2, cy - i / 2),
            Size::new(i as u32, i as u32),
        ),
        CornerRadii::new(Size::new(corner, corner)),
    )
}

fn test_filled_round_rects(d: &mut Oled) {
    d.clear(OFF).unwrap();
    let (cx, cy) = (W / 2, H / 2);
    let mut i = H - 1;
    let mut step = 0;
    while i > 10 {
        round_rect(cx, cy, i)
            .into_styled(PrimitiveStyle::with_fill(ring_color(step)))
            .draw(d)
            .unwrap();
        i -= 4;
        step += 1;
    }
}

fn test_round_rects(d: &mut Oled) {
    d.clear(OFF).unwrap();
    let (cx, cy) = (W / 2, H / 2);
    let style = PrimitiveStyle::with_stroke(ON, 1);
    let mut i = 10;
    while i < H - 1 {
        round_rect(cx, cy, i).into_styled(style).draw(d).unwrap();
        i += 4;
    }
}

/// Flush the changed part of the frame buffer to the panel, returning the time it took in microseconds.
fn flush(display: &mut Oled) -> u32 {
    let start = Instant::now();
    display.flush().unwrap();
    start.elapsed().as_micros() as u32
}

#[allow(
    clippy::large_stack_frames,
    reason = "it's not unusual to allocate larger buffers etc. in main"
)]
#[esp_rtos::main]
async fn main(_spawner: Spawner) -> ! {
    let config = esp_hal::Config::default().with_cpu_clock(CpuClock::max());
    let peripherals = esp_hal::init(config);
    let timg0 = TimerGroup::new(peripherals.TIMG0);
    esp_rtos::start(timg0.timer0, peripherals.FROM_CPU_INTR0);

    let (mut display, _pins) = common::init_oled(
        peripherals.I2C0,
        peripherals.GPIO17,
        peripherals.GPIO18,
        peripherals.GPIO21,
        peripherals.GPIO36,
    )
    .await;

    info!("=== PDQ graphicstest, Heltec WiFi LoRa 32 V3 (128x64 monochrome) ===");

    // Each test: draw (timed), log, flush so it can be seen, pause.
    let mut results: [(&str, u32); 14] = [("", 0); 14];
    let mut n = 0;
    macro_rules! bench {
        ($name:expr, $draw:expr) => {{
            let us = timed(&mut display, $draw);
            info!("{}: {} us", $name, us);
            flush(&mut display);
            Timer::after(Duration::from_millis(400)).await;
            results[n] = ($name, us);
            n += 1;
        }};
    }

    bench!("Screen fill", test_fill_screen);
    bench!("Text", test_text);
    bench!("Pixels", test_pixels);
    bench!("Lines", test_lines);
    bench!("H/V Lines", test_fast_lines);
    bench!("Rectangles F", test_filled_rects);
    bench!("Rectangles", test_rects);
    bench!("Triangles F", test_filled_triangles);
    bench!("Triangles", test_triangles);
    bench!("Circles F", |d: &mut Oled| test_filled_circles(d, 5));
    bench!("Circles", |d: &mut Oled| test_circles(d, 5));
    bench!("RoundRects F", test_filled_round_rects);
    bench!("RoundRects", test_round_rects);

    // The driver only sends the area that changed, so touch every pixel first for a full frame.
    test_pixels(&mut display);
    let us_flush = flush(&mut display);
    info!("Display Flush: {} us", us_flush);
    results[n] = ("Display Flush", us_flush);

    info!("=== Benchmark complete ===");

    // Scorecard: 14 rows, a title and four rows per page, three pages of up to five rows.
    let style = MonoTextStyle::new(&FONT_6X10, ON);
    loop {
        for (page, rows) in results.chunks(5).enumerate() {
            display.clear(OFF).unwrap();
            let mut title: String<24> = String::new();
            let _ = write!(title, "PDQ us  {}/3", page + 1);
            let _ = Text::with_baseline(&title, Point::new(0, 0), style, Baseline::Top)
                .draw(&mut display);
            for (i, (name, us)) in rows.iter().enumerate() {
                let mut row: String<24> = String::new();
                // Name left, value right-aligned in a 21 character line.
                let _ = write!(row, "{:<13}{:>8}", name, us);
                let _ = Text::with_baseline(
                    &row,
                    Point::new(0, (i as i32 + 1) * 10),
                    style,
                    Baseline::Top,
                )
                .draw(&mut display);
            }
            let _ = display.flush();
            Timer::after(Duration::from_secs(3)).await;
        }
    }
}
