# Touch Screen Digital Clock

A touchscreen clock for the original **Sunton ESP32-2432S028R with a single Micro-B USB port**. The firmware on `main` is **1.0.6**. The latest published binaries are **1.0.0**.

## Get started

Try the clock without building from source. Get the [prebuilt firmware and installation instructions](firmware/prebuilt/README.md), or download the same files from the [1.0.0 release](https://github.com/bkgorham/touch-screen-digital-clock/releases/tag/v1.0.0).

| If you want to… | Read this first |
| --- | --- |
| Set up or use a clock | [End-user guide](docs/user-guide.md#start-here) |
| See the touchscreen and web settings | [Screen gallery](docs/screenshots/README.md) |
| Build and flash the firmware on a Mac | [Build and flash from source](docs/technical-reference.md#build-and-flash-from-source) |
| Recover a clock over USB | [Flash over USB and preserve settings](docs/technical-reference.md#4-flash-over-usb-and-preserve-settings) |
| Wire a speaker or temperature sensor | [Hardware and wiring](docs/technical-reference.md#hardware) |
| Print a case | [Enclosure files and assembly](docs/hardware/enclosure/README.md) |
| Check what changed | [Changelog and release process](CHANGELOG.md) |

For a new board, start with USB installation. On first boot, calibrate the touchscreen and connect to 2.4 GHz Wi-Fi or set the time manually. Once the clock joins your network, tap **Info** to find the local HTTPS settings address and setup password.

## What the clock can do

- Display the date and time in 12- or 24-hour format with configurable digit and colon colors.
- Run a daily alarm with snooze or a countdown with three editable presets. Audible alerts use an optional speaker.
- Adjust the backlight manually or with the onboard light sensor. A display-off schedule keeps time and alarms running, and a tap temporarily wakes the screen.
- Show indoor temperature and humidity with an optional DHT11 or DHT22 and outdoor temperature and relative humidity by US ZIP code.
- Manage settings, view diagnostics, and upload firmware over Wi-Fi from the local settings site.

## Credit

The original implementation took inspiration from [Brian Gorham's HU-058 ESPHome clock](https://github.com/bkgorham/HU-058_ESPHome/tree/46d9e1f/firmware/standalone). [Clyde Stubbs's ESPHome board example](https://github.com/clydebarrow/sample-configs/blob/main/display-lvgl/esp32-2432s028.yaml) informed the initial touch settings.
