# Rust firmware technical reference

The preview implements the clock on the original micro-USB ESP32-2432S028R with an ILI9341 LCD and XPT2046 touch. The [datasheet](hardware/ESP32-2432S028R-datasheet.pdf) and the [original pin assignments](technical-reference.md#hardware) apply. Touch is pressure-polled over SPI. The 320 × 240 display uses a 2-bit indexed framebuffer. GPIO21 controls backlight PWM and GPIO26 drives the onboard speaker amplifier from a separate PWM timer.

Wi-Fi operates in station mode. The first-boot screen collects the SSID and password locally, and the application commits the pair in a single NVS entry after association and IP setup succeed. Opening the setup screen keeps the current connection until the user requests a change. Failed replacement attempts leave the saved pair available for recovery. **Forget Wi-Fi** clears that NVS entry and stops the station.

The clock starts SNTP after the network interface comes up. Time is formatted using ESP-IDF's POSIX timezone rules. The build defaults to US Eastern time with daylight saving. Set the `CLOCK_TZ` environment variable at build time to select another POSIX rule, such as `UTC0`. NVS also stores brightness, time format, alarm time, alarm and speaker enable flags, and the last day on which the alarm triggered.

The alarm matches the local hour and minute once per day. Its visual banner lasts 30 seconds. When enabled, the speaker outputs a 2.5 kHz tone in short bursts. The touchscreen settings provide the alarm and display controls for this preview. Web controls and OTA are pending, along with alternate LCD profiles.

## Build and flash from source

For the local prebuilt image, use the [macOS USB flashing instructions](rust-user-guide.md#flash-the-prebuilt-rust-image-on-macos).

Install stable Rust with `rustup`, then install the Xtensa toolchain and the flash tools. ESP-IDF 5.4.2 and the Rust dependencies are selected by [Cargo configuration](../firmware/rust/.cargo/config.toml) and [Cargo.lock](../firmware/rust/Cargo.lock). This preview was built with Espressif's Rust toolchain 1.97.0.0. See the [Rust on ESP toolchain guide](https://docs.espressif.com/projects/rust/book/getting-started/toolchain.html).

```sh
cargo install espup --locked
cargo install ldproxy --locked
cargo install espflash --version 4.7.0 --locked
espup install --targets esp32 --toolchain-version 1.97.0.0
. "$HOME/export-esp.sh"
cd firmware/rust
# If the checkout path contains spaces, set CARGO_TARGET_DIR before building.
cargo build --release --locked
build_dir="${CARGO_TARGET_DIR:-target}/xtensa-esp32-espidf/release"
espflash flash --monitor --flash-size 4mb \
  --bootloader "$build_dir/bootloader.bin" \
  --partition-table "$build_dir/partition-table.bin" \
  "$build_dir/touch-screen-digital-clock"
```

Connect the board over USB and select its serial port when prompted by espflash. If your checkout path contains spaces, set `CARGO_TARGET_DIR` to an absolute path without spaces before building. If ESP-IDF is also installed under a path with spaces, set `ESP_IDF_TOOLS_INSTALL_DIR` to `custom:/absolute/path/without-spaces`. After flashing from ESPHome, enter the network and alarm settings on the device.

## Physical acceptance checks

1. Flash over USB. With no saved Rust network, verify that the setup form appears at 65% backlight and that the clock starts in 12-hour mode.
2. Tap keys at the edges of the screen and enter a test network name and password with mixed case and symbols. Check that the password is masked.
3. Try an incorrect password. Verify that the device shows the failure and lets you retry. Connect successfully, wait for time sync, and reboot to verify automatic reconnect.
4. Open **Wi-Fi** and try an incorrect replacement password. Cancel and verify that the original network reconnects. Confirm that **Forget Wi-Fi** returns the device to setup and retains display and alarm settings.
5. After time sync, disconnect the access point and verify that timekeeping continues. Restore the access point and verify reconnection.
6. Verify the brightness and time-format controls, scheduled alarm, visual test, speaker test, tap-to-dismiss, and settings restoration after reboot.

See the [end-user guide](rust-user-guide.md) for the steps users follow on the screen.
