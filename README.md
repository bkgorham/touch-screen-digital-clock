# Touch Screen Digital Clock

A touchscreen clock for the Sunton ESP32-2432S028R. The LCD shows the local time and date. Use the screen to set up Wi-Fi, change brightness and time format, and set a daily alarm or countdown timer with optional speaker output. Once the clock is online, its local settings website also lets you set a ZIP code for outdoor temperature.

## Documentation

- [End-user guide](docs/user-guide.md) for Wi-Fi setup, touch controls, and alarms.
- [Technical reference](docs/technical-reference.md) for pin assignments, speaker wiring, building, flashing, and hardware verification.
- [ESP32-2432S028R manufacturer datasheet](docs/hardware/ESP32-2432S028R-datasheet.pdf).
- [Changelog and versioning](CHANGELOG.md) for revision history and the release process.

## Credit

Adapted from the standalone firmware in [Brian Gorham's HU-058 ESPHome clock](https://github.com/bkgorham/HU-058_ESPHome/tree/46d9e1f/firmware/standalone). Touch calibration starts from [Clyde Stubbs's ESPHome board example](https://github.com/clydebarrow/sample-configs/blob/main/display-lvgl/esp32-2432s028.yaml).
