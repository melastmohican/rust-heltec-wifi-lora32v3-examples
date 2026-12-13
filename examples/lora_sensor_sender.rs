//! LoRa sensor-data sender with OLED status. Port of `arduino_lora_sender.ino`.
//!
//! Every 10 s sends a 12-byte packet: chip ID (6 bytes, the MAC in `ESP.getEfuseMac()` byte
//! order), MCU temperature (f32 LE) and a packet counter (u16 LE). 915 MHz, BW 125 kHz,
//! SF10, CR 4/5, 14 dBm. NOTE: the temperature field is NaN, see `mcu_temperature_c`. Pair it with the Arduino `arduino_lora_receiver` sketch or the
//! `lora_sensor_receiver` example.

#![no_std]
#![no_main]

use core::fmt::Write;

use defmt::info;
use embassy_executor::Spawner;
use embassy_time::{Duration, Timer};
use esp_backtrace as _;
use esp_hal::clock::CpuClock;
use esp_hal::gpio::{Level, Output, OutputConfig};
use esp_hal::timer::timg::TimerGroup;
use esp_println as _;
use heapless::String;
use lora_phy::mod_params::SpreadingFactor;
use rust_heltec_wifi_lora32v3_examples as board;

mod common;

esp_bootloader_esp_idf::esp_app_desc!();

/// Arduino's `temperatureRead()` reads the ESP32-S3 internal sensor. esp-hal 1.2 has no
/// driver for it on the S3 (`esp_hal::tsens` is not compiled in for this chip), so this
/// returns NaN until one exists. The packet layout is unchanged, so the receiver still works.
fn mcu_temperature_c() -> f32 {
    f32::NAN
}

#[esp_rtos::main]
async fn main(_spawner: Spawner) -> ! {
    let p = esp_hal::init(esp_hal::Config::default().with_cpu_clock(CpuClock::max()));
    let timg0 = TimerGroup::new(p.TIMG0);
    esp_rtos::start(timg0.timer0, p.FROM_CPU_INTR0);

    let mut led = Output::new(p.GPIO35, Level::Low, OutputConfig::default());
    let (mut oled, _oled_pins) =
        common::init_oled(p.I2C0, p.GPIO17, p.GPIO18, p.GPIO21, p.GPIO36).await;
    common::show_lines(&mut oled, &["LoRa Sender", "Initializing..."]);

    let mac = esp_hal::efuse::base_mac_address();
    let chip_id: [u8; 6] = mac.as_bytes().try_into().unwrap();
    let mut radio = board::init_lora(
        p.SPI2, p.GPIO9, p.GPIO10, p.GPIO11, p.GPIO8, p.GPIO12, p.GPIO13, p.GPIO14,
    )
    .await;
    let modulation = board::lora_modulation(&mut radio, SpreadingFactor::_10);
    let mut packet = board::lora_tx_packet(&mut radio, &modulation);

    let mut id_line: String<16> = String::new();
    write!(id_line, "ID:{:02X}{:02X}", chip_id[1], chip_id[0]).unwrap();
    common::show_lines(&mut oled, &["LoRa Sender", "Ready!", id_line.as_str()]);
    Timer::after(Duration::from_secs(2)).await;

    let mut counter: u16 = 0;
    loop {
        let temp_c = mcu_temperature_c();

        let mut payload = [0u8; 12];
        payload[..6].copy_from_slice(&chip_id);
        payload[6..10].copy_from_slice(&temp_c.to_le_bytes());
        payload[10..12].copy_from_slice(&counter.to_le_bytes());

        let mut l1: String<24> = String::new();
        let mut l2: String<24> = String::new();
        write!(l1, "Pkt: {}", counter).unwrap();
        write!(l2, "Temp: {:.1}C", temp_c).unwrap();
        common::show_lines(&mut oled, &["LoRa Sender", &l1, &l2, "Sending..."]);
        info!("Sending packet #{}: Temp={}C", counter, temp_c);

        led.set_high();
        let result = async {
            radio
                .prepare_for_tx(&modulation, &mut packet, 14, &payload)
                .await?;
            radio.tx().await
        }
        .await;
        led.set_low();

        match result {
            Ok(()) => {
                info!("Packet sent successfully!");
                common::show_lines(&mut oled, &["LoRa Sender", &l1, &l2, "Sent!"]);
                counter = counter.wrapping_add(1);
            }
            Err(e) => {
                info!("Transmission failed: {}", e);
                common::show_lines(&mut oled, &["LoRa Sender", "TX Failed!"]);
            }
        }
        Timer::after(Duration::from_secs(10)).await;
    }
}
