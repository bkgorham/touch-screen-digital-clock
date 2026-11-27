# Touch Screen Digital Clock

A standalone ESPHome clock for the Sunton ESP32-2432S028R. The 2.8-inch LCD shows the local time and date in landscape. Tap **Brightness** to cycle through 15%, 65%, and 100%, or tap the right-hand control to switch between 12- and 24-hour time. A local web page controls the backlight, time format, daily alarm, and optional speaker. The firmware runs independently of Home Assistant.

## Board and speaker

The default display profile targets the original micro-USB board with an ILI9341 LCD and XPT2046 resistive touch. The LCD and touch controller have separate SPI buses. See the [board schematic](https://www.ardboard.com/downloads/ESP32_2432S028R_Schematics.pdf) and [ESPHome display profiles](https://esphome.io/components/display/mipi_spi/).

| Function | Connection |
| --- | --- |
| LCD SPI | CLK GPIO14, MOSI GPIO13, CS GPIO15, DC GPIO2 |
| LCD backlight | GPIO21 |
| Touch SPI | CLK GPIO25, MOSI GPIO32, MISO GPIO39, CS GPIO33, IRQ GPIO36 |
| Optional sound | GPIO26 feeds the onboard amplifier. The speaker plugs into its two-pin **SPK / P4** output. |

The clock can use a visual alarm by itself. For sound, attach a passive speaker rated for your board revision across the amplifier's two output pins, with power disconnected. Both speaker terminals are driven by the amplifier. Keep both terminals isolated from ground. Enable **Speaker** in the web controls and use **Test Alarm**.

Dual-USB boards may use ST7789V or ILI9342 displays. For these resistive-touch variants, try the corresponding `ESP32-2432S028-7789` or `ESP32-2432S028-9342` setting for `panel_model` in `clock.yaml`. Use `panel_rotation: 0` for the native landscape ILI9342 profile. Verify touch alignment after changing the model. Use the [ESPHome touch calibration guide](https://esphome.io/components/touchscreen/#calibrating-the-touchscreen) to adjust the axes and raw limits for your panel.

## Build and flash

From the repository root, use Python 3.12 or newer and a USB data cable.

```sh
python3 -m venv .venv
source .venv/bin/activate
python -m pip install esphome==2026.10.2
cd firmware/standalone
cp secrets.yaml.example secrets.yaml
```

Set your timezone and replace all sample passwords in `secrets.yaml`. Then connect the board and run:

```sh
esphome config clock.yaml
esphome run clock.yaml
```

1. Join the clock's `touch-clock-xxxxxx` setup hotspot with your setup password. Open the captive portal or visit `http://192.168.4.1/` and connect the clock to 2.4 GHz Wi-Fi.
2. Return to your Wi-Fi network and visit `http://touch-clock-xxxxxx.local/`, using the actual MAC suffix. If mDNS is unavailable, look up the clock's address in your router or the ESPHome log. Sign in with the web credentials from `secrets.yaml`.
3. Set **Daily Alarm Time** and turn on **Enable Daily Alarm**. The alarm shows on the LCD for 30 seconds and wakes a switched-off backlight. Tap the display or select **Stop Alarm** to dismiss it. Sound is off by default.

The clock gets time through SNTP. After a successful sync, it keeps time during network outages while powered. After a restart it waits for another sync. Use the hostname or IP address with `esphome run clock.yaml --device HOST` for subsequent Wi-Fi updates.

## Sensor ideas

The original board's onboard photoresistor on GPIO34 can support relative ambient-light readings for automatic dimming. For indoor temperature, a separate sensor mounted away from the ESP32 and backlight will give a better reading of room air. Both are deferred.

## Credit

Adapted from the standalone firmware in [Brian Gorham's HU-058 ESPHome clock](https://github.com/bkgorham/HU-058_ESPHome/tree/46d9e1f/firmware/standalone). Touch calibration starts from [Clyde Stubbs's ESPHome board example](https://github.com/clydebarrow/sample-configs/blob/main/display-lvgl/esp32-2432s028.yaml).
