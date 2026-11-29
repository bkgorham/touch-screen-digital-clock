# Touch Screen Digital Clock

A touchscreen clock for the original micro-USB Sunton ESP32-2432S028R. The current firmware version is **0.3.26**.

The settings site includes [device diagnostics](docs/user-guide.md#device-diagnostics) and three [timer presets](docs/user-guide.md#timer-presets) you can start from the touchscreen.

- Calibrate the touchscreen at first boot, then connect to 2.4 GHz Wi-Fi for automatic time or set the date and time directly on the screen for offline use.
- Set a daily alarm with snooze or a countdown on the clock and save your preferred countdown duration in the settings site. Add a passive speaker to the board's onboard amplifier for audible alerts.
- Open **Info** after connecting to Wi-Fi to find the local HTTPS settings site. It supports time zone selection (default `America/New_York`), 12- or 24-hour time, shared or individual digit colors and a separate colon color, web password and hostname changes, and firmware updates.
- Show indoor temperature and humidity with an optional DHT11 or DHT22, and outdoor temperature by US ZIP code. Use the onboard light sensor for automatic dimming or schedule the display to turn off overnight.
- Use **Info → Set time** to adjust the clock locally. Use **Device → Factory reset** on the settings site to erase saved settings and regenerate the web certificate on the next Wi-Fi connection.

## Documentation

- [End-user guide](docs/user-guide.md) for USB installation, first boot, everyday use, and Wi-Fi updates.
- [Technical reference](docs/technical-reference.md) for macOS prerequisites, building and flashing, wiring, and certificate verification. It also covers [capturing a reset over USB](docs/technical-reference.md#capture-an-idle-reset). See [settings-preserving USB flashing](docs/technical-reference.md#4-flash-over-usb-and-preserve-settings), [two-slot USB flashing](docs/technical-reference.md#flash-both-ota-slots-over-usb) and [full USB erase and reinstall](docs/technical-reference.md#erase-the-board-and-reinstall-from-macos).
- [Hardware documents](docs/technical-reference.md#hardware-document-sources) for the board datasheet and schematic and both DHT sensor datasheets.
- [Changelog and versioning](CHANGELOG.md) for firmware revisions and the release process.

## Credit

The original implementation took inspiration from [Brian Gorham's HU-058 ESPHome clock](https://github.com/bkgorham/HU-058_ESPHome/tree/46d9e1f/firmware/standalone). [Clyde Stubbs's ESPHome board example](https://github.com/clydebarrow/sample-configs/blob/main/display-lvgl/esp32-2432s028.yaml) informed the initial touch settings.
