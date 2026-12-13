# rust-heltec-wifi-lora32v3-examples

Rust Embassy examples for the Heltec WiFi LoRa 32 V3, built with `esp-hal` (1.2), `esp-rtos`, `embassy` and `defmt`.

## Hardware Overview

- **Board:** Heltec WiFi LoRa 32 V3
- **SoC:** ESP32-S3 (dual-core Xtensa LX7 @ 240 MHz, Wi-Fi, Bluetooth 5 LE, 8 MB flash)
- **Onboard peripherals:** SX1262 LoRa radio, 0.96" 128x64 SSD1306 OLED (I2C `0x3C`), CP2102 USB-UART

### Pin Assignments

| Peripheral | Signal | GPIO | Notes |
|---|---|---|---|
| **SX1262 (SPI2)** | NSS / SCK / MOSI / MISO | 8 / 9 / 10 / 11 | |
| | RST / BUSY / DIO1 | 12 / 13 / 14 | DIO2 drives the RF switch, DIO3 the 1.8 V TCXO |
| **SSD1306 (I2C0)** | SDA / SCL / RST | 17 / 18 / 21 | |
| **Vext** | Control | 36 | Active low, powers the OLED |
| **LED / BOOT button** | | 35 / 0 | |

## Setup

```bash
cargo install espup espflash
espup install
source ~/export-esp.sh
```

## Run

```bash
cargo run --release
```

This flashes over the USB-C port (CP2102) and decodes `defmt` logs in the terminal.
`probe-rs` does not work over that port: the S3's USB-JTAG pins (GPIO19/20) are only on the header.

`src/main.rs` is a generic Embassy starting point: it logs `Hello world!` and blinks the LED (GPIO35) once a second.
The examples below run with `cargo run --release --example <name>`.

`chip_info` prints chip revision, MAC, chip ID, flash size and reset reason,
then uptime and battery voltage every 5 seconds.
The battery reading is only meaningful with a battery connected.

## Examples

Ports of the Arduino sketches in `Arduino/HeltecWiFiLoRa32/` (plus `i2c_scan` and `pdqgraphicstest` from the Waveshare ESP32-S3 repo), using open-source crates
(`lora-phy` for the SX1262, `ssd1306` + `embedded-graphics` for the OLED) instead of Heltec's library.
Run one with `cargo run --release --example <name>`.

| Example | Arduino sketch | What it does |
|---|---|---|
| `chip_info` | `GetChipID` | Chip revision, MAC, chip ID, flash size, reset reason, then uptime and battery voltage |
| `lora_text_sender` | `LoRaSender`, `SX126x_*` | Plain text `Hello world number 0.01`, `0.02`, ... once a second, status on OLED |
| `lora_text_receiver` | `LoRaReceiver`, `SX126x_Receive_Blocking` | Shows received text, RSSI and SNR |
| `lora_sensor_sender` | `arduino_lora_sender` | 12-byte binary packet (chip ID, temperature, counter) every 10 s, status on OLED |
| `lora_sensor_receiver` | `arduino_lora_receiver` | Decodes that packet and shows it on the OLED |
| `lora_ping_pong` | `pingpong`, `SX126x_PingPong` | Replies `hello <n>, Rssi : <rssi>` to whatever it hears |
| `oled_demo` | `SimpleDemo` | Text, shapes, progress bar and logo |
| `i2c_scan` | Waveshare `i2c_scan` | Scans I2C0 (SDA 17, SCL 18), lists addresses and names on the OLED and in the log (the OLED is at `0x3C`) |
| `pdqgraphicstest` | Waveshare `pdqgraphicstest` | 13 `embedded-graphics` benchmarks on the 128x64 monochrome OLED, times in the log, then a 3 page scorecard |
| `factory_test` | `WiFi_LoRa_32_V3_FactoryTest_V1` | Logo, chip ID, LoRa ping-pong, BOOT button resends |

Not ported: the two LoRaWAN sketches; the WiFi scan in `factory_test` (`esp-radio` 1.0 needs esp-hal 1.3,
which needs a newer rustc than the Xtensa toolchain provides); the MCU temperature in
`lora_sensor_sender` (esp-hal has no S3 temperature sensor driver, so the field is NaN).

## Interop test with the Arduino sketches

All pairs use 915 MHz, BW 125 kHz, CR 4/5, 8-symbol preamble, private sync word (0x12), TCXO 1.8 V,
DIO2 as RF switch. Flash one board with Rust and the other with Arduino.

Sketches that include `LoRaWan_APP.h` (`LoRaSender`, `LoRaReceiver`, `pingpong`, the factory test) use
Heltec's closed library and print `Please provide a correct license!` without a licence key, so they
can't be used as test counterparts. Use the RadioLib sketches:

| Rust example | Arduino sketch (RadioLib) | SF | Data |
|---|---|---|---|
| `lora_text_sender` | `SX126x_Receive_Blocking` | 7 | text |
| `lora_text_receiver` | `SX126x_PingPong` (sends text after a 4.5 s RX timeout) | 7 | text |
| `lora_ping_pong` | `SX126x_PingPong` | 7 | text |
| `factory_test` | `SX126x_PingPong` | 7 | text |
| `lora_sensor_sender` | `arduino_lora_receiver` | 10 | binary |
| `lora_sensor_receiver` | `arduino_lora_sender` | 10 | binary |

All seven examples were tested on two boards against the sketches above, serial output and OLED checked.
The LoRa examples assume the 915 MHz US band; change `LORA_FREQUENCY_HZ` in `examples/common/mod.rs` for other regions.

## License

Licensed under either of Apache License 2.0 or MIT license at your option.
