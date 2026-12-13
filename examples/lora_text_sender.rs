//! LoRa text sender with OLED status. Port of `LoRaSender.ino` (Heltec library, needs a licence;
//! this version uses `lora-phy`).
//!
//! 915 MHz, BW 125 kHz, SF7, CR 4/5, private sync word, 5 dBm, one packet per second:
//! `Hello world number 0.01`, `0.02`, ... Pair it with the Arduino `SX126x_Receive_Blocking`
//! sketch (RadioLib) or the `lora_text_receiver` example on a second board.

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

#[esp_rtos::main]
async fn main(_spawner: Spawner) -> ! {
    let p = esp_hal::init(esp_hal::Config::default().with_cpu_clock(CpuClock::max()));
    let timg0 = TimerGroup::new(p.TIMG0);
    esp_rtos::start(timg0.timer0, p.FROM_CPU_INTR0);

    let mut led = Output::new(p.GPIO35, Level::Low, OutputConfig::default());
    let (mut oled, _oled_pins) =
        common::init_oled(p.I2C0, p.GPIO17, p.GPIO18, p.GPIO21, p.GPIO36).await;
    common::show_lines(&mut oled, &["LoRa Text Sender", "Initializing..."]);
    let mut radio = board::init_lora(
        p.SPI2, p.GPIO9, p.GPIO10, p.GPIO11, p.GPIO8, p.GPIO12, p.GPIO13, p.GPIO14,
    )
    .await;
    let modulation = board::lora_modulation(&mut radio, SpreadingFactor::_7);
    let mut packet = board::lora_tx_packet(&mut radio, &modulation);
    info!("LoRa sender ready");

    // The Arduino sketch adds 0.01 to a double each time; count in hundredths instead.
    let mut hundredths: u32 = 0;
    loop {
        Timer::after(Duration::from_secs(1)).await;
        hundredths += 1;

        let mut text: String<30> = String::new();
        write!(
            text,
            "Hello world number {}.{:02}",
            hundredths / 100,
            hundredths % 100
        )
        .unwrap();
        info!(
            "sending packet \"{}\" , length {}",
            text.as_str(),
            text.len()
        );

        let mut l1: String<24> = String::new();
        write!(l1, "Sending #{}", hundredths).unwrap();
        common::show_lines(&mut oled, &["LoRa Text Sender", &l1, text.as_str()]);

        led.set_high();
        let result = async {
            radio
                .prepare_for_tx(&modulation, &mut packet, 5, text.as_bytes())
                .await?;
            radio.tx().await
        }
        .await;
        led.set_low();

        match result {
            Ok(()) => {
                info!("TX done......");
                common::show_lines(
                    &mut oled,
                    &["LoRa Text Sender", &l1, text.as_str(), "Sent!"],
                );
            }
            Err(e) => {
                info!("TX failed: {}", e);
                common::show_lines(&mut oled, &["LoRa Text Sender", "TX Failed!"]);
            }
        }
    }
}
