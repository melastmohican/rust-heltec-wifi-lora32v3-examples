//! LoRa ping-pong. Port of `pingpong.ino` and `SX126x_PingPong.ino`.
//!
//! Flash the same example on two boards (or one board plus the Arduino `SX126x_PingPong`
//! sketch). Each side listens, replies with `hello <n>, Rssi : <rssi>`, and goes back to
//! listening. 915 MHz (the original `pingpong.ino` used 865 MHz), SF7, 5 dBm.

#![no_std]
#![no_main]

use core::fmt::Write;

use defmt::info;
use embassy_executor::Spawner;
use embassy_time::{Duration, Timer, with_timeout};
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

/// Staggered against the XIAO sketch's 3000 ms, same as `SX126x_PingPong.ino`.
const RX_TIMEOUT: Duration = Duration::from_millis(4500);

#[derive(Clone, Copy)]
enum State {
    Rx,
    Tx,
}

#[esp_rtos::main]
async fn main(_spawner: Spawner) -> ! {
    let p = esp_hal::init(esp_hal::Config::default().with_cpu_clock(CpuClock::max()));
    let timg0 = TimerGroup::new(p.TIMG0);
    esp_rtos::start(timg0.timer0, p.FROM_CPU_INTR0);

    let mut led = Output::new(p.GPIO35, Level::Low, OutputConfig::default());
    let mut radio = board::init_lora(
        p.SPI2, p.GPIO9, p.GPIO10, p.GPIO11, p.GPIO8, p.GPIO12, p.GPIO13, p.GPIO14,
    )
    .await;
    let modulation = board::lora_modulation(&mut radio, SpreadingFactor::_7);
    let mut tx_packet = board::lora_tx_packet(&mut radio, &modulation);
    let rx_packet = board::lora_rx_packet(&mut radio, &modulation);
    info!("LoRa ping-pong ready");

    let mut tx_number: i16 = 0;
    let mut rssi: i16 = 0;
    let mut buf = [0u8; 255];
    let mut state = State::Rx;

    loop {
        match state {
            State::Tx => {
                Timer::after(Duration::from_secs(1)).await;
                tx_number = tx_number.wrapping_add(1);
                let mut text: String<30> = String::new();
                write!(text, "hello {}, Rssi : {}", tx_number, rssi).unwrap();
                info!(
                    "sending packet \"{}\" , length {}",
                    text.as_str(),
                    text.len()
                );

                led.set_high();
                let result = async {
                    radio
                        .prepare_for_tx(&modulation, &mut tx_packet, 5, text.as_bytes())
                        .await?;
                    radio.tx().await
                }
                .await;
                led.set_low();

                match result {
                    Ok(()) => {
                        info!("TX done......");
                        state = State::Rx;
                    }
                    Err(e) => info!("TX failed: {}", e),
                }
            }
            State::Rx => {
                info!("into RX mode");
                let received = async {
                    radio
                        .prepare_for_rx(RxMode::Continuous, &modulation, &rx_packet)
                        .await?;
                    radio.rx(&rx_packet, &mut buf).await
                };
                match with_timeout(RX_TIMEOUT, received).await {
                    Ok(Ok((len, status))) => {
                        rssi = status.rssi;
                        let text =
                            core::str::from_utf8(&buf[..len as usize]).unwrap_or("<not utf-8>");
                        info!(
                            "received packet \"{}\" with Rssi {} , SNR {} , length {}",
                            text, status.rssi, status.snr, len
                        );
                        info!("wait to send next packet");
                        state = State::Tx;
                    }
                    Ok(Err(e)) => info!("RX failed: {}", e),
                    Err(_) => {
                        info!("RX timeout, retrying TX...");
                        state = State::Tx;
                    }
                }
            }
        }
    }
}
