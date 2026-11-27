# Touch Screen Digital Clock

A touchscreen clock for the original micro-USB Sunton ESP32-2432S028R. The current firmware preview is **0.2.0-alpha.15**.

- Calibrate the touchscreen at first boot, then connect to 2.4 GHz Wi-Fi for automatic time or set the date and time directly on the screen for offline use.
- Set a daily alarm or countdown on the clock. Add a passive speaker to the board's onboard amplifier for audible alerts.
- Open **Web** after connecting to Wi-Fi to find the local HTTPS settings site. It supports 12- or 24-hour time, shared or individual digit colors, web password and hostname changes, and firmware updates.
- Show indoor temperature and humidity with an optional DHT11 or DHT22, and outdoor temperature by US ZIP code. Use the onboard light sensor for automatic dimming.
- Use **Reset** on the clock face to restore factory settings and replace the web certificate on the next Wi-Fi connection.

## Documentation

- [End-user guide](docs/user-guide.md) for USB installation, first boot, everyday use, and Wi-Fi updates.
- [Technical reference](docs/technical-reference.md) for macOS prerequisites, building and flashing, wiring, and certificate verification.
- [Hardware documents](docs/technical-reference.md#hardware-document-sources) for the board datasheet and schematic and both DHT sensor datasheets.
- [Changelog and versioning](CHANGELOG.md) for firmware revisions and the release process.

## Credit

Inspired by the standalone firmware in [Brian Gorham's HU-058 ESPHome clock](https://github.com/bkgorham/HU-058_ESPHome/tree/46d9e1f/firmware/standalone). Touch calibration starts from [Clyde Stubbs's ESPHome board example](https://github.com/clydebarrow/sample-configs/blob/main/display-lvgl/esp32-2432s028.yaml).
