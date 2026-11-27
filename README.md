# Touch Screen Digital Clock

A standalone ESPHome clock for the Sunton ESP32-2432S028R. The 2.8-inch LCD shows the local time and date in landscape. Tap **Brightness** to cycle through 15%, 65%, and 100%, or tap the right-hand control to switch between 12- and 24-hour time. A local web page controls the backlight, time format, daily alarm, and optional speaker. The firmware runs independently of Home Assistant.

## Rust preview

The `rust-port` branch adds a Rust build with on-screen Wi-Fi setup. See the [Rust end-user guide](docs/rust-user-guide.md) and [Rust technical reference](docs/rust-technical-reference.md). The existing ESPHome build is also available on this branch.

## ESPHome documentation

- [End-user guide](docs/user-guide.md) for Wi-Fi setup, touch controls, and alarms.
- [Technical reference](docs/technical-reference.md) for pin assignments, speaker wiring, building, flashing, and hardware verification.
- [ESP32-2432S028R manufacturer datasheet](docs/hardware/ESP32-2432S028R-datasheet.pdf).
- [Changelog and versioning](CHANGELOG.md) for revision history and the release process.

## Credit

Adapted from the standalone firmware in [Brian Gorham's HU-058 ESPHome clock](https://github.com/bkgorham/HU-058_ESPHome/tree/46d9e1f/firmware/standalone). Touch calibration starts from [Clyde Stubbs's ESPHome board example](https://github.com/clydebarrow/sample-configs/blob/main/display-lvgl/esp32-2432s028.yaml).
