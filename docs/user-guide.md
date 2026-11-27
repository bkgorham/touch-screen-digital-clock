# Rust clock setup and use

This guide applies to the clock firmware preview on the `main` branch.

## Flash the prebuilt Rust image on macOS

These steps install Rust preview `0.2.0-alpha.15` on the original micro-USB ESP32-2432S028R. The local factory image is `firmware/rust/target/touch-clock-0.2.0-alpha.15-factory.bin` in the Touch Screen Digital Clock checkout. If your checkout has no local image, follow [Build and flash from source](technical-reference.md#build-and-flash-from-source). Use those steps for the one-time USB migration from an older Rust installation to preserve saved settings. Writing the merged factory image clears the settings partition.

1. Connect the board with a USB data cable. In Terminal, run `ls /dev/cu.*` and identify the new port. If you are unsure which appeared, compare the list with the board unplugged.
2. Replace `/dev/cu.usbserial-XXXX` with your board's port. The command below uses `esptool` from the existing Digital Clock Project Python environment. If yours is installed elsewhere, use that environment's Python executable.

   ```sh
   PORT=/dev/cu.usbserial-XXXX

   "$HOME/Documents/ChatGPT/Digital Clock Project/.venv/bin/python" \
     -m esptool --chip esp32 --port "$PORT" \
     write-flash 0x0 \
     "$HOME/Documents/ChatGPT/Touch Screen Digital Clock/firmware/rust/target/touch-clock-0.2.0-alpha.15-factory.bin"
   ```

3. Wait for flashing to finish. Press **RESET** if the board does not restart automatically, then follow the Wi-Fi setup steps below. If you are switching from ESPHome, enter your Wi-Fi and alarm settings again.

If `esptool` stays at **Connecting…**, hold **BOOT**, press and release **RESET**, then release **BOOT** and retry. The factory image includes the bootloader, partition table, and application. Write this merged image at address `0x0`.

## Calibrate the touchscreen

On the first boot with this firmware, the clock shows **Touch calibration** before Wi-Fi setup or reconnecting to a saved network. Press and briefly hold the center of each crosshair until the next one appears, then lift your finger. A blunt stylus helps with small targets. The clock saves the calibration when all four points line up.

To recalibrate, press and hold the touchscreen while pressing **RESET**. Keep holding until **Touch calibration** appears, then lift and follow the targets. Calibrating again preserves Wi-Fi and alarm settings.

## Set up Wi-Fi on the clock

1. Power on the clock after installing the Rust firmware. The **Wi-Fi setup** screen opens when the clock has no saved network.
2. Tap **Network** and enter the exact name of your 2.4 GHz network. Tap **Password** and enter its password. The keyboard switch cycles lowercase, uppercase, and symbols. Password characters appear as asterisks. Leave the password field empty for an open network.
3. Tap **Connect** and wait for the attempt to finish. If it fails, correct the details and try again. You can also choose **Skip** and return to setup later by tapping **Wi-Fi** on the clock.
4. After connecting, the clock saves the network and returns to the time and date screen. **Waiting for network time** appears until the first time sync.

On later starts, the clock tries the saved network automatically. If the connection fails, the setup screen opens with the saved network name. The clock defaults to 65% backlight and 12-hour time on its first run. Brightness and time format changes are remembered. The preview defaults to US Eastern time.

## Set the time without Wi-Fi

On the first-run Wi-Fi screen, tap **Set time**. Use the **+** and **−** buttons to enter the local year, month, day, hour, and minute. Enter the hour in 24-hour format, then tap **Set time** to start the clock. You can reopen the same editor from **Set time** at the top of the clock face.

The clock and daily alarm use the manually entered time while the board stays powered. The time uses the firmware's configured timezone. If the clock later connects and reaches a time server, network time takes over. After power loss, set the time again or reconnect to Wi-Fi for a fresh sync.

## Change or forget Wi-Fi

Tap **Wi-Fi** on the clock and enter the new network details. The saved network is replaced when the new connection succeeds. To clear the saved network and return to first-boot Wi-Fi setup, tap **Forget Wi-Fi** and confirm. Brightness, time format, and alarm settings are retained. If the network goes away after time has synchronized, the clock keeps time while powered and tries to reconnect.

The keyboard accepts printable ASCII. It supports open networks and compatible WPA personal networks using a password of 8–63 characters.

## Use the clock and alarm

- Tap **Light** to cycle through 15%, 65%, and 100%. To change the time format, use **Clock display → Brightness and time format** on the website, set **12-hour time**, and select **Save display**.
- Tap **Alarm** to edit the alarm time, enable the daily alarm, enable the optional speaker, or test the alarm. The alarm starts at 07:00 with the alarm and speaker disabled.
- Tap anywhere while the alarm banner is visible to stop it. The alert also stops after 30 seconds. For speaker installation, see the [speaker wiring](technical-reference.md#speaker).

## Restore factory defaults

On the clock face, tap **Reset**, then choose **Erase settings** to confirm or **Cancel** to go back. Factory reset clears saved Wi-Fi, the web password, the custom hostname, the HTTPS certificate and private key, touch and light calibration, sensor settings, digit colors, and alarm settings. The current firmware stays installed.

After restart, complete touch calibration and Wi-Fi setup. The clock returns to 12-hour time and 65% brightness. After connecting to Wi-Fi, the clock generates a new HTTPS certificate and shows a new setup password under **Web**.

## Open the settings website

After connecting to Wi-Fi, tap **Web** on the clock. Open the displayed hostname or IP address from a phone or computer on the same network. The local site uses HTTPS. An HTTP visit redirects to HTTPS. Use the IP address if the hostname does not resolve. The first time, enter the **eight-character setup password** displayed on the clock. The firmware version appears on the clock and website. The clock uses a self-signed certificate, so browsers will flag it until you trust that device's certificate. The [certificate verification steps](technical-reference.md#verify-the-web-certificate) show how to match it to the clock's USB serial log. A factory reset replaces the certificate and key.

If **Clock digit colors** or **Indoor temperature and humidity** is missing after unlocking, check the version and open the address shown on the clock. Update over USB with [Build and flash from source](technical-reference.md#build-and-flash-from-source), then reload the page.

The website groups settings under **Clock display**, **Alarm and timer**, **Environment**, and **Device**. Use the clock screen for Wi-Fi credentials.

### Change the web password or hostname

- Under **Device → Web password**, enter the new password twice and select **Change password**. Use 8–64 printable ASCII characters without spaces. The new password is case-sensitive, takes effect immediately, and stays saved across restarts. The clock stops displaying the setup password.
- Under **Device → Hostname**, enter a name such as `kitchen-clock` and select **Save hostname and restart**. Each clock starts with a unique name based on its Wi-Fi MAC address. After restart, tap **Web** for the new hostname and IP address.

## Set up automatic dimming

1. Open **Automatic dimming** on the settings website.
2. Put the clock in the darkest lighting you expect. Wait about two seconds for the displayed reading to settle, then select **Capture dark**.
3. Expose the sensor to the brightest room lighting you expect. Wait for the reading to settle, then select **Capture bright**.
4. Check **Use the onboard light sensor** and select **Save dimming**.

The clock saves both readings and gradually adjusts the backlight between 15% and 100%. If the two readings are too close, capture them again with a larger change in lighting. Tap **Light** on the clock to turn off automatic dimming and cycle the manual brightness.

## Change the clock digit colors

In the settings website, open **Clock digit colors**. Choose **All digits** and select **Save all digits** to apply one color across the clock. To set each position separately, use the hour and minute pickers and select **Save individual colors**. The clock remembers the colors after restart.

## Show indoor temperature and humidity

Connect a 3.3 V-rated DHT11 or DHT22 to the clock's CN1 connector using the [indoor sensor wiring](technical-reference.md#indoor-sensor). After connecting to Wi-Fi, open **Web** and go to **Indoor temperature and humidity**. Select the actual sensor model and choose **Save sensor**.

The clock and website show indoor temperature in °F and relative humidity in % after the first valid reading. The display uses **In** and **Out** when both indoor and outdoor readings are available. Select **Off** if you remove the sensor. The selected model is saved across restarts, and indoor measurements continue while the clock is offline.

## Show outdoor temperature

Open **Outdoor temperature** in the settings website, enter a five-digit US ZIP code, and select **Save location**. After a valid ZIP lookup, the website shows the city and state for the saved ZIP code. The temperature appears in °F on the clock and the website after the first successful weather update. Clear the ZIP field and save to turn the reading off. The weather comes from [Open-Meteo](https://open-meteo.com/).

## Use the countdown timer

Tap **Timer** on the clock or open **Countdown timer** on the website. Set a duration from 1 second to 99 minutes 59 seconds, then select **Start**. You can pause, resume, or cancel it from either place. The clock keeps counting when you return to the clock face or close the website.

When the countdown ends, the clock displays **Timer done**. If the speaker is enabled, the clock also plays the alert tone. Tap the clock or select **Stop alert** on the site to dismiss it. The countdown clears when the clock restarts.

## Update firmware over Wi-Fi

The first OTA-capable build is `0.2.0-alpha.10`. If your clock runs an earlier version, first install it over USB using the [migration instructions](technical-reference.md#4-install-the-ota-layout-over-usb-and-verify-boot). That procedure keeps saved settings from an existing Rust installation.

1. On the clock, tap **Web**, open the displayed address, and unlock it.
2. Under **Firmware update**, choose the [clock application .bin](technical-reference.md#build-an-ota-update-file). Use the merged factory image only for USB.
3. Select **Upload and restart**. Keep the clock powered until it restarts.
4. Reload the settings page and check the new firmware version. Use your saved web password again if prompted.

After power loss, either set the time manually or wait for another network sync.
