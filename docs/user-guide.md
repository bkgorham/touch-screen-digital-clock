# Clock setup and use

This guide covers the original micro-USB ESP32-2432S028R. The quick-install steps use the published `1.0.0` images. The optional speaker shutdown modification uses firmware `1.0.6` built from source.

## Start here

1. [Choose how to install or update](#choose-an-installation-method).
2. On first boot, [calibrate the screen](#calibrate-the-touchscreen), then [connect to Wi-Fi](#set-up-wi-fi-on-the-clock) or [set the time manually](#set-the-time-without-wi-fi).
3. For browser-based settings and updates, [open the clock’s HTTPS settings site](#open-the-settings-website).

Use the [screen gallery](screenshots/README.md) to find the controls shown in this guide. Once set up, jump to [alarm and timer](#use-the-clock-and-alarm), [display settings](#display-settings), [temperature readings](#temperature-and-humidity), or [maintenance](#maintenance-and-troubleshooting).

## Choose an installation method

The [prebuilt firmware folder](../firmware/prebuilt/README.md) contains both ready-to-use images. An over-the-air (OTA) update installs firmware over Wi-Fi. A USB flash can preserve settings or erase the board, depending on which procedure you choose.

| Starting point | Installation method |
| --- | --- |
| New board with a local source build | [Build and flash over USB](technical-reference.md#build-and-flash-from-source). |
| New board with a merged factory image | [Install a factory image over USB](#flash-a-factory-image-on-macos). |
| Running clock with working web settings and OTA support | [Update over Wi-Fi](#update-firmware-over-wi-fi) and retain settings. |
| USB update or recovery with settings to keep | [Flash over USB and preserve settings](technical-reference.md#4-flash-over-usb-and-preserve-settings). |
| USB update with the same build in both slots | [Flash both OTA slots](technical-reference.md#flash-both-ota-slots-over-usb) to retain settings and replace both firmware copies. |
| USB factory reset or clean installation | [Erase and flash a factory image](#flash-a-factory-image-on-macos) or [erase and reinstall from a local build](technical-reference.md#erase-the-board-and-reinstall-from-macos). |

## Flash a factory image on macOS

This USB factory reset erases the entire flash, including both firmware slots, saved Wi-Fi, calibration, and the HTTPS certificate. It then installs the merged factory image at offset `0x0`, with the application in `ota_0`. Use a settings-preserving USB update from the table above to retain your configuration.

1. Install `espflash` using the [macOS prerequisites](technical-reference.md#1-install-the-macos-prerequisites) and [ESP32 tool installation](technical-reference.md#2-install-the-esp32-build-and-flash-tools).
2. Download `touch-clock-1.0.0-factory.bin` from the [1.0.0 release](https://github.com/bkgorham/touch-screen-digital-clock/releases/tag/v1.0.0), or [build a factory image](technical-reference.md#build-a-factory-image).
3. Connect the board with a USB data cable. Run `ls /dev/cu.*` and identify the new port. Exit any serial monitor with **Ctrl+C**. Run the following from the directory containing the image and replace the example port with your board’s port.

   ```sh
   PORT=/dev/cu.usbserial-XXXX
   IMAGE=touch-clock-1.0.0-factory.bin

   test -r "$IMAGE" &&
     espflash erase-flash --chip esp32 --port "$PORT" &&
     espflash write-bin --chip esp32 --port "$PORT" 0x0 "$IMAGE"
   ```

4. Wait for flashing to finish. Press **RESET** if the board does not restart automatically, then verify that touch calibration and first-run setup appear. If the board was erased and the write failed, retry just the `espflash write-bin` command.

If the tool stays at **Connecting…**, hold **BOOT**, press and release **RESET**, then release **BOOT** and retry.

## Calibrate the touchscreen

When the board has no saved calibration, the clock shows **Touch calibration** before Wi-Fi setup or reconnecting to a saved network. Press and briefly hold the center of each crosshair until the next one appears, then lift your finger. A blunt stylus helps with small targets. The clock saves the calibration when all four points line up.

To recalibrate, press and hold the touchscreen while pressing **RESET**. Keep holding until **Touch calibration** appears, then lift and follow the targets. Calibrating again preserves Wi-Fi and alarm settings.

## Set up Wi-Fi on the clock

1. Power on the clock and finish touch calibration if prompted. **Wi-Fi setup** opens when the clock has no saved network.
2. Tap **Network** and enter the exact name of your 2.4 GHz network. Tap **Password** and enter its password. The keyboard switch cycles lowercase, uppercase, and symbols. Password characters appear as asterisks. Leave the password field empty for an open network.
3. Tap **Connect** and wait for the attempt to finish. If it fails, correct the details and try again. You can also choose **Skip** and return to setup later by tapping **Wi-Fi** on the clock.
4. After connecting, the clock saves the network and returns to the time and date screen. **Waiting for network time** appears until the first time sync.

On later starts, the clock opens the clock face and retries the saved network in the background. Tap **Wi-Fi** if you need to change networks or re-enter credentials. The clock defaults to 65% backlight and 12-hour time on its first run. Brightness and time format changes are remembered. The default time zone is `America/New_York` (US Eastern).

## Set the time without Wi-Fi

On the first-run Wi-Fi screen, tap **Set time**. Use the **+** and **−** buttons to enter the local year, month, day, hour, and minute. Enter the hour in 24-hour format, then tap **Set time** to start the clock. To reopen the editor from the clock face, tap **Info → Set time**.

The clock and daily alarm use the manually entered time while the board stays powered. Enter the time for the clock’s selected time zone. If the clock later connects and reaches a time server, network time takes over. After power loss, set the time again or reconnect to Wi-Fi for a fresh sync.

## Change or forget Wi-Fi

Tap **Wi-Fi** on the clock and enter the new network details. The saved network is replaced when the new connection succeeds. To clear the saved network and return to first-boot Wi-Fi setup, tap **Forget Wi-Fi** and confirm. Brightness, time format, and alarm settings are retained. If the network goes away after time has synchronized, the clock keeps time while powered and tries to reconnect.

The keyboard accepts printable ASCII. It supports open networks and compatible WPA personal networks using a password of 8–63 characters.

## Open the settings website

After connecting to Wi-Fi, tap **Info** on the clock. Open the displayed HTTPS address using its hostname or IP address from a phone or computer on the same network. An HTTP visit redirects to HTTPS. Use the IP address if the hostname does not resolve. The first time, enter the **eight-character setup password** displayed on the clock. The firmware version appears on the clock and website. The **Info** screen also shows **Running** with the current application slot, such as `ota_0` or `ota_1`. The clock uses a self-signed certificate, so browsers will flag it until you trust that device's certificate. The [certificate verification steps](technical-reference.md#verify-the-web-certificate) show how to match it to the clock's USB serial log. A factory reset replaces the certificate and key.

The website groups settings under **Clock display**, **Alarm and timer**, **Environment**, **Device**, and **Diagnostics**. Use the clock’s **Wi-Fi** screen to change network credentials.

### Change the time zone

Under **Clock display → Time zone**, choose a city or **Etc/UTC** and select **Save time zone**. The clock updates the displayed time immediately, uses the selected zone for the daily alarm, and remembers the zone after restart. Supported locations with daylight saving follow their local schedule. Factory reset restores `America/New_York`.

### Change the web password or hostname

- Under **Device → Web password**, enter the new password twice and select **Change password**. Use 8–64 printable ASCII characters without spaces. The new password is case-sensitive, takes effect immediately, and stays saved across restarts. The clock stops displaying the setup password.
- Under **Device → Hostname**, enter a name such as `kitchen-clock` and select **Save hostname and restart**. Each clock starts with a unique name based on its Wi-Fi MAC address. After restart, tap **Info** for the new hostname and IP address. The clock generates a new HTTPS certificate after reconnecting. [Verify its new fingerprint](technical-reference.md#verify-the-web-certificate) before trusting it.

## Use the clock and alarm

[See example screens](screenshots/README.md#alarm-and-snooze).

The clock face shows the weekday, month, day, and four-digit year once the time is set.

- Tap **Display** to open brightness settings. Tap **Auto** to turn automatic dimming on or off. With Auto off, slide left or right to set **0–100%**, then tap **Save**. At **0%**, tap once to wake the display temporarily, then tap **Display** again to edit it.
- To change the time format, press and hold the time digits for about one second, lift your finger, and tap **12-hour** or **24-hour**. You can also set it under **Clock display → Brightness and time format** on the website.
- Tap the bell in the top-right corner to open the alarm settings. A slash through the bell means the daily alarm is off. The large alarm time follows the clock’s 12-hour or 24-hour setting. Tap the time to open the editor, use the hour and minute controls, and select **Save**. In 12-hour mode, **AM / PM** switches between morning and evening. Select **Cancel** to discard edits. To schedule another alarm after one has already sounded today, save a different upcoming time and confirm that the header says **Daily alarm: Active**. Use **Activate alarm** or **Deactivate alarm** to change the schedule status. Use the alarm screen to enable the daily alarm, enable the optional speaker, or test the alarm. The factory alarm time is 07:00. The daily alarm starts disabled, with speaker output enabled for when you turn the alarm on. If you previously muted it, turn on **Speaker on** or check **Enable speaker for alerts** in web settings.
- When the daily alarm sounds, tap **Snooze** to silence it and have it sound again, or tap **Stop** to dismiss it. The time flashes one second on and one second off while the alarm is active. The alarm stops automatically after the configured duration. For speaker installation, see the [speaker wiring](technical-reference.md#speaker).

On the website, go to **Alarm and timer → Daily alarm**. Choose **Bell color** and select **Save alarm** to change the icon color. It defaults to yellow. Set **Snooze minutes** to 1–60 minutes (default **9**) and **Alarm duration (seconds)** to 1–600 seconds (default **30**), then select **Save alarm**. The duration applies to the daily alarm, snoozed alarms, and **Test alarm**. The website shows the next alarm date and time using the clock’s local time zone and 12-hour or 24-hour format and indicates when snooze is active and when the alarm will sound again. You can also snooze a ringing daily alarm from this page. **Stop alert** cancels an active snooze. A pending snooze clears if the clock restarts.

## Use the countdown timer

[See example screens](screenshots/README.md#countdown-and-presets).

Under **Alarm and timer → Countdown timer**, edit the displayed time when the timer is **Ready**. Enter minutes and seconds as `MM:SS`, from **00:01** to **99:59**. Select **Start** for a one-time countdown or **Save as default** to reuse that duration. The factory default is **05:00**, and the saved default survives a restart. The same field shows the remaining time while the timer is running or paused.

On the clock, tap the stopwatch icon in the top-left corner. It defaults to yellow. To change it, choose **Stopwatch color** under **Alarm and timer → Countdown timer** and select **Save timer settings**. Use **−10 min** and **+10 min** for large adjustments, or the one-minute and ten-second buttons for smaller changes. These adjustments apply to the next countdown only. You can pause, resume, or cancel from either place. While the countdown is running or paused, the Timer screen uses the same large digits as the clock face. The clock keeps counting when you return to the clock face or close the website.

When the countdown ends, the clock displays **Timer done** and flashes **00:00** one second on and one second off. With the speaker enabled, it also beeps twice per second during the alert, matching the daily alarm. The alert defaults to **6 seconds**. Change it using **Alert duration (seconds)** in the **Countdown timer** group. Enter 1–600 seconds and select **Save timer settings**. Tap the clock or select **Stop alert** on the site to dismiss it. The countdown clears when the clock restarts.

### Timer presets

In the web settings under **Alarm and timer → Countdown timer → Timer presets**, edit the three names and durations, then select **Save presets**. Enter 1–12 printable ASCII characters per name and a duration from **00:01** to **99:59**. The initial shortcuts are **Tea 03:00**, **Break 05:00**, and **Laundry 45:00**. Saved presets survive restarts and work without Wi-Fi once configured.

On the clock, tap the stopwatch icon, then **Presets**, and tap a shortcut to start it immediately. To leave without starting a countdown, tap **Back**. Presets use the same completion alert as manual countdowns and leave the default countdown duration as set.

## Display settings

[See example screens](screenshots/README.md#display-and-scheduling).

Use **Display** on the clock for the backlight and schedule. Use **Clock display** on the website for time zone, colors, and sensor calibration.

### Set up automatic dimming

1. Open **Clock display → Backlight and schedule → Automatic dimming** on the settings website. **Light sensor (GPIO34)** shows live ADC counts even when dimming is off. Cover and uncover the sensor for a few seconds to check for a change. If it shows an ADC error, copy the message for troubleshooting.
2. Put the clock in the darkest lighting you expect. Wait about two seconds for the displayed reading to settle, then select **Capture dark**.
3. Expose the sensor to the brightest room lighting you expect. Wait for the reading to settle, then select **Capture bright**.
4. Check **Use the onboard light sensor** and select **Save dimming**.

The clock saves both readings and gradually adjusts the backlight between 15% and 100%. If the two readings are too close, capture them again with a larger change in lighting. The clock and settings website share the saved Auto and manual brightness settings. On the website, use **Brightness and time format** for the manual slider and **Automatic dimming** for the Auto toggle and sensor calibration.

While Auto is on, the **Display** screen and the website’s **Automatic dimming** section show **Auto target**. This is the brightness the sensor calculation calls for. The current backlight can take a few seconds to catch up. The website shows **Saved dark** and **Saved bright** in ADC counts. At the saved dark reading the target is 15%, and at the saved bright reading it is 100%. If the target stays high while covered, compare the live reading with the saved dark reference and recapture it after the live value settles.

### Schedule display off hours

On the clock, tap **Display → Off schedule**. Turn the schedule on, set the **Off** and **On** times, and tap **Save**. On the web page, go to **Clock display → Backlight and schedule → Display off schedule** and select **Save schedule** after editing.

The schedule starts disabled with **11:00 PM off** and **7:00 AM on**. It uses the clock’s local time zone and starts working once the time is set. The schedule turns off the LCD backlight. Timekeeping, alarms, timers, touch input, and the website stay active. Tap the screen once to wake it for **30 seconds** during scheduled off hours. To change this, enter **Wake duration (seconds)** (1–300) in the same web schedule group and select **Save schedule**. The backlight turns off again when the wake duration expires if the schedule is still in its off period, even if a menu is open. Alerts also wake the display. At the scheduled on time, the clock returns to its saved manual brightness or automatic dimming.

### Change the clock digit colors

In the settings website, open **Clock display → Clock digit colors**. Choose **Digits and colon** and select **Save all colors** to apply one color to the whole time display. To set the colon or any numeral separately, use the row of pickers in clock-face order (two hour digits, colon, two minute digits) and select **Save individual colors**. The clock remembers all five colors after restart.

## Temperature and humidity

[See example screens](screenshots/README.md#indoor-and-outdoor-readings).

Indoor measurements use an optional wired sensor. Outdoor readings use the saved US ZIP code and requires internet access.

### Show indoor temperature and humidity

Connect a 3.3 V-rated DHT11 or DHT22 to the clock's CN1 connector using the [indoor sensor wiring](technical-reference.md#indoor-sensor). After connecting to Wi-Fi, open **Info** and go to **Environment → Indoor temperature and humidity**. Select the actual sensor model and choose **Save sensor**.

The clock and website show indoor temperature in °F and relative humidity in % after the first valid reading. The display uses **In** and **Out** when both indoor and outdoor readings are available. Select **Off** if you remove the sensor. The selected model is saved across restarts, and indoor measurements continue while the clock is offline.

<a id="show-outdoor-temperature"></a>

### Show outdoor temperature and humidity

Open **Environment → Outdoor temperature and humidity** in the settings website, enter a five-digit US ZIP code, and select **Save location**. After a valid ZIP lookup, the website shows the city and state for the saved ZIP code. The clock and website show outdoor temperature in °F and relative humidity as a percentage after the first successful weather update. If humidity is unavailable, the temperature still appears. Clear the ZIP field and save to turn the reading off. The weather comes from [Open-Meteo](https://open-meteo.com/).

Set **Refresh interval (minutes)** to any whole number from **15 to 240** and select **Save refresh interval**. The default is **15 minutes**. Both outdoor readings update together, and the interval survives a restart. Failed requests retry after five minutes. Readings disappear after two refresh intervals without a successful update.

## Maintenance and troubleshooting

Use a Wi-Fi update for routine upgrades. For a clock that cannot stay online, use the USB recovery instructions in the installation table.

### Update firmware over Wi-Fi

The first OTA-capable build is `0.2.0-alpha.10`. If your clock runs an earlier version, first install it over USB using the [migration instructions](technical-reference.md#4-flash-over-usb-and-preserve-settings). That procedure keeps saved settings from an earlier version of this firmware.

To watch the upload and reboot in Terminal, [open the USB serial monitor without flashing](technical-reference.md#monitor-the-clock-over-usb-without-flashing) before you start the update. If the clock restarts while idle, [capture the serial log to a file](technical-reference.md#capture-an-idle-reset).

1. On the clock, tap **Info** (called **Web** in earlier firmware), open the displayed address, and unlock it.
2. Under **Firmware update**, choose `touch-clock-1.0.0.bin` from the [1.0.0 release](https://github.com/bkgorham/touch-screen-digital-clock/releases/tag/v1.0.0), or [build the OTA application image](technical-reference.md#build-an-ota-update-file). Use the merged factory image only for USB.
3. Select **Upload and restart**. Keep the clock powered. The upload tab pauses settings requests during restart and reloads once the clock responds from a fresh boot. If it cannot confirm a restart, check the version under **Info** and reload the page manually.
4. After the clock reconnects, tap **Info** and open the address it shows. When upgrading from an HTTP-only version, [verify the new HTTPS certificate](technical-reference.md#verify-the-web-certificate) before trusting it. Check the firmware version and unlock with your saved web password.

### Device diagnostics

[See example screens](screenshots/README.md#device-settings-and-diagnostics).

Open the clock’s settings site, unlock it, and select **Diagnostics**. The page shows the firmware version, running OTA slot, uptime, latest restart reason, Wi-Fi status and signal in dBm, and most recent successful network time sync in UTC since boot. Setting the time manually does not count as a network sync.

The clock keeps the most recent panic, watchdog, or brownout reset reason and the last firmware version and slot that passed startup checks. Both records survive restarts and clear with a factory reset. For the backtrace and events leading up to a reset, [capture the USB serial log](technical-reference.md#capture-an-idle-reset).

### Restore factory defaults

Open and unlock the settings website from the address under **Info**. Under **Device → Factory reset**, select **Erase settings and restart**, then confirm in the browser. Factory reset clears saved Wi-Fi, the web password, the custom hostname, the HTTPS certificate and private key, touch and light calibration, sensor settings, clock colors, and alarm settings. The current firmware stays installed.

After restart, complete touch calibration, then set up Wi-Fi or set the time manually. The clock returns to 12-hour time and 65% brightness. After connecting to Wi-Fi, the clock generates a new HTTPS certificate and shows a new setup password under **Info**. For a full USB factory reset, including erasing and reinstalling the firmware, follow [Flash a factory image on macOS](#flash-a-factory-image-on-macos). This also works when the website is unreachable.

### Faint speaker chirp while idle

A faint chirp around LCD updates can occur with the onboard speaker amplifier. On the tested clock, using GPIO22 to shut down the amplifier between alerts stopped the idle chirp while keeping alarm and timer audio. This optional repair needs fine soldering and firmware with GPIO22 mute support. [Wiring diagram and test steps](technical-reference.md#onboard-amplifier-shutdown-modification)

### Website access problems

If Brave shows **Header fields are too long**, try the displayed HTTPS address in a private window or another browser. If the page opens, use **Firmware update** to install `0.2.0-alpha.16` or later. If the error persists, use the [settings-preserving USB flash procedure](technical-reference.md#4-flash-over-usb-and-preserve-settings).

If **Clock digit colors** or **Indoor temperature and humidity** is missing after unlocking, check the version and open the address shown on the clock. Use the [installation table](#choose-an-installation-method) to choose an update method, then reload the page.
