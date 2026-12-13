//! I2C bus scanner for the Heltec WiFi LoRa 32 V3, ported from the Waveshare example of the same name.
//!
//! Powers the OLED through Vext, scans I2C0 (SDA=GPIO17, SCL=GPIO18) for addresses 0x08 to 0x77 and
//! lists what answers on the OLED and in the `defmt` log. The OLED itself shows up at 0x3C. Wire a
//! sensor to the same pins to see it appear, then press reset to scan again.
//!
//! ```bash
//! cargo run --release --example i2c_scan
//! ```

#![no_std]
#![no_main]

use core::fmt::Write;

use defmt::info;
use embassy_executor::Spawner;
use embassy_time::{Duration, Timer};
use esp_backtrace as _;
use esp_hal::clock::CpuClock;
use esp_hal::timer::timg::TimerGroup;
use esp_println as _;
use heapless::String;

mod common;

esp_bootloader_esp_idf::esp_app_desc!();

/// The most lines `show_lines` can draw (6x10 font on 64 pixels).
const MAX_LINES: usize = 6;

fn device_name(addr: u8) -> &'static str {
    match addr {
        0x3C | 0x3D => "SSD1306 OLED",
        0x40 => "INA219/SHT/HTU",
        0x44 | 0x45 => "SHT3x/OPT3001",
        0x48 => "ADS1115/TMP102",
        0x51 => "PCF8563 RTC",
        0x68 => "DS3231/MPU6050",
        0x69 => "MPU6050",
        0x76 | 0x77 => "BME/BMP280",
        _ => "unknown",
    }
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

    let _pins = common::power_oled(peripherals.GPIO21, peripherals.GPIO36).await;
    let mut i2c = common::oled_i2c(peripherals.I2C0, peripherals.GPIO17, peripherals.GPIO18);

    info!("Scanning I2C0 (SDA=GPIO17, SCL=GPIO18) ...");
    let mut found = [0u8; 16];
    let mut count = 0usize;
    for addr in 0x08u8..=0x77 {
        if i2c.write(addr, &[]).is_ok() {
            info!("I2C -> found 0x{=u8:02x} ({})", addr, device_name(addr));
            if count < found.len() {
                found[count] = addr;
                count += 1;
            }
        }
    }
    info!("Scan complete, {} device(s)", count);

    let mut display = common::oled_from_i2c(i2c);

    let mut title: String<24> = String::new();
    let _ = write!(title, "I2C scan: {} found", count);
    let mut lines: [String<24>; MAX_LINES] = core::array::from_fn(|_| String::new());
    let _ = lines[0].push_str(title.as_str());
    // The title takes one line, the rest list devices (at most five fit; the log has them all).
    for (line, &addr) in lines[1..].iter_mut().zip(found.iter().take(count)) {
        let _ = write!(line, "0x{:02X} {}", addr, device_name(addr));
    }
    let mut refs = [""; MAX_LINES];
    for (r, l) in refs.iter_mut().zip(lines.iter()) {
        *r = l.as_str();
    }
    common::show_lines(&mut display, &refs);

    loop {
        Timer::after(Duration::from_secs(60)).await;
    }
}
