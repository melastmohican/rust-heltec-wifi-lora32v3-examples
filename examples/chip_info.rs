//! Board system info for the Heltec WiFi LoRa 32 V3: a fuller take on `GetChipID.ino`.
//!
//! Prints the fixed facts once, then live readings every 5 seconds.

#![no_std]
#![no_main]
#![deny(
    clippy::mem_forget,
    reason = "mem::forget is generally not safe to do with esp_hal types, especially those \
    holding buffers for the duration of a data transfer."
)]
#![deny(clippy::large_stack_frames)]

use defmt::{Debug2Format, info};
use embassy_executor::Spawner;
use embassy_time::{Duration, Instant, Timer};
use esp_backtrace as _;
use esp_hal::analog::adc::{Adc, AdcCalCurve, AdcConfig, Attenuation};
use esp_hal::clock::{CpuClock, cpu_clock};
use esp_hal::gpio::{Level, Output, OutputConfig};
use esp_hal::peripherals::ADC1;
use esp_hal::system::{Cpu, reset_reason};
use esp_hal::timer::timg::TimerGroup;
use esp_println as _;
use esp_storage::FlashStorage;

esp_bootloader_esp_idf::esp_app_desc!();

/// VBAT reaches GPIO1 through a 390k / 100k divider (from the V3.2 datasheet).
const VBAT_DIVIDER_NUM: u32 = 490;
const VBAT_DIVIDER_DEN: u32 = 100;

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

    let revision = esp_hal::efuse::chip_revision();
    let mac = esp_hal::efuse::base_mac_address();
    let m = mac.as_bytes();
    let flash = FlashStorage::new(peripherals.FLASH);

    info!("=== Heltec WiFi LoRa 32 V3 ===");
    info!(
        "Chip:         ESP32-S3 rev v{}.{}",
        revision.major, revision.minor
    );
    info!("Cores:        {}", Cpu::COUNT);
    info!("CPU clock:    {} MHz", cpu_clock().as_mhz());
    info!(
        "Base MAC:     {=u8:02x}:{=u8:02x}:{=u8:02x}:{=u8:02x}:{=u8:02x}:{=u8:02x}",
        m[0], m[1], m[2], m[3], m[4], m[5]
    );
    // Same byte order as Arduino's ESP.getEfuseMac(), which Heltec uses for license keys.
    info!(
        "Chip ID:      {=u8:02X}{=u8:02X}{=u8:02X}{=u8:02X}{=u8:02X}{=u8:02X}",
        m[5], m[4], m[3], m[2], m[1], m[0]
    );
    info!("Flash:        {} MB", flash.capacity() / (1024 * 1024));
    info!("Reset reason: {}", Debug2Format(&reset_reason()));

    let mut adc_config = AdcConfig::new();
    let mut vbat_pin = adc_config
        .enable_pin_with_cal::<_, AdcCalCurve<ADC1>>(peripherals.GPIO1, Attenuation::_2p5dB);
    let mut adc = Adc::new(peripherals.ADC1, adc_config);

    // ADC_Ctrl switches the divider on. High on V3.2; V3.0/V3.1 boards use low.
    let mut adc_ctrl = Output::new(peripherals.GPIO37, Level::Low, OutputConfig::default());
    let mut led = Output::new(peripherals.GPIO35, Level::Low, OutputConfig::default());

    loop {
        led.set_high();

        adc_ctrl.set_high();
        Timer::after(Duration::from_millis(100)).await;
        let pin_mv = u32::from(adc.read_blocking(&mut vbat_pin));
        adc_ctrl.set_low();

        led.set_low();

        info!(
            "uptime {} s | VBAT {} mV",
            Instant::now().as_secs(),
            pin_mv * VBAT_DIVIDER_NUM / VBAT_DIVIDER_DEN
        );

        Timer::after(Duration::from_secs(5)).await;
    }
}
