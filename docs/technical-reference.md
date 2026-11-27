# Technical reference

## Hardware

The default target is the original micro-USB ESP32-2432S028R with a 2.8-inch ILI9341 LCD and XPT2046 resistive touch. The [manufacturer datasheet](hardware/ESP32-2432S028R-datasheet.pdf) identifies the board and its connectors. The [manufacturer schematic](https://www.ardboard.com/downloads/ESP32_2432S028R_Schematics.pdf) shows the electrical connections.

| Function | Firmware pin assignment |
| --- | --- |
| LCD SPI | CLK GPIO14, MOSI GPIO13, CS GPIO15, DC GPIO2 |
| LCD backlight | GPIO21, LEDC channel 0 |
| Touch SPI | CLK GPIO25, MOSI GPIO32, MISO GPIO39, CS GPIO33, IRQ GPIO36 |
| Speaker amplifier input | GPIO26, LEDC channel 2 |
| Onboard photoresistor | GPIO34, reserved for future use |

### Speaker

With USB power disconnected, plug a passive speaker rated for your board revision into the two-pin **SPK / P4** output marked **Speak** in the datasheet. The onboard amplifier drives both pins. Keep both speaker terminals isolated from ground. The firmware sends RTTTL tones as PWM to the amplifier input. The speaker and backlight use separate LEDC timers so tone frequency changes keep the backlight PWM independent.

### Board variants and touch calibration

Inspect the connector layout and identify the LCD controller before changing the profile. The following substitutions are in [clock.yaml](../firmware/standalone/clock.yaml).

| LCD | `panel_model` | `panel_rotation` |
| --- | --- | --- |
| ILI9341, original micro-USB | `ESP32-2432S028` | `90` |
| ST7789V, resistive-touch variant | `ESP32-2432S028-7789` | `90` |
| ILI9342, resistive-touch variant | `ESP32-2432S028-9342` | `0` |

Verify all four touch corners and both lower controls on the board after changing the display profile. Adjust the XPT2046 raw limits and axis transforms using the [ESPHome touch calibration guide](https://esphome.io/components/touchscreen/#calibrating-the-touchscreen). The alternate configurations are starting points for board bring-up.

### Datasheet provenance

The English specification is by Shenzhen Jingcai Intelligent Co., Ltd. The repository contains the original PDF bytes from the [archived manufacturer documentation](https://github.com/witnessmenow/ESP32-Cheap-Yellow-Display/blob/main/OriginalDocumentation/2-Specification/ESP32-2432S028%20Specifications-EN.pdf). The project's software license does not apply to that PDF.

## Firmware behavior

| Feature | Implementation |
| --- | --- |
| Clock and display | [clock.yaml](../firmware/standalone/clock.yaml) uses SNTP, the configured timezone, and an 8-bit LCD framebuffer. The display refreshes every second. Touch and alarm actions can request immediate refreshes. |
| Backlight and format | ESPHome restores the backlight and 12-hour format setting across restarts. First boot starts at 65% brightness in 12-hour format. |
| Wi-Fi and controls | A password-protected setup hotspot provisions Wi-Fi. ESPHome hosts the controls on local HTTP with digest authentication. The build uses a separate OTA password. |
| Daily alarm | [alarm.yaml](../firmware/standalone/alarm.yaml) checks the scheduled local hour and minute once per second while time is valid. It records the local day to prevent duplicate daily triggers. The saved alarm time includes seconds, but scheduling uses minute precision. |
| Alarm output | The alarm script wakes a switched-off backlight, shows a banner, and runs for about 30 seconds. It plays a tone every two seconds if the speaker is enabled. A test uses the same output script. |

After initial SNTP sync, timekeeping continues during network outages while the board stays powered. A reboot requires another sync. The initial firmware defers countdown, battery-backed timekeeping, ambient-light dimming, and indoor temperature. The onboard photoresistor is a candidate for relative light sensing. Place a future temperature sensor away from the heat of the ESP32 and display.

## Build and flash

Use Python 3.12–3.14, ESPHome 2026.10.2, and a USB data cable. From the repository root:

```sh
python3 -m venv .venv
source .venv/bin/activate
python -m pip install esphome==2026.10.2
cd firmware/standalone
cp secrets.yaml.example secrets.yaml
```

Set your timezone, web credentials, setup hotspot password, and OTA password in `secrets.yaml`. The first build requires network access for dependencies, including fonts. Connect the board, then run:

```sh
esphome config clock.yaml
esphome compile clock.yaml
esphome run clock.yaml
```

Select the USB serial port for the first flash. From the same directory, use `esphome run clock.yaml --device HOST` for later Wi-Fi updates, replacing `HOST` with the board's hostname or IP address.

## Hardware acceptance checks

After a successful compile, verify USB boot, Wi-Fi provisioning, SNTP sync, both touch controls, settings restoration after reboot, and OTA on the target board. Test the alarm with sound disabled and with a compatible speaker attached. Confirm a screen tap stops it, an alarm wakes a switched-off backlight, and the scheduled alarm fires once in the selected minute. Record firmware version, board revision, and observed results when reporting a test.
