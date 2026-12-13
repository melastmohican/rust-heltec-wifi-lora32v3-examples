//! LoRa receiver. Port of `LoRaReceiver.ino` and `SX126x_Receive_Blocking.ino`.
//!
//! 915 MHz, BW 125 kHz, SF7, CR 4/5, private sync word. Prints payload, RSSI and SNR of
//! every packet. Pair it with the Arduino `LoRaSender` sketch or the `lora_sender` example.

#![no_std]
#![no_main]

use defmt::info;
use embassy_executor::Spawner;
use embassy_time::{Duration, with_timeout};
use esp_backtrace as _;
use esp_hal::clock::CpuClock;
use esp_hal::gpio::{Level, Output, OutputConfig};
use esp_hal::timer::timg::TimerGroup;
use esp_println as _;
use lora_phy::mod_params::{RxMode, SpreadingFactor};
use rust_heltec_wifi_lora32v3_examples as board;

esp_bootloader_esp_idf::esp_app_desc!();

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
    let packet = board::lora_rx_packet(&mut radio, &modulation);
    info!("LoRa receiver ready");

    let mut buf = [0u8; 255];
    loop {
        info!("waiting for incoming transmission ...");
        let received = async {
            radio
                .prepare_for_rx(RxMode::Continuous, &modulation, &packet)
                .await?;
            radio.rx(&packet, &mut buf).await
        };
        match with_timeout(Duration::from_secs(5), received).await {
            Ok(Ok((len, status))) => {
                led.set_high();
                let text = core::str::from_utf8(&buf[..len as usize]).unwrap_or("<not utf-8>");
                info!(
                    "received \"{}\" ({} bytes) RSSI {} dBm, SNR {} dB",
                    text, len, status.rssi, status.snr
                );
                led.set_low();
            }
            Ok(Err(e)) => info!("RX failed: {}", e),
            Err(_) => info!("RX timeout"),
        }
    }
}
