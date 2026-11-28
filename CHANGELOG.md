# Changelog

## Unreleased

- Removed the retired standalone ESPHome firmware, its build-cache ignore rule, and the obsolete ESPHome exception in the project license. Historical credits and release notes are retained.

## 0.3.3 (2026-11-27)

- Matched web alarm status to the selected time format, enlarged active countdown digits, and flashed `00:00` during timer alerts.
- Documented [flashing both firmware slots over USB](docs/technical-reference.md#flash-both-ota-slots-over-usb), including how it preserves settings, clears the boot-slot selection, and replaces the previous rollback copy.
- Documented [USB factory reset and reinstall](docs/technical-reference.md#erase-the-board-and-reinstall-from-macos) for both a source build and a merged factory image, including first-boot verification.

## 0.3.2 (2026-11-27)

- Moved timer alert duration into the countdown timer group.

## 0.3.1 (2026-11-27)

- Combined web countdown entry, remaining time, and default duration into one editable `MM:SS` field.

## 0.3.0 (2026-11-27)

- Promoted the beta firmware to `0.3.0`.
- Consolidated the settings site changes for time zones, hostname certificate rotation, factory reset, shared and individual clock colors, and ambient light diagnostics.
- Included daily alarm snooze and next-alarm status, configurable countdown defaults and alert durations, flashing alerts, and the touch time-format picker.
- Updated the README and both guides for the current firmware, USB installation and recovery, and Wi-Fi updates.

## 0.2.0-beta.10 (2026-11-27)

- Added a 12-hour and 24-hour picker that opens by holding the clock face digits.

## 0.2.0-beta.9 (2026-11-27)

- Made the time flash on countdown completion and added a saved timer alert duration, defaulting to six seconds.

## 0.2.0-beta.8 (2026-11-27)

- Added a saved alarm duration and a one-second on/off flash for the clock time while an alarm is active.

## 0.2.0-beta.7 (2026-11-27)

- Added daily alarm snooze with a configurable nine-minute default, live next-alarm status on the settings site, and speaker alerts when a snoozed alarm sounds again. Speaker output defaults to enabled on fresh setups.

## 0.2.0-beta.6 (2026-11-27)

- Added a saved countdown default in web settings and ten-minute adjustment buttons on the clock.

## 0.2.0-beta.5 (2026-11-27)

- Made the ambient light reading explicit on the settings page and surfaced GPIO34 ADC setup and read failures. Retained valid conversions when some samples in a batch fail.

## 0.2.0-beta.4 (2026-11-27)

- Added the four-digit year to the clock face date.

## 0.2.0-beta.3 (2026-11-27)

- Added an embedded analog clock favicon to the settings site.

## 0.2.0-beta.2 (2026-11-27)

- Regenerate the HTTPS certificate and key when the device hostname changes.
- Apply the shared clock color to both the four digits and the colon.

## 0.2.0-beta.1 (2026-11-27)

- Moved firmware to beta. DHCP recovery now retries address acquisition without deliberately disconnecting the Wi-Fi station.
- Added ESP-IDF station disconnect reason and signal strength to the USB serial log.

## 0.2.0-alpha.19 (2026-11-27)

- Added an independent color picker for the clock’s colon and preserved existing digit colors on upgrade.

## 0.2.0-alpha.18 (2026-11-27)

- Added persistent web time zone selection under **Clock display**, defaulting to `America/New_York`. The display and daily alarm use the selected local time immediately.

## 0.2.0-alpha.17 (2026-11-27)

- Renamed the clock’s **Web** button to **Info** and moved the clock-face **Set time** control there. First-run manual time setup remains available.
- Moved factory reset to the authenticated settings website and documented a full erase and reinstall over USB on macOS.

## 0.2.0-alpha.16

- Increased the request-header limit from 512 bytes to 4 KiB on both the HTTPS settings server and the HTTP redirect server to accommodate browser requests that triggered HTTP 431.

## 0.2.0-alpha.15 (2026-11-27)

- Added manual offline time setup, HTTPS with per-device self-signed certificates, and HTTP redirection. Factory reset clears the certificate and key. Verified the release build and three targeted tests. On-device manual setup, HTTPS, and certificate reset checks are pending.

## 0.2.0-alpha.14 (2026-11-27)

- Moved the 12-/24-hour setting off the clock face and added a confirmed factory reset from the clock face.

## 0.2.0-alpha.13 (2026-11-27)

- Made Wi-Fi recovery retry association without restarting the station, allowed more time for DHCP, and avoided restarting when the hostname is unchanged.

## 0.2.0-alpha.12 (2026-11-27)

- Corrected swapped red and blue on the LCD and displayed the city and state for a valid weather ZIP code.

## 0.2.0-alpha.11 (2026-11-27)

- Added a persistent eight-character setup password, a changeable web password, unique configurable hostnames, and grouped settings.

## 0.2.0-alpha.10 (2026-11-27)

- Added authenticated Wi-Fi firmware uploads, a two-slot USB migration that preserves NVS, and bootloader rollback.

## 0.2.0-alpha.9 (2026-11-27)

- Added a dedicated all-digits color picker, displayed the firmware version on the Web screen and settings page, and clarified the CN1 connector.

## 0.2.0-alpha.8 (2026-11-27)

- Added optional automatic dimming with saved dark and bright reference readings, and archived the DHT11 and DHT22 datasheets.

## 0.2.0-alpha.7 (2026-11-27)

- Added selectable DHT11 and DHT22 indoor temperature and humidity on GPIO27.
- Archived the ESP32-2432S028R board schematic in the hardware documentation.

## 0.2.0-alpha.6 (2026-11-27)

- Added persistent, individually configurable clock digit colors to the settings website.

## 0.2.0-alpha.5 (2026-11-27)

- Added the local settings website, outdoor temperature by US ZIP code, and a countdown timer.

## 0.2.0-alpha.4 (2026-11-27)

- Added first-run touchscreen calibration with four targets, saved per board, and recalibration by holding touch during reset.

## 0.2.0-alpha.3 (2026-11-27)

- Updated touch sampling and matched the horizontal touch axis to the corrected LCD orientation.

## 0.2.0-alpha.2 (2026-11-27)

- Corrected mirrored LCD output in landscape mode.

## 0.2.0-alpha.1 (2026-11-27)

- Introduced the Rust firmware preview for the original ILI9341/XPT2046 board.
- Added first-boot Wi-Fi entry on the touchscreen, retry and recovery for saved networks, and a confirmed option to forget Wi-Fi.
- Added touchscreen controls for brightness, 12/24-hour time, and the daily alarm with optional speaker output.
- Added separate user and technical guides. Verified the ESP32 release build, flash image size, and Wi-Fi form input on the host. Full physical board validation was pending at this revision.
- Consolidated the guides and added macOS prerequisites for a first build and USB flash.
- Documented USB flashing with the prebuilt factory image and manual bootloader recovery.

## 0.1.0 (2026-11-27)

- Ported the standalone Wi-Fi clock to the ESP32-2432S028R LCD and resistive touchscreen.
- Added landscape time and date, touch brightness and time-format controls, and a daily visual alarm with optional sound through the onboard amplifier.
- Added the end-user guide, technical reference, and manufacturer datasheet.
- Compiled successfully with ESPHome 2026.10.2. Physical board validation was pending at this revision.

## Versioning and release process

The active firmware version is `package.version` in [Cargo.toml](firmware/rust/Cargo.toml). The clock shows this version under **Info** and on the settings site. For the current toolchain and flashing steps, see [Build and flash from source](docs/technical-reference.md#build-and-flash-from-source).

1. Add user-visible changes and technical changes that affect installation, hardware, or compatibility under **Unreleased** as they land. Update the relevant guide in the same change.
2. For a firmware release, bump the application version and update the README, guide version references, and example image filenames. Use a patch for fixes, a minor version for new features, and the next major version for breaking changes after 1.0. Before 1.0, document breaking changes in the next minor version.
3. Move the unreleased entries into a dated heading for the new version. Record the verification performed and any remaining hardware checks.
4. Validate and compile the exact release configuration. Commit the version and changelog together, then tag that commit with the full version, including the prerelease suffix when present, for example `v0.3.0`. Keep documentation-only changes under **Unreleased** when they follow an existing release.
