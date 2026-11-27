# Changelog

## Unreleased

- Added manual offline time setup, HTTPS with per-device self-signed certificates, and HTTP redirection in `0.2.0-alpha.15`. Factory reset clears the certificate and key.
- Moved the 12-/24-hour setting off the clock face and added a confirmed factory reset from the clock face in `0.2.0-alpha.14`.
- Made Wi-Fi recovery retry association without restarting the station, allowed more time for DHCP, and avoided restarting when the hostname is unchanged in `0.2.0-alpha.13`.
- Corrected swapped red and blue on the LCD and displayed the city and state for a valid weather ZIP code in `0.2.0-alpha.12`.
- Added a persistent eight-character setup password, a changeable web password, unique configurable hostnames, and grouped settings in `0.2.0-alpha.11`.
- Added authenticated Wi-Fi firmware uploads, a two-slot USB migration that preserves NVS, and bootloader rollback in `0.2.0-alpha.10`.
- Added a dedicated all-digits color picker, displayed the firmware version on the Web screen and settings page, and clarified the CN1 connector in `0.2.0-alpha.9`.
- Added optional automatic dimming with saved dark and bright reference readings, and archived the DHT11 and DHT22 datasheets in `0.2.0-alpha.8`.
- Added selectable DHT11 and DHT22 indoor temperature and humidity on GPIO27 in `0.2.0-alpha.7`.
- Archived the ESP32-2432S028R board schematic in the hardware documentation.
- Added persistent, individually configurable clock digit colors to the settings website in `0.2.0-alpha.6`.
- Added the local settings website, outdoor temperature by US ZIP code, and a countdown timer in `0.2.0-alpha.5`.
- Added first-run touchscreen calibration with four targets, saved per board, and recalibration by holding touch during reset in `0.2.0-alpha.4`.
- Updated touch sampling and matched the horizontal touch axis to the corrected LCD orientation in `0.2.0-alpha.3`.
- Updated the Rust preview to `0.2.0-alpha.2` and removed the LCD reflection in landscape mode.
- Added Rust preview `0.2.0-alpha.1` for the original ILI9341/XPT2046 board.
- Added first-boot Wi-Fi entry on the touchscreen, retry and recovery for saved networks, and a confirmed option to forget Wi-Fi.
- Added Rust touchscreen controls for brightness, 12/24-hour time, and the daily alarm with optional speaker output.
- Added separate Rust user and technical guides. Verified the ESP32 release build, flash image size, and Wi-Fi form input on the host. OTA and physical board validation remain pending.
- Consolidated the guides and added macOS prerequisites for a first build and USB flash.
- Documented USB flashing with the prebuilt Rust factory image and manual bootloader recovery.

## 0.1.0 (2026-11-27)

- Ported the standalone Wi-Fi clock to the ESP32-2432S028R LCD and resistive touchscreen.
- Added landscape time and date, touch brightness and time-format controls, and a daily visual alarm with optional sound through the onboard amplifier.
- Added the end-user guide, technical reference, and manufacturer datasheet.
- Compiled successfully with ESPHome 2026.10.2. Physical board validation is pending.

## Versioning and release process

The Rust application version is `package.version` in [Cargo.toml](firmware/rust/Cargo.toml). The ESPHome application version is `esphome.project.version` in [clock.yaml](firmware/standalone/clock.yaml). For the current toolchain and flashing steps, see [Build and flash from source](docs/technical-reference.md#build-and-flash-from-source).

1. Add user-visible changes and technical changes that affect installation, hardware, or compatibility under **Unreleased** as they land. Update the relevant guide in the same change.
2. For a firmware release, bump the application version. Use a patch for fixes, a minor version for new features, and the next major version for breaking changes after 1.0. Before 1.0, document breaking changes in the next minor version.
3. Move the unreleased entries into a dated heading for the new version. Record the verification performed and any remaining hardware checks.
4. Validate and compile the exact release configuration. Commit the version and changelog together, then tag that commit `vMAJOR.MINOR.PATCH`. Keep documentation-only changes under **Unreleased** when they follow an existing release.
