# End-user guide

## Connect the clock to Wi-Fi

These steps start with the clock firmware already installed. For a new board or an update, follow [Build and flash](technical-reference.md#build-and-flash).

1. Power the board over USB. The screen shows **Waiting for network time** until the clock synchronizes.
2. On a phone or computer, join the `touch-clock-xxxxxx` Wi-Fi hotspot. The suffix identifies your device. Enter the setup password configured when the firmware was built.
3. Open the captive portal or visit `http://192.168.4.1/` while connected to the hotspot. Select your 2.4 GHz Wi-Fi network and enter its password.
4. Rejoin your regular Wi-Fi network. To open the clock controls, browse to `http://touch-clock-xxxxxx.local/` using the actual suffix from setup, then enter the clock's web username and password. If the hostname fails to resolve, use the board's IP address from your router.

The clock uses the timezone chosen when the firmware was built. If the displayed time is consistently off by several hours, check that setting with the person who installed the firmware.

## Use the touchscreen

- Tap **Brightness** on the lower left to cycle through 15%, 65%, and 100%.
- Tap **Switch to 24h** or **Switch to 12h** on the lower right to change the time format.
- When the alarm banner appears, tap anywhere on the screen to dismiss it.

## Set a daily alarm

1. Open the clock's web controls. Set **Daily Alarm Time** and turn on **Enable Daily Alarm**. The default alarm time is 07:00 and the alarm is initially disabled.
2. For sound, [connect a compatible passive speaker](technical-reference.md#speaker), then turn on **Enable Speaker**. The visual alarm works with sound disabled.
3. Select **Test Alarm** to check the display and speaker. The alarm lasts about 30 seconds. Tap the screen or select **Stop Alarm** to stop it early.

The alarm wakes the backlight if it was switched off. To turn off future alarms, switch off **Enable Daily Alarm**. To silence future alarms while keeping the visual alert, switch off **Enable Speaker**.

## Troubleshoot

| Symptom | What to check |
| --- | --- |
| The clock stays on **Waiting for network time** | Verify that the clock joined Wi-Fi and can reach a network time server. After a restart, the clock needs a fresh time sync. |
| The clock loses Wi-Fi after setting the time | It keeps time while it remains powered. Use the setup hotspot if you need to reconnect it. |
| The web controls do not open | Put your phone or computer on the same local network as the clock and try the board's IP address. |
| Buttons respond in the wrong part of the screen | Check the [panel profile and calibration](technical-reference.md#board-variants-and-touch-calibration). |
| The alarm appears but there is no sound | Check **Enable Speaker**, the speaker connection, and **Test Alarm**. |

See the [changelog](../CHANGELOG.md) for changes by firmware version.
