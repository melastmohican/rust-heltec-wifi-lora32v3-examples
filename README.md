# rust-heltec-wifi-lora32v3-examples

Rust Embassy examples for the Heltec WiFi LoRa 32 V3 (ESP32-S3, SX1262, 128x64 OLED).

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

`src/main.rs` prints chip revision, MAC, chip ID, flash size and reset reason,
then uptime and battery voltage every 5 seconds.
The battery reading is only meaningful with a battery connected.

## Examples

Ports of the Arduino sketches in `Arduino/HeltecWiFiLoRa32/`, using open-source crates
(`lora-phy` for the SX1262, `ssd1306` + `embedded-graphics` for the OLED) instead of Heltec's library.
Run one with `cargo run --release --example <name>`.

| Example | Arduino sketch | What it does |
|---|---|---|
| `lora_sender` | `LoRaSender` | Sends `Hello world number 0.01`, `0.02`, ... once a second |
| `lora_receiver` | `LoRaReceiver`, `SX126x_Receive_Blocking` | Prints payload, RSSI and SNR |
| `lora_ping_pong` | `pingpong`, `SX126x_PingPong` | Replies `hello <n>, Rssi : <rssi>` to whatever it hears |
| `lora_oled_sender` | `arduino_lora_sender` | 12-byte packet (chip ID, temperature, counter) every 10 s, status on OLED |
| `lora_oled_receiver` | `arduino_lora_receiver` | Decodes that packet and shows it on the OLED |
| `oled_demo` | `SimpleDemo` | Text, shapes, progress bar and logo |
| `factory_test` | `WiFi_LoRa_32_V3_FactoryTest_V1` | Logo, chip ID, LoRa ping-pong, BOOT button resends |

Not ported: the two LoRaWAN sketches; the WiFi scan in `factory_test` (`esp-radio` 1.0 needs esp-hal 1.3,
which needs a newer rustc than the Xtensa toolchain provides); the MCU temperature in
`lora_oled_sender` (esp-hal has no S3 temperature sensor driver, so the field is NaN).

## Interop test with the Arduino sketches

All pairs use 915 MHz, BW 125 kHz, CR 4/5, 8-symbol preamble, private sync word (0x12), TCXO 1.8 V,
DIO2 as RF switch. Flash one board with Rust and the other with Arduino:

| Rust example | Arduino sketch | SF |
|---|---|---|
| `lora_sender` | `SX126x_Receive_Blocking` or `LoRaReceiver` | 7 |
| `lora_receiver` | `LoRaSender` | 7 |
| `lora_ping_pong` | `SX126x_PingPong` | 7 |
| `lora_oled_sender` | `arduino_lora_receiver` | 10 |
| `lora_oled_receiver` | `arduino_lora_sender` | 10 |

`pingpong.ino` (Heltec library) defaults to 865 MHz; set `RF_FREQUENCY` to 915000000 to pair it.
