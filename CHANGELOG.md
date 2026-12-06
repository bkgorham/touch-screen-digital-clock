# Changelog

Firmware releases are listed newest first. See [versioning and release process](#versioning-and-release-process) for how builds are named and recorded. Printable enclosure revisions are tracked in the [enclosure guide](docs/hardware/enclosure/README.md#revision-history).

## Unreleased

- Tested reduced idle LCD refreshes in 1.0.1 and duplicate SPI frame suppression in 1.0.2. On-device listening confirmed that the random idle clicks stopped. A faint click remained when the displayed time changed. Later testing of 1.0.2 showed repeated resets with corrupted backtraces and a FreeRTOS semaphore assertion. It remains a test build. The same FreeRTOS assertion also reproduced on 1.0.1, so duplicate-frame suppression is not required to trigger it. The clock returned to stable operation after restoring the published 1.0.0 image. The underlying cause remains unconfirmed.
- Rebuilt the unchanged 1.0.0 source with the current toolchain and confirmed stable operation on the clock. The 1.0.3 comparison keeps the original redraw schedule and suppresses duplicate LCD transfers at the display boundary using the ESP32 ROM CRC routine. On-device testing reported fewer chirps and a crash shortly after the weather fetch returned. The backtrace was corrupted. The published 1.0.0 image remains the stable fallback.
- Built 1.0.4 from the verified 1.0.0 firmware, with GPIO22 controlling the modified onboard amplifier shutdown. On-device testing confirmed the clock stayed silent between alerts.
- Added a 200 ms speaker amplifier wake-up before audio in 1.0.5. Restored the rear shells without the external amplifier mount.
- Increased the amplifier wake-up delay to 350 ms in 1.0.6. On-device testing confirmed that this resolved the quieter first beep.

## 1.0.0 (2026-12-01)

- First stable release for the original single Micro-B ESP32-2432S028R. Includes touchscreen setup, local HTTPS settings, daily alarm with snooze, timer presets, display scheduling, indoor and outdoor readings, and OTA updates.
- Includes the screen gallery and the revision 13 front bezel, which adds 1 mm of clearance between the touchscreen and bezel lip.
- Packaged the OTA application and merged USB factory images. The daily alarm, snooze, and timer audio were verified on the pre-release firmware. The 1.0.0 images passed build and packaging checks.

## 0.3.37 (2026-12-01)

- Clarified the daily alarm status and touchscreen controls. Added serial diagnostics when the clock reaches the scheduled time. On-device testing confirmed that the daily alarm fired at the scheduled time and that snooze worked. Added a screen gallery for the touchscreen and web settings.

## 0.3.36 (2026-12-01)

- Fixed a daily alarm scheduling bug that could skip a new time after an earlier alarm had already sounded the same day.

## 0.3.35 (2026-12-01)

- Changed alarm and countdown audio to two beeps per second, with 250 ms on and 250 ms off at 2.5 kHz.

## 0.3.34 (2026-11-29)

- Kept weather polling and LCD drawing out of the main loop’s function body at compile time, and removed a temporary humidity string allocation. Initial on-device verification showed no resets after boot, a completed weather fetch, and successful saves of multiple refresh intervals from the web settings. The underlying cause of the earlier resets remains unconfirmed.

## 0.3.33 (2026-11-29)

- Added a saved outdoor weather refresh interval of 15–240 minutes, with a 15-minute default. Failed requests still retry after five minutes.

## 0.3.32 (2026-11-29)

- Added outdoor relative humidity beside the temperature on the touchscreen and settings website. Both values use the same Open-Meteo request.

## 0.3.31 (2026-11-29)

- Moved the alarm time editor into the alarm module and restored the shared clock digit renderer to its 0.3.29 implementation. Initial hardware testing reported stable operation and confirmed that a touchscreen alarm edit saved successfully and appeared in the web settings.

## 0.3.30 (2026-11-29)

- Enlarged the on-clock alarm time, matched it to the clock's 12-hour or 24-hour setting, and added a tap-to-edit screen with Save and Cancel.

## 0.3.29 (2026-11-29)

- Reclaimed 10 KiB of task stack allocation for the heap after outdoor weather TLS failed with an mbedTLS allocation error. Added internal heap diagnostics before weather fetches. Outdoor weather recovered on the physical clock, with no further resets reported in the initial check.

## 0.3.28 (2026-11-29)

- Replaced the web-command channel with a single-entry synchronized mailbox. The 0.3.27 diagnostic build faulted while polling the channel with both local web listeners disabled. On-device stability verification is pending.

## 0.3.27 (2026-11-29)

- Increased the main task stack from 8 to 12 KiB and the weather worker stack from 12 to 16 KiB after 0.3.26 reports of resets with corrupted backtraces. Added serial logging of both tasks' minimum free stack. On-device stability verification is pending.

## 0.3.26 (2026-11-29)

- Restored the release profile used by the verified DHT11 comparison build. Hardware testing reproduced the failure with `opt-level = "z"` alone. Confirmed that the DHT11 reads again on physical hardware running `0.3.26`.

## 0.3.25 (2026-11-28)

- Added a web diagnostics page for firmware, OTA slot, uptime, reset reasons, Wi-Fi signal, and network time sync. The clock retains the latest abnormal reset and the last firmware to pass startup checks.
- Added three named timer presets. Edit them on the website and start them from the stopwatch screen.
- Enabled size-focused release compilation, reducing the OTA image by about 96 KiB.

## 0.3.24 (2026-11-28)

- Replaced the Timer button with a top-left stopwatch icon, yellow by default with a saved web color setting.

## 0.3.23 (2026-11-27)

- Matched the alarm bell color picker height and padding to the clock digit color pickers.
- Removed the retired standalone ESPHome firmware, its build-cache ignore rule, and the obsolete ESPHome exception in the project license. Historical credits and release notes are retained.
- Documented macOS serial monitoring without flashing and how to capture an idle reset.
- Verified incremental OTA on a physical clock running `0.3.16`. The cause of the idle reset reported on `0.3.22` remains open.

## 0.3.22 (2026-11-27)

- Fixed an overlength NVS key that stopped the clock when saving a display schedule. The touchscreen now reports a schedule save failure without exiting the application.

## 0.3.21 (2026-11-27)

- Kept the display schedule limited to the backlight, made temporary wake brighter, and reapplied scheduled blanking when its wake duration expires even with a menu open.

## 0.3.20 (2026-11-27)

- Replaced enlarged bitmap digits with native-size, antialiased Roboto Mono digits on the clock and timer.

## 0.3.19 (2026-11-27)

- Set scheduled touch wake to 30 seconds by default and made it configurable under the web display schedule.

## 0.3.18 (2026-11-27)

- Renamed Light to Display and added a saved daily display-off schedule on the clock and website. The schedule defaults to disabled with 11:00 PM off and 7:00 AM on.

## 0.3.17 (2026-11-27)

- Centered the colon vertically between the large digits on the clock and countdown displays.

## 0.3.16 (2026-11-27)

- Switched OTA to incremental flash erases and added serial logging for upload, flash-writing progress, and image verification.

## 0.3.15 (2026-11-27)

- Matched the height and padding of the shared and individual clock color pickers.

## 0.3.14 (2026-11-27)

- Made the clock-face bell yellow by default and added a saved Bell color picker to the Daily alarm settings.

## 0.3.13 (2026-11-27)

- Close the OTA upload connection after success, pause settings polling during reboot, and reload the upload tab when the clock responds from a new boot.

## 0.3.12 (2026-11-27)

- Reduced the clock-face bell to about 75% of its previous size and made it red.

## 0.3.11 (2026-11-27)

- Increased HTTPS task stack space and enabled stack watchpoint reporting to investigate a crash during a TLS handshake. The first successful settings request logs the task’s minimum free stack.

## 0.3.10 (2026-11-27)

- Replaced the clock-face Alarm button with a tappable bell that shows whether the daily alarm is enabled.

## 0.3.9 (2026-11-27)

- Arranged the individual color pickers in one row matching the clock face.

## 0.3.8 (2026-11-27)

- Restore saved Wi-Fi in the background on startup. A failed first attempt no longer opens the setup form and suspends automatic retries. Log whether credentials are present without printing them.

## 0.3.7 (2026-11-27)

- Show saved dark and bright sensor references on the settings site to help diagnose automatic dimming.

## 0.3.6 (2026-11-27)

- Added the running OTA partition to the clock’s Info screen.

## 0.3.5 (2026-11-27)

- Show the calculated automatic backlight target separately from the applied level on the clock and website.

## 0.3.4 (2026-11-27)

- Replaced the Light button’s cycling behavior with a saved Auto toggle and a 0–100% brightness slider shared with web settings. Added touch wake at 0%.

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
5. For a stable release, update [the prebuilt firmware folder](firmware/prebuilt/README.md) with the current factory and OTA images and their SHA-256 checksums. Attach the same verified files to the GitHub release.
