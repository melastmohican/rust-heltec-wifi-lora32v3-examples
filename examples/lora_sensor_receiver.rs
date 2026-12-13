//! LoRa sensor-data receiver with OLED status. Port of `arduino_lora_receiver.ino`.
//!
//! Decodes the 12-byte packet sent by `lora_sensor_sender` / `arduino_lora_sender`
//! (chip ID, temperature f32 LE, counter u16 LE) and shows it on the OLED.
//! 915 MHz, BW 125 kHz, SF10, CR 4/5.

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
use lora_phy::mod_params::{RxMode, SpreadingFactor};
use rust_heltec_wifi_lora32v3_examples as board;

mod common;

esp_bootloader_esp_idf::esp_app_desc!();

#[esp_rtos::main]
async fn main(_spawner: Spawner) -> ! {
    let p = esp_hal::init(esp_hal::Config::default().with_cpu_clock(CpuClock::max()));
    let timg0 = TimerGroup::new(p.TIMG0);
    esp_rtos::start(timg0.timer0, p.FROM_CPU_INTR0);

    let mut led = Output::new(p.GPIO35, Level::Low, OutputConfig::default());
    let (mut oled, _oled_pins) =
        common::init_oled(p.I2C0, p.GPIO17, p.GPIO18, p.GPIO21, p.GPIO36).await;
    common::show_lines(&mut oled, &["LoRa Receiver", "Initializing..."]);

    let mut radio = board::init_lora(
        p.SPI2, p.GPIO9, p.GPIO10, p.GPIO11, p.GPIO8, p.GPIO12, p.GPIO13, p.GPIO14,
    )
    .await;
    let modulation = board::lora_modulation(&mut radio, SpreadingFactor::_10);
    let packet = board::lora_rx_packet(&mut radio, &modulation);
    common::show_lines(
        &mut oled,
        &["LoRa Receiver", "Ready!", "Waiting for", "packets..."],
    );
    info!("Listening for packets...");

    let mut buf = [0u8; 255];
    let mut received: u32 = 0;
    loop {
        let result = async {
            radio
                .prepare_for_rx(RxMode::Continuous, &modulation, &packet)
                .await?;
            radio.rx(&packet, &mut buf).await
        }
        .await;

        match result {
            Ok((12, status)) => {
                received += 1;
                led.set_high();
                let id = &buf[..6];
                let temp = f32::from_le_bytes(buf[6..10].try_into().unwrap());
                let counter = u16::from_le_bytes(buf[10..12].try_into().unwrap());

                let mut l1: String<24> = String::new();
                let mut l2: String<24> = String::new();
                let mut l3: String<24> = String::new();
                let mut l4: String<24> = String::new();
                // Last 8 hex digits of the chip ID, like the Arduino sketch.
                write!(
                    l1,
                    "ID:{:02X}{:02X}{:02X}{:02X}",
                    id[2], id[3], id[4], id[5]
                )
                .unwrap();
                write!(l2, "Pkt:{} T:{:.1}C", counter, temp).unwrap();
                write!(l3, "RSSI:{}dBm", status.rssi).unwrap();
                write!(l4, "SNR:{}dB", status.snr).unwrap();
                common::show_lines(&mut oled, &["LoRa Receiver", &l1, &l2, &l3, &l4]);

                info!("--- Packet Received ---");
                info!(
                    "Chip ID: {=u8:02X}{=u8:02X}{=u8:02X}{=u8:02X}{=u8:02X}{=u8:02X}",
                    id[0], id[1], id[2], id[3], id[4], id[5]
                );
                info!("Temperature: {}C", temp);
                info!("Counter: {}", counter);
                info!("RSSI: {} dBm, SNR: {} dB", status.rssi, status.snr);
                info!("Total received: {}", received);
                led.set_low();
            }
            Ok((len, _)) => {
                info!("Invalid packet size: {} bytes (expected 12)", len);
                let mut l: String<24> = String::new();
                write!(l, "Size: {}B", len).unwrap();
                common::show_lines(&mut oled, &["LoRa Receiver", "Invalid packet", &l]);
                Timer::after(Duration::from_millis(100)).await;
            }
            Err(e) => {
                info!("Receive failed: {}", e);
                common::show_lines(&mut oled, &["LoRa Receiver", "RX Error"]);
                Timer::after(Duration::from_millis(100)).await;
            }
        }
    }
}
