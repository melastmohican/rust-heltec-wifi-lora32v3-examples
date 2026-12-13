//! Board factory test. Partial port of `WiFi_LoRa_32_V3_FactoryTest_V1.ino`.
//!
//! Shows the Heltec logo, prints the chip ID, then runs a LoRa ping-pong (915 MHz, SF7,
//! 5 dBm) with received data, RSSI and send count on the OLED. The LED lights while
//! transmitting. Pressing the BOOT button (GPIO0) re-sends immediately.
//!
//! Not ported: the WiFi connect/scan step (`esp-radio` 1.0 needs esp-hal 1.3, which needs a
//! newer rustc than the Xtensa toolchain ships) and the deep-sleep-on-button path. The
//! original sketch also hardcodes WiFi credentials; none are carried over.

#![no_std]
#![no_main]

use core::fmt::Write;

use defmt::info;
use embassy_executor::Spawner;
use embassy_time::{Duration, Timer, with_timeout};
use embedded_graphics::image::{Image, ImageRaw};
use embedded_graphics::pixelcolor::BinaryColor;
use embedded_graphics::prelude::*;
use esp_backtrace as _;
use esp_hal::clock::CpuClock;
use esp_hal::gpio::{Input, InputConfig, Level, Output, OutputConfig, Pull};
use esp_hal::timer::timg::TimerGroup;
use esp_println as _;
use heapless::String;
use lora_phy::mod_params::{RxMode, SpreadingFactor};
use rust_heltec_wifi_lora32v3_examples::images::{HELTEC_LOGO, HELTEC_LOGO_WIDTH};
use rust_heltec_wifi_lora32v3_examples::{self as board};

esp_bootloader_esp_idf::esp_app_desc!();

#[esp_rtos::main]
async fn main(_spawner: Spawner) -> ! {
    let p = esp_hal::init(esp_hal::Config::default().with_cpu_clock(CpuClock::max()));
    let timg0 = TimerGroup::new(p.TIMG0);
    esp_rtos::start(timg0.timer0, p.FROM_CPU_INTR0);

    let mut led = Output::new(p.GPIO35, Level::Low, OutputConfig::default());
    let mut button = Input::new(p.GPIO0, InputConfig::default().with_pull(Pull::Up));

    let (mut oled, _oled_pins) =
        board::init_oled(p.I2C0, p.GPIO17, p.GPIO18, p.GPIO21, p.GPIO36).await;

    // Logo
    let raw: ImageRaw<BinaryColor> = ImageRaw::new(&HELTEC_LOGO, HELTEC_LOGO_WIDTH);
    oled.clear_buffer();
    let _ = Image::new(&raw, Point::new(0, 5)).draw(&mut oled);
    let _ = oled.flush();
    Timer::after(Duration::from_millis(1500)).await;

    // Chip ID, same byte order as Arduino's ESP.getEfuseMac().
    let mac = esp_hal::efuse::base_mac_address();
    let m = mac.as_bytes();
    info!(
        "ESP32ChipID={=u8:02X}{=u8:02X}{=u8:02X}{=u8:02X}{=u8:02X}{=u8:02X}",
        m[5], m[4], m[3], m[2], m[1], m[0]
    );

    let mut radio = board::init_lora(
        p.SPI2, p.GPIO9, p.GPIO10, p.GPIO11, p.GPIO8, p.GPIO12, p.GPIO13, p.GPIO14,
    )
    .await;
    let modulation = board::lora_modulation(&mut radio, SpreadingFactor::_7);
    let mut tx_packet = board::lora_tx_packet(&mut radio, &modulation);
    let rx_packet = board::lora_rx_packet(&mut radio, &modulation);
    board::show_lines(&mut oled, &["lora data show", "waiting lora data!"]);

    let mut tx_number: i16 = 0;
    let mut rx_number: u16 = 0;
    let mut rssi: i16 = 0;
    let mut buf = [0u8; 255];

    loop {
        // TX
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
            Ok(()) => info!("TX done......"),
            Err(e) => info!("TX failed: {}", e),
        }

        // RX, until a packet arrives, the timeout expires, or BOOT is pressed.
        info!("into RX mode");
        let received = async {
            radio
                .prepare_for_rx(RxMode::Continuous, &modulation, &rx_packet)
                .await?;
            radio.rx(&rx_packet, &mut buf).await
        };
        let button_press = button.wait_for_falling_edge();
        let outcome = with_timeout(Duration::from_millis(4500), async {
            select_rx_or_button(received, button_press).await
        })
        .await;

        match outcome {
            Ok(Some(Ok((len, status)))) => {
                rx_number += 1;
                rssi = status.rssi;
                let data = core::str::from_utf8(&buf[..len as usize]).unwrap_or("<not utf-8>");
                info!(
                    "received packet \"{}\" with Rssi {} , length {}",
                    data, rssi, len
                );
                let mut l1: String<32> = String::new();
                let mut l2: String<32> = String::new();
                let mut l3: String<32> = String::new();
                write!(l1, "R_data:{}", data).unwrap();
                write!(l2, "R_Size:{} R_rssi:{}", len, rssi).unwrap();
                write!(l3, "send num: {}", tx_number).unwrap();
                board::show_lines(&mut oled, &["lora data show", &l1, &l2, "", "", &l3]);
            }
            Ok(Some(Err(e))) => info!("RX failed: {}", e),
            Ok(None) => info!("BOOT pressed (rx count {}), resending", rx_number),
            Err(_) => info!("RX timeout"),
        }
    }
}

/// Race a receive against the BOOT button: `Some(result)` if the radio finished first,
/// `None` if the button was pressed first.
async fn select_rx_or_button<T>(
    rx: impl core::future::Future<Output = T>,
    button: impl core::future::Future<Output = ()>,
) -> Option<T> {
    use core::future::poll_fn;
    use core::pin::pin;
    use core::task::Poll;

    let mut rx = pin!(rx);
    let mut button = pin!(button);
    poll_fn(|cx| {
        if let Poll::Ready(v) = rx.as_mut().poll(cx) {
            return Poll::Ready(Some(v));
        }
        if let Poll::Ready(()) = button.as_mut().poll(cx) {
            return Poll::Ready(None);
        }
        Poll::Pending
    })
    .await
}
