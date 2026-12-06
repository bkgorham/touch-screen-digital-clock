# Technical reference

This reference covers firmware **1.0.6** on `main`. For first boot and everyday use, see the [end-user guide](user-guide.md).

- [Build on a new Mac](#build-and-flash-from-source)
- [Flash over USB and preserve settings](#4-flash-over-usb-and-preserve-settings), [flash both slots](#flash-both-ota-slots-over-usb), or [erase and reinstall](#erase-the-board-and-reinstall-from-macos)
- [Build a factory image](#build-a-factory-image) or [build an OTA application image](#build-an-ota-update-file)
- [Wire the board and optional hardware](#hardware)
- [Monitor serial output and investigate resets](#troubleshooting)
- [Review firmware behavior](#firmware-behavior) and [test on hardware](#physical-acceptance-checks)

## Build and flash from source

Start here on a Mac with no development tools installed. You need an ESP32-2432S028R, a USB data cable, internet access, and access to the private GitHub repository. If you already have a factory image, use the [prebuilt-image instructions](user-guide.md#flash-a-factory-image-on-macos).

### 1. Install the macOS prerequisites

Open Terminal and request Apple's Command Line Tools. Complete the installer before continuing.

```sh
xcode-select --install
```

Check that Git and Python 3 are available. If `python3` is missing, install Python 3 from [Python.org](https://www.python.org/downloads/macos/).

```sh
git --version
python3 --version
```

Install stable Rust and Cargo with the official `rustup` installer. Choose the default installation when prompted. [Rust installation guide](https://rust-lang.org/tools/install/)

```sh
cd "$HOME"
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
source "$HOME/.cargo/env"
cargo --version
```

### 2. Install the ESP32 build and flash tools

Run these commands from your home directory. The ESP32 uses the Espressif Xtensa toolchain. [Rust on ESP toolchain guide](https://docs.espressif.com/projects/rust/book/getting-started/toolchain.html)

```sh
cargo +stable install espup --locked
cargo +stable install ldproxy --locked
cargo +stable install espflash --version 4.7.0 --locked
espup install --targets esp32 --toolchain-version 1.97.0.0
source "$HOME/export-esp.sh"
rustc +esp --version
espflash --version
```

In a new Terminal session, source `"$HOME/.cargo/env"` and `"$HOME/export-esp.sh"` again before building.

### 3. Clone and compile the firmware

Authenticate to GitHub with an account that has access to the repository. For a new checkout, run the commands below. If you already cloned the project, switch to `main` and open its `firmware/rust` directory.

```sh
mkdir -p "$HOME/Developer"
cd "$HOME/Developer"
git clone --branch main https://github.com/bkgorham/touch-screen-digital-clock.git
cd touch-screen-digital-clock/firmware/rust
```

From `firmware/rust`, set a build output path without spaces **before** running Cargo. This also works from a checkout whose name contains spaces, such as `Touch Screen Digital Clock`.

```sh
export CARGO_TARGET_DIR=/tmp/touch-clock-0.3.11-build
cargo build --release --locked
```

The standard release command applies the profile in `firmware/rust/Cargo.toml`. Firmware `1.0.6` uses `opt-level = "s"` and Cargo's default LTO and code generation settings. Hardware testing reproduced a DHT11 read failure on `0.3.25` with `opt-level = "z"` even when the other settings matched the working profile. The DHT11 was confirmed working on physical hardware with the standard `0.3.26` release build.

The first build downloads ESP-IDF 5.4.2, the pinned Espressif mDNS component, and the locked Rust dependencies. If you previously saw `Output directory contains spaces`, rerun with the export above. Cargo uses the new output directory on the next build. Cargo defaults to a shared, space-free ESP-IDF tools directory at `/tmp/.embuild/espressif`. If you override `ESP_IDF_TOOLS_INSTALL_DIR`, keep that value consistent when reusing a build directory. A CMake error saying a source “does not match the source … used to generate cache” means the build directory was configured with a different SDK location. Restore the original tools path or choose a fresh, space-free `CARGO_TARGET_DIR` and rebuild. Use that same output directory for flashing.

<a id="4-install-the-ota-layout-over-usb-and-verify-boot"></a>

### 4. Flash over USB and preserve settings

Use this USB command to update or recover a clock while keeping Wi-Fi, calibration, the HTTPS certificate, and other saved settings. It also works for a new board or an upgrade from a single-slot build. It installs the new bootloader and partition table, flashes the application to `ota_0`, and clears the OTA selection data. The old and new layouts use the same NVS partition at `0x9000`, so this command preserves settings from an earlier build of this firmware. Use the new build directory above to avoid reusing a bootloader or partition table from the earlier layout.

Plug in the board with a USB data cable. Run `ls /dev/cu.*` to identify the port that appears. Stay in `firmware/rust` in the same Terminal session so the flash command uses the same build output directory. In a new session, repeat the `CARGO_TARGET_DIR` export before flashing.

```sh
build_dir="${CARGO_TARGET_DIR:?Set CARGO_TARGET_DIR to the directory used to build}/xtensa-esp32-espidf/release"
espflash flash --monitor --flash-size 4mb \
  --bootloader "$build_dir/bootloader.bin" \
  --partition-table "$build_dir/partition-table.bin" \
  --erase-parts otadata --target-app-partition ota_0 \
  "$build_dir/touch-screen-digital-clock"
```

Select the board's serial port when prompted. If the tool cannot connect, hold **BOOT**, press and release **RESET**, release **BOOT**, and retry. After flashing, press **RESET** if the board does not restart. Check for `Clock firmware 1.0.6 starting` in the serial log, or check the version and **Running: ota_0** under **Info**. Complete touch calibration if prompted. With no saved Wi-Fi credentials, the clock opens the setup screen. Enter the network name and password and check that the displayed time updates after synchronization, or use **Set time** to start the clock offline. Press **Ctrl+C** to leave the serial monitor.

## Flash both OTA slots over USB

Use this procedure when you want both slots to boot the same firmware. A USB write to a single slot can leave an earlier image selected in the OTA metadata. This procedure makes the boot version independent of which slot was selected previously. It preserves saved settings and clears the old slot selection. Both slots will contain the new build, so the previous firmware will no longer be available as a rollback copy. The next Wi-Fi update can use this build as its rollback copy.

Exit the serial monitor with **Ctrl+C**, then run this in the Terminal where you built the firmware. Replace the example port with the port shown by `ls /dev/cu.*`.

```sh
PORT=/dev/cu.usbserial-XXXX
build_dir="${CARGO_TARGET_DIR:?Set CARGO_TARGET_DIR to the directory used to build}/xtensa-esp32-espidf/release"

flash_slot() {
  espflash flash --port "$PORT" --flash-size 4mb \
    --bootloader "$build_dir/bootloader.bin" \
    --partition-table "$build_dir/partition-table.bin" \
    "$@" "$build_dir/touch-screen-digital-clock"
}

flash_slot --after no-reset --erase-parts otadata --target-app-partition ota_0 &&
  flash_slot --monitor --target-app-partition ota_1
```

The first write installs the firmware in `ota_0` and leaves the board in the bootloader. The second writes `ota_1`, restarts, and opens the serial monitor. Verify both writes report **Flashing has completed!**, then check the firmware version in the startup log or under **Info**. The **Running** label under **Info** shows which slot booted. If the `ota_1` write fails, retry the second command. The successfully written `ota_0` remains available after a reset.

## Erase the board and reinstall from macOS

Use this when you want a clean reinstall or cannot reach **Device → Factory reset**. It erases the entire SPI flash, including Wi-Fi, calibration, the web password and certificate, and both firmware slots. The second command installs the current build and the clock starts in first-run setup.

Build the firmware first. Exit any serial monitor with **Ctrl+C** and run the following from the build Terminal. Replace the example port with the one shown by `ls /dev/cu.*`.

```sh
PORT=/dev/cu.usbserial-XXXX
build_dir="${CARGO_TARGET_DIR:?Set CARGO_TARGET_DIR to the directory used to build}/xtensa-esp32-espidf/release"
test -r "$build_dir/bootloader.bin" &&
  test -r "$build_dir/partition-table.bin" &&
  test -r "$build_dir/touch-screen-digital-clock" &&
  espflash erase-flash --chip esp32 --port "$PORT" &&
  espflash flash --monitor --port "$PORT" --chip esp32 --flash-size 4mb \
    --bootloader "$build_dir/bootloader.bin" \
    --partition-table "$build_dir/partition-table.bin" \
    --target-app-partition ota_0 "$build_dir/touch-screen-digital-clock"
```

Check the serial log for `Clock firmware 1.0.6 starting` and complete touch calibration. If the reinstall is interrupted after erasing, run the flash command again with the same build files. To update over USB and keep saved settings, use the [settings-preserving USB command](#4-flash-over-usb-and-preserve-settings).

If you already have a merged factory image, use the [factory image procedure in the end-user guide](user-guide.md#flash-a-factory-image-on-macos). The website’s **Device → Factory reset** clears the application settings and restarts the installed firmware. The USB procedure erases the entire flash and reinstalls the bootloader, partition table, and application.

## Build a factory image

From `firmware/rust`, after a successful release build, generate the merged image for a clean USB installation.

```sh
build_dir="${CARGO_TARGET_DIR:?Set CARGO_TARGET_DIR to the directory used to build}/xtensa-esp32-espidf/release"
mkdir -p target
espflash save-image --chip esp32 --flash-size 4mb --merge \
  --bootloader "$build_dir/bootloader.bin" \
  --partition-table "$build_dir/partition-table.bin" \
  --target-app-partition ota_0 \
  "$build_dir/touch-screen-digital-clock" target/touch-clock-1.0.6-factory.bin
```

Follow [Flash a factory image on macOS](user-guide.md#flash-a-factory-image-on-macos) from the `target` directory and set `IMAGE=touch-clock-1.0.6-factory.bin`. To preserve settings over USB, use the [settings-preserving flash procedure](#4-flash-over-usb-and-preserve-settings).

## Build an OTA update file

After a successful release build, run these commands from `firmware/rust` in the same Terminal session. Upload the generated `target/ota/touch-clock-1.0.6.bin` using [Update firmware over Wi-Fi](user-guide.md#update-firmware-over-wi-fi).

```sh
build_dir="${CARGO_TARGET_DIR:?Set CARGO_TARGET_DIR to the directory used to build}/xtensa-esp32-espidf/release"
mkdir -p target/ota
espflash save-image --chip esp32 --flash-size 4mb \
  --bootloader "$build_dir/bootloader.bin" \
  --partition-table "$build_dir/partition-table.bin" \
  --target-app-partition ota_0 \
  "$build_dir/touch-screen-digital-clock" target/ota/touch-clock-1.0.6.bin
```

The settings site authenticates the upload with the clock's web password. It streams the image to the inactive OTA slot and erases flash sectors incrementally while writing. The USB serial log reports upload start, the first write, progress, and verification. After the transfer, it verifies the clock image marker and ESP-IDF image, then selects that slot and restarts. The marker distinguishes clock builds from unrelated images. Use application binaries you trust and upload from a trusted local network. The running firmware remains selected if a transfer fails validation or is interrupted. A successful upload response requests that the browser close its connection. The upload tab pauses normal polling, waits eight seconds, then probes with bounded HEAD requests until it sees a new boot identifier. A reload displays the version that actually booted.

The bootloader uses separate `ota_0` and `ota_1` slots of 1,740,800 bytes each. An OTA boot is confirmed after initial hardware setup and at least three successful LCD refreshes over at least three seconds. A reset before confirmation allows the rollback-enabled bootloader to select the previous valid application. Internet access is unnecessary for the startup check. USB remains available for recovery. [ESP-IDF OTA and rollback](https://docs.espressif.com/projects/esp-idf/en/v5.4/esp32/api-reference/system/ota.html)

## Hardware

The default target is the original micro-USB ESP32-2432S028R with a 2.8-inch ILI9341 LCD and XPT2046 resistive touch. The [manufacturer datasheet](hardware/ESP32-2432S028R-datasheet.pdf) identifies the board and its connectors. The [manufacturer schematic](hardware/ESP32-2432S028R-schematic.pdf) shows the electrical connections.

| Function | Firmware pin assignment |
| --- | --- |
| LCD SPI | CLK GPIO14, MOSI GPIO13, CS GPIO15, DC GPIO2 |
| LCD backlight | GPIO21, LEDC channel 0 |
| Touch SPI | CLK GPIO25, MOSI GPIO32, MISO GPIO39, CS GPIO33 |
| Speaker amplifier input | GPIO26, LEDC channel 2 |
| Optional indoor temperature and humidity | CN1 GPIO27, DHT11 or DHT22 |
| Onboard photoresistor | GPIO34, ADC1, automatic dimming |

### Speaker

With USB power disconnected, plug a passive speaker rated for your board revision into the two-pin **SPK / P4** output marked **Speak** in the datasheet. The onboard amplifier drives both pins. Keep both speaker terminals isolated from ground. The firmware sends a 2.5 kHz PWM tone to the amplifier input. The speaker and backlight use separate LEDC timers so tone frequency changes keep the backlight PWM independent.

### Onboard amplifier shutdown modification

On the original single-Micro-B board, the schematic ties the SC8002B shutdown input (U5 pin 1) to ground. The amplifier therefore stays enabled while the clock runs. A clock with this wiring can emit a faint chirp during LCD updates even when the speaker output is idle. The original board has no firmware-controlled connection to that shutdown input. [Board schematic](hardware/ESP32-2432S028R-schematic.pdf)

This optional board modification reuses the onboard amplifier and speaker connector. It requires fine soldering and firmware with GPIO22 mute support. Confirm your board has the SC8002B and that the chosen CN1 contact is GPIO22 before wiring. Connector assignments can vary by board revision.

1. Unplug USB. Verify that U5 pin 1 is grounded, then isolate the chip leg from its original PCB pad. Verify the isolated leg is no longer shorted to ground before applying power.
2. Connect a **10 kΩ pull-up** from the isolated pin to the amplifier’s **3.3 V** rail. Connect **GPIO22 directly** to that same pin. Leave the speaker connected across **SPK / P4**.
3. Install firmware with the shutdown control. Use **Test alarm** and a short countdown to check the speaker. After each alert, listen through a minute change to confirm that the idle chirp is gone.

```text
3.3 V ──[ 10 kΩ ]──┬── U5 pin 1 (isolated SC8002B shutdown)
                   └── CN1 GPIO22 (open-drain)
```

GPIO22 releases the line at idle. The pull-up brings pin 1 high, muting the amplifier at reset and between alerts. During an audible alarm, snooze alert, countdown alert, or speaker test, GPIO22 pulls pin 1 low and holds it there through the gaps between beeps. Firmware 1.0.6 gives the amplifier **350 ms** to wake before the first beep and then runs for the configured alert duration.

On-device testing confirmed that GPIO22 shutdown stopped the idle chirp in 1.0.4 and that both alarm and timer audio still worked. The 200 ms wake-up delay in 1.0.5 improved the first beep on the tested clock. On-device testing confirmed that the 350 ms delay in 1.0.6 resolved the quieter first beep.

### Indoor sensor

Use a DHT11 or DHT22 rated for 3.3 V. Disconnect USB power while wiring. The documented V0.1 CN1 is a 4-pin, 1.25 mm-pitch PicoBlade-compatible connector with 3.3 V, GPIO27, and ground. Check the pitch across the first and fourth contacts. Their centers are 3.75 mm apart at 1.25 mm pitch and 3.0 mm apart on a JST SH connector. [Board connector reference](https://github.com/witnessmenow/ESP32-Cheap-Yellow-Display/blob/main/PINS.md#connector-types) Confirm the connector signals for your revision before attaching the sensor.

| Sensor signal | CN1 |
| --- | --- |
| VCC or + | 3.3 V |
| DATA or S | GPIO27 |
| GND or − | GND |

On either bare four-pin sensor, with the grille facing you and the pins down, the order from left to right is VCC, DATA, unused, GND. Follow the labels on a three-pin breakout. V0.1 has a 10 kΩ pull-up from GPIO27 to 3.3 V. Use short leads and start with that pull-up. In an enclosure, mount the sensor near a vent in a pocket separated from the warm ESP32 and backlight. [DHT wiring guide](https://learn.adafruit.com/dht/connecting-to-a-dhtxx-sensor)

### Ambient light

The board's photoresistor is wired to GPIO34 on ADC1. The firmware samples and smooths the raw ADC reading, with higher PWM duty representing a brighter backlight. Two saved reference readings map the light level to 15–100% backlight brightness and account for board and enclosure differences. The firmware uses the manual setting when automatic dimming is disabled, calibration is incomplete, or the ADC reading is unavailable. The Display screen previews manual adjustments and saves Auto and manual brightness together in NVS. Earlier installations retain their saved brightness and Auto mode on upgrade. Manual brightness can be set from 0–100%. At manual 0%, tapping the screen wakes it for ten seconds and consumes the first touch. During scheduled off hours, touch wake defaults to 30 seconds and can be set to 1–300 seconds in web settings. Alerts also wake the screen. The clock and web UI report the calculated automatic brightness separately from the applied backlight level, which changes gradually. The light reading is relative and uncalibrated in lux. The settings page reports ADC setup and read failures with their ESP-IDF error name. The firmware logs setup failures and changes in read error state over USB. Each sample averages successful conversions in an eight-read batch.

Give the onboard photoresistor an opening or a clear light pipe to the room. An opaque divider helps keep the display backlight out of that path.

The optional display-off schedule saves its enabled flag, local off and on minutes, and wake duration together in NVS. Saved schedules from earlier firmware use 30 seconds until a different duration is saved. Its interval includes the off minute and excludes the on minute, with overnight intervals wrapping at midnight. It leaves the backlight off during the interval except for touch wake or active alerts. The wake deadline uses a monotonic clock and applies even with a settings menu open. Scheduled wake uses a minimum backlight level of 35% so the display remains readable. The schedule waits for a valid local time.

### Printable enclosure

The [enclosure guide](hardware/enclosure/README.md) includes printable STLs, an editable model, fit checks, and assembly steps for the original Micro-B board and the supplied AM2302/DHT22 breakout, with two screw standoffs and an internal sensor wire passage.

### Hardware document sources

The English specification is by Shenzhen Jingcai Intelligent Co., Ltd. The repository contains the original PDF bytes from the [archived manufacturer documentation](https://github.com/witnessmenow/ESP32-Cheap-Yellow-Display/blob/main/OriginalDocumentation/2-Specification/ESP32-2432S028%20Specifications-EN.pdf). The two-sheet board schematic is revision V0.1 and is stored as downloaded from the [ArdBoard mirror](https://www.ardboard.com/downloads/ESP32_2432S028R_Schematics.pdf). The sensor documentation includes Aosong's [DHT11 datasheet](hardware/DHT11-datasheet.pdf) from the [Electrónicos Caldas mirror](https://www.electronicoscaldas.com/datasheet/DHT11_Aosong.pdf) and [DHT22/AM2302 datasheet](hardware/DHT22-datasheet.pdf) from the [Adafruit mirror](https://cdn-shop.adafruit.com/datasheets/Digital%20humidity%20and%20temperature%20sensor%20AM2302.pdf). The project's software license does not apply to these PDFs.

## Troubleshooting

Use the USB serial log to confirm which image booted and capture any reset. Use the certificate procedure when trusting the local HTTPS site.

### Monitor the clock over USB without flashing

Connect the clock to your Mac with a USB data cable. Run `ls /dev/cu.*` to identify the port, then substitute your port in this command.

```sh
espflash monitor --port /dev/cu.usbserial-XXXX --baud 115200
```

This opens the serial console without writing firmware or erasing settings. It can restart the clock when it connects. Wait for the clock to come online, then start the OTA upload from **Device → Firmware update** in the browser. Keep the monitor open through the upload and reboot. If the update fails, capture the last `OTA` line and any panic or backtrace that follows. Press **Ctrl+C** to exit.

### Diagnose a reboot during HTTPS

If opening settings triggers a reboot, [open the USB monitor](#monitor-the-clock-over-usb-without-flashing) and capture the serial log starting before the browser connects and continuing through the next startup. Include the firmware version, the panic and backtrace, and any `HTTPS task minimum free stack after handshake` or stack watchpoint line. The HTTPS task reserves 12 KiB of stack and logs its minimum free stack on the first settings page request. For USB recovery, [flash one slot while preserving settings](#4-flash-over-usb-and-preserve-settings) so the other firmware copy stays available.

The main task uses a 12 KiB stack. As of `0.3.29`, the weather worker uses a 10 KiB stack. During an idle-reset capture, include the `Main task minimum free stack` and `Weather task minimum free stack` lines if they appear. The weather worker reports after a fetch attempt. For weather TLS failures, also capture the preceding `Weather fetch starting` line, which reports free internal heap and the largest free block. Each task logs again when its lowest measured free stack decreases. For address decoding, use the ELF from the exact flashed build and match its SHA to the boot log. If the clock resets after an OTA update, record the booted version and application slot. Use the settings-preserving USB procedure to recover if the clock cannot stay online long enough for another upload.

### Capture an idle reset

To record the time leading up to a reset, start the USB monitor with macOS `script`. Substitute the port shown by `ls /dev/cu.*`.

```sh
script -q "$HOME/Desktop/clock-idle-$(date +%Y%m%d-%H%M%S).log" \
  espflash monitor --port /dev/cu.usbserial-XXXX --baud 115200
```

Keep the monitor open while the clock is idle. For a display-schedule test, close the clock’s browser tabs and let it reach the scheduled on time. If the clock resets, preserve the lines before the panic, the panic and backtrace, and the next boot’s version and reset reason. Note whether the browser was open and whether the log reached `Display scheduled off: false`.

### Verify the web certificate

The clock serves settings on TCP 443. Port 80 provides a redirect to the clock's HTTPS address. It generates a per-device P-256 key and self-signed certificate when first connected. The certificate uses the `.local` hostname as its common name and lists that hostname and the current IPv4 address as subject alternative names. Saving a different hostname invalidates the stored certificate and key. After restart and Wi-Fi reconnection, the clock generates both again for the new name. The certificate and key are stored in the same NVS namespace as the clock settings and erased by factory reset. A regular restart reuses them if the hostname and IP are unchanged. If DHCP assigns a different address while the clock is running, use its `.local` name for certificate matching or restart the clock to generate a certificate containing the new IP.

The clock logs `Web certificate SHA-256` on USB serial when HTTPS starts. With the clock connected by USB, run `espflash monitor --port /dev/cu.usbserial-XXXX` using your board's port. Press **RESET** if the startup log has already passed, then wait for Wi-Fi and HTTPS to come up. In a second Terminal window, retrieve the public certificate using the IP shown under **Info**. Compare the SHA-256 fingerprints before trusting the certificate in your browser or operating system. Repeat verification after a factory reset or anytime the clock generates a replacement certificate.

```sh
CLOCK_IP=192.168.1.23
openssl s_client -connect "$CLOCK_IP:443" </dev/null 2>/dev/null |
  openssl x509 -out clock-cert.pem
openssl x509 -in clock-cert.pem -noout -sha256 -fingerprint
```

## Firmware behavior

### Diagnostics

The authenticated `GET /api/status` response includes device diagnostics and the three timer presets. RSSI is sampled every five seconds while online and cleared when the station goes offline. Successful SNTP callbacks capture UTC epoch seconds for the current boot. The `diag-crash` key stores the most recent panic, watchdog, or brownout reset reason. The `diag-image` key stores version and slot after successful startup frames and, when required, OTA confirmation. Each key retains one record. NVS writes for diagnostics are best effort.

### Timer presets

The authenticated `POST /api/control` action `timer_presets` validates and stores all three presets together as JSON under `timer-presets` in the settings namespace. Each preset contains a printable ASCII name of 1–12 characters and a duration of 1–5,999 seconds. Upgrades from firmware without presets use the initial three shortcuts until the user saves a custom set. A preset uses the existing countdown and alert path. Factory reset clears the custom presets and diagnostic history.

Touch is pressure-polled over SPI. The 320 × 240 display uses a 4-bit indexed framebuffer with four interface colors, seven configurable colors for the digits, colon, bell, and stopwatch, and five intermediate edge colors. On boot, the firmware loads a saved calibration from NVS or shows four on-screen targets. The first three raw positions define an affine transform that handles swapped axes, mirroring, offset, and scale. The fourth position checks the transform before it is saved. Holding the screen during reset reopens calibration using raw pressure detection.

### Display rendering

Firmware 1.0.6 uses the original 1.0.0 LCD refresh behavior. The [changelog](../CHANGELOG.md#unreleased) records the experimental refresh builds and their hardware test results.

The clock and countdown use native-size 50 × 65 pixel glyphs rasterized from Roboto Mono. The packed bitmap stores three coverage levels for digits, colon, and dash. The license for these glyphs is included with the firmware source. [Roboto Mono project](https://github.com/googlefonts/RobotoMono) · [Font license](../firmware/rust/src/RobotoMono-OFL.txt)

Wi-Fi operates in station mode. The first-boot screen collects the SSID and password locally, and the application commits the pair in a single NVS entry after association and IP setup succeed. Opening the setup screen keeps the current connection until the user requests a change. Failed replacement attempts leave the saved pair available for recovery. **Forget Wi-Fi** clears that NVS entry and stops the station.

### Timekeeping and the daily alarm

The on-screen time editor sets the local date and time using the configured POSIX timezone and sets seconds to zero. It rejects dates and times that cannot be represented in that timezone. The clock starts SNTP after the network interface comes up, and a later network sync supersedes manual time. The settings site offers a curated list of IANA zone names mapped to recurring POSIX rules for ESP-IDF Newlib. NVS stores the selected name. An absent or unrecognized name defaults to `America/New_York`. Saving applies the rule without changing the stored UTC time or the monotonic countdown. The display, manual time editor, and daily alarm use the active rule. Firmware updates carry any changes to jurisdiction rules. NVS also stores brightness, time format, alarm time, alarm and speaker enable flags, and the last day on which the alarm triggered.

The alarm matches the configured local hour and minute. The saved last occurrence includes both the day and scheduled minute, so changing the time can schedule another alarm the same day. Changing the bell color or sound leaves the occurrence intact. The serial log reports when the local clock reaches the scheduled minute, including whether the schedule is active, the speaker is enabled, and the occurrence has already rung. Its duration is stored in NVS, defaults to 30 seconds, and applies to daily, snoozed, and test alarms. While an alarm is active, the time and AM/PM indicator alternate between visible and hidden once per second using the monotonic elapsed time. The alarm controls stay visible. The snooze interval is saved in NVS and defaults to nine minutes. The pending snooze uses a monotonic deadline in memory, so clock corrections affect the displayed next local time while preserving the delay. The status endpoint reports the next scheduled local date and time in the configured 12-hour or 24-hour format, ringing state, and pending snooze. Daily alarms take priority over test and timer alerts. When enabled, the speaker outputs a 2.5 kHz tone for 250 ms followed by 250 ms of silence, repeated during the alert. The speaker-enable setting applies to daily alarms and countdown alerts.

### Wi-Fi and local web settings

The settings website is served by ESP-IDF over local HTTPS when the station has an IP address and the clock has saved Wi-Fi credentials. The **Info** screen shows the hostname, HTTPS address, and firmware version. Its **Set time** button opens the local time editor even when the clock is offline. The default hostname uses the full station MAC address, is applied before DHCP, and is advertised as `<hostname>.local` via mDNS when available. A custom hostname is saved in NVS and takes effect after restart. If multicast discovery is unavailable, use the displayed IP address. Booting with saved Wi-Fi opens the clock face immediately and restores the station through the background recovery loop. Automatic Wi-Fi recovery distinguishes losing association from waiting on DHCP. It retries association if the radio link drops. If the station stays associated without an IP address for 45 seconds, it restarts the DHCP client while keeping the Wi-Fi association. It waits another 45 seconds before retrying DHCP. The USB serial log reports the firmware version, reset reason, Wi-Fi state transitions, and station disconnect reason code and RSSI. The ESP-IDF legacy PCNT, I²C, and timer-group messages are startup deprecation warnings. Use the station-disconnect line to investigate a radio link loss.

On first connection, the firmware generates and saves an eight-character setup password. Authenticated requests require the current password. A custom password replaces the setup password with a salted SHA-256 digest in NVS. The clock displays only the initial setup password, and the password is sent only to the HTTPS settings endpoint. The HTML, CSS, and JavaScript are embedded in the firmware. The device loop applies all settings changes from touch and HTTP. Starting in `0.3.28`, the HTTPS settings handler passes changes to that loop through a single-entry mailbox and waits up to two seconds for a reply. Wi-Fi provisioning stays on the clock. The 12/24-hour format uses the same saved setting from the website and the touchscreen picker. Holding the time digits for 750 ms opens the picker. A separate tap confirms the selection. The website sends factory reset through the authenticated settings endpoint after browser confirmation. It clears the application’s NVS namespace, including the certificate and key, then replies before restarting into first-run setup. Reset is blocked during a firmware upload or pending OTA verification. The four digit colors and the colon color are saved together in NVS as five 24-bit RGB values and converted to RGB565 for rendering. On upgrade, the firmware reads the earlier digit colors and gives the colon its original foreground color.

### Alarm time editor

The alarm preview and editor use the same 12/24-hour setting. The editor keeps changes in a draft until **Save** persists the local minute of day in NVS. **Cancel** discards the draft. Saving a changed time clears any pending snooze.

### Temperature and humidity

With a ZIP code configured, a background worker waits for network time, resolves the US ZIP through [Zippopotam.us](https://www.zippopotam.us/), and requests `current=temperature_2m,relative_humidity_2m` in one call from [Open-Meteo](https://open-meteo.com/en/docs). HTTPS uses the ESP-IDF certificate bundle. The settings site shows the city and state returned for the saved ZIP code. The clock and website show temperature in °F and relative humidity as a whole percentage when supplied. The refresh interval is configurable from 15 to 240 minutes and defaults to 15. Failed requests retry after five minutes. Cached outdoor readings expire after twice the configured interval without a successful update. The ZIP and the refresh interval are stored separately in NVS.

The indoor sensor is disabled by default. The saved web setting selects the start pulse and decoder. Both models share open-drain GPIO27, bounded pulse capture, and checksum validation. The clock reads about every ten seconds and removes the last reading if reception fails. Indoor readings work independently of Wi-Fi after the model is saved.

### Countdown timer

The countdown uses a monotonic deadline, so network time changes do not change its duration. Pause stores the remaining duration and resume creates a fresh deadline. NVS stores the default duration in seconds, with a five-minute fallback. The ready timer returns to this default after completion or cancellation. The website uses one `MM:SS` field for starting a countdown and saving the default. The field shows remaining time while the countdown is active. Running and paused state is held in memory. The active countdown shares the clock-face digit renderer. Completion shows a timer banner, flashes `00:00` once per second, and uses the existing speaker tone when enabled. The timer alert has its own NVS duration setting, with a six-second default.

### HTTP request limits

The HTTPS settings listener and the HTTP redirect each use a 4 KiB request-header buffer. Firmware through `0.2.0-alpha.15` used the ESP-IDF default of 512 bytes, which could return HTTP 431 before the login page or redirect was served.

## Physical acceptance checks

1. Flash over USB. Complete touch calibration, then verify that a device with no saved network opens the Wi-Fi setup form at 65% backlight. Verify that the clock starts in 12-hour mode.
2. Tap keys at the edges of the screen and enter a test network name and password with mixed case and symbols. Check that the password is masked.
3. Try an incorrect password. Verify that the device shows the failure and lets you retry. Connect successfully, wait for time sync, and reboot to verify automatic reconnect.
4. Open **Wi-Fi** and try an incorrect replacement password. Cancel and verify that the original network reconnects. Confirm that **Forget Wi-Fi** returns the device to setup and retains display and alarm settings.
5. After time sync, disconnect the access point and verify that timekeeping continues. Restore the access point and verify reconnection. On a test network, delay DHCP for more than 45 seconds and verify that the clock retries IP acquisition without dropping association.
6. Verify the brightness controls. Press and hold the time digits to open the time format picker, select **24-hour**, and verify that the clock and website show the saved format after reboot. Tap the bell on the clock face to open the alarm settings. Check that it shows a slash when the alarm is disabled. Verify scheduled alarm, speaker test, and settings restoration after reboot. With the speaker enabled, set a short alarm duration and verify that **Test alarm** sounds for that duration while the time flashes once per second. Then snooze a daily alarm, verify the website reports the new time, and confirm the speaker sounds again. Check both time formats and confirm the next alarm and snooze time show AM/PM only in 12-hour mode. Stop the alarm and verify the site shows the next daily occurrence.
7. Open **Info**, load the displayed address, and verify that an incorrect password is rejected. Enter the displayed setup password and change brightness and alarm settings. Apply one color with **Save all colors** and verify both digits and colon change. Then set distinct colors for the colon and numerals, including red and blue. Confirm all five colors survive reboot.
8. Set a valid US ZIP code. After time sync, confirm that the website shows the city and state and that temperature and relative humidity appear on both the clock and website. Change **Refresh interval (minutes)** to 240, reboot, and verify that 240 is still saved and the first reading loads. Restore 15 minutes, then clear the ZIP and verify that the outdoor readings disappear.
9. Save a default duration on the website and verify it survives reboot. Tap the top-left stopwatch to open the clock timer and test both ten-minute buttons. Set the stopwatch color on the website and verify it survives reboot. Start a short countdown from the browser, pause and resume it from the clock, verify that the running and paused countdown uses clock-size digits, then check that completion flashes `00:00` and plays the optional speaker tone for the configured duration. Repeat with **Cancel** and verify that the timer does not alert.
10. Connect a DHT11 or DHT22 and select it on the settings site. Verify that the display and browser show plausible indoor temperature and humidity. Reboot to verify model persistence, and test the second sensor model with the same wiring.
11. Capture dark and bright ambient readings, then enable dimming. Verify that the backlight fades down when the photoresistor is covered and rises when it is exposed to room light. Check that the **Display** screen toggles Auto and saves the manual slider position. Verify website synchronization, tap-to-wake at 0%, and retention after reboot. Test the display-off schedule from both interfaces, including an interval across midnight, temporary wake, and restoration of normal brightness at the on time.
12. Upgrade a single-slot clock build over USB using the two-slot command. Verify that Wi-Fi, touch calibration, and alarm settings are still present.
13. Upload an application binary over Wi-Fi and confirm the new version on the clock. Try an invalid or interrupted upload and verify that the prior build still runs. On a test unit, reset a newly updated application before it confirms startup to verify rollback.
14. Confirm that a new installation shows an eight-character setup password. Change it in the website, verify that the old password is rejected and the display no longer shows it, then reboot and verify the new password still works.
15. Put two clocks on the same network and confirm that their default hostnames differ. Rename one clock and verify the new DHCP and mDNS hostname after restart. Check that the certificate fingerprint changes and its common name and DNS alternative name match the new hostname. Use the displayed IP address to verify access from a client without mDNS.
16. Set a custom hostname, password, digit color, and time format. Open **Device → Factory reset** in the unlocked settings site. Select **Erase settings and restart**, then cancel and verify that settings stay in place. Repeat and confirm on a test unit. Verify that calibration and Wi-Fi setup reopen with factory defaults.
17. With Wi-Fi skipped, set a local date and time, confirm the time advances, reopen **Info → Set time**, and verify that a short test alarm can trigger offline.
18. Change the time zone from `America/New_York` to `Etc/UTC` and confirm the displayed time changes immediately. Reboot and verify the selection persists. Confirm factory reset restores `America/New_York`.
19. Open the HTTPS settings page in Brave, unlock it, and save a setting. Also visit the clock on port 80 and verify that it redirects to HTTPS. Match the HTTPS certificate fingerprint to the USB log. Verify that a regular restart on the same address reuses the certificate and that a confirmed factory reset generates a different fingerprint after network setup.

20. Save three custom timer presets and reboot. Start one from **Stopwatch → Presets**, check the duration and completion alert, then start a manual countdown and confirm its default is unchanged.
21. Open **Diagnostics**. Confirm the running slot and firmware against **Info**, check that uptime increases, and verify that the Wi-Fi signal and last network sync populate. After a reboot, confirm uptime restarts and the last healthy image is still listed. After an OTA update, confirm the slot and recorded image update.

See the [end-user guide](user-guide.md) for the steps users follow on the screen.
