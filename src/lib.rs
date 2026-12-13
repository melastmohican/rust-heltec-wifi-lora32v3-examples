//! Board support helpers shared by the examples for the Heltec WiFi LoRa 32 V3.
//!
//! Pin map (ESP32-S3):
//! - SX1262: NSS=8, SCK=9, MOSI=10, MISO=11, RST=12, BUSY=13, DIO1=14
//!
//! The OLED helpers live in `examples/common/mod.rs`, since only the examples use them.

#![no_std]

use embassy_time::Delay;
use embedded_hal_bus::spi::ExclusiveDevice;
use esp_hal::Async;
use esp_hal::gpio::{Input, InputConfig, Level, Output, OutputConfig, Pull};
use esp_hal::peripherals::{GPIO8, GPIO9, GPIO10, GPIO11, GPIO12, GPIO13, GPIO14, SPI2};
use esp_hal::spi::master::{Config as SpiConfig, Spi};
use esp_hal::time::Rate;
use lora_phy::LoRa;
use lora_phy::iv::GenericSx126xInterfaceVariant;
use lora_phy::mod_params::{
    Bandwidth, CodingRate, ModulationParams, PacketParams, SpreadingFactor,
};
use lora_phy::sx126x::{Config as Sx126xConfig, Sx126x, Sx1262, TcxoCtrlVoltage};

/// Carrier frequency used by every example (US ISM band), matching the Arduino sketches.
pub const LORA_FREQUENCY_HZ: u32 = 915_000_000;
/// Preamble length in symbols, matching the Arduino sketches.
pub const LORA_PREAMBLE_LEN: u16 = 8;

type LoraSpi = ExclusiveDevice<Spi<'static, Async>, Output<'static>, Delay>;
type LoraIv = GenericSx126xInterfaceVariant<Output<'static>, Input<'static>>;
/// The SX1262 radio driver as configured for this board.
pub type LoraRadio = LoRa<Sx126x<LoraSpi, LoraIv, Sx1262>, Delay>;

/// Initialise the on-board SX1262.
///
/// TCXO is powered from DIO3 at 1.8 V, the DC-DC regulator is used and DIO2 drives the RF
/// switch. This mirrors RadioLib's `tcxoVoltage = 1.8`, `useRegulatorLDO = false` and
/// `setDio2AsRfSwitch(true)` in the Arduino sketches. The sync word is the private-network
/// one (0x12 in SX127x terms, 0x1424 on the SX126x), same as RadioLib's default.
#[allow(clippy::too_many_arguments)]
pub async fn init_lora(
    spi2: SPI2<'static>,
    sck: GPIO9<'static>,
    mosi: GPIO10<'static>,
    miso: GPIO11<'static>,
    nss: GPIO8<'static>,
    rst: GPIO12<'static>,
    busy: GPIO13<'static>,
    dio1: GPIO14<'static>,
) -> LoraRadio {
    let spi = Spi::new(spi2, SpiConfig::default().with_frequency(Rate::from_mhz(8)))
        .unwrap()
        .with_sck(sck)
        .with_mosi(mosi)
        .with_miso(miso)
        .into_async();
    let nss = Output::new(nss, Level::High, OutputConfig::default());
    let spi = ExclusiveDevice::new(spi, nss, Delay).unwrap();

    let rst = Output::new(rst, Level::High, OutputConfig::default());
    let busy = Input::new(busy, InputConfig::default().with_pull(Pull::None));
    let dio1 = Input::new(dio1, InputConfig::default().with_pull(Pull::None));
    let iv = GenericSx126xInterfaceVariant::new(rst, dio1, busy, None, None).unwrap();

    let config = Sx126xConfig {
        chip: Sx1262,
        tcxo_ctrl: Some(TcxoCtrlVoltage::Ctrl1V8),
        use_dcdc: true,
        rx_boost: false,
    };
    // `false` = private network sync word.
    LoRa::new(Sx126x::new(spi, iv, config), false, Delay)
        .await
        .unwrap()
}

/// Modulation at 915 MHz, BW 125 kHz, CR 4/5 for the given spreading factor.
pub fn lora_modulation(radio: &mut LoraRadio, sf: SpreadingFactor) -> ModulationParams {
    radio
        .create_modulation_params(sf, Bandwidth::_125KHz, CodingRate::_4_5, LORA_FREQUENCY_HZ)
        .unwrap()
}

/// Explicit header, CRC on, normal IQ: the RadioLib defaults.
pub fn lora_tx_packet(radio: &mut LoraRadio, modulation: &ModulationParams) -> PacketParams {
    radio
        .create_tx_packet_params(LORA_PREAMBLE_LEN, false, true, false, modulation)
        .unwrap()
}

/// Explicit header, CRC on, normal IQ, up to 255 payload bytes.
pub fn lora_rx_packet(radio: &mut LoraRadio, modulation: &ModulationParams) -> PacketParams {
    radio
        .create_rx_packet_params(LORA_PREAMBLE_LEN, false, 255, true, false, modulation)
        .unwrap()
}
