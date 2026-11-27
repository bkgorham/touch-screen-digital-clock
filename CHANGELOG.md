# Changelog

## Unreleased

## 0.1.0 (2026-11-27)

- Ported the standalone Wi-Fi clock to the ESP32-2432S028R LCD and resistive touchscreen.
- Added landscape time and date, touch brightness and time-format controls, and a daily visual alarm with optional sound through the onboard amplifier.
- Added the end-user guide, technical reference, and manufacturer datasheet.
- Compiled successfully with ESPHome 2026.10.2. Physical board validation is pending.

## Versioning and release process

The application version is `esphome.project.version` in [clock.yaml](firmware/standalone/clock.yaml). ESPHome's own version identifies the build tool and is tracked separately in the [build instructions](docs/technical-reference.md#build-and-flash).

1. Add user-visible changes and technical changes that affect installation, hardware, or compatibility under **Unreleased** as they land. Update the relevant guide in the same change.
2. For a firmware release, bump the application version. Use a patch for fixes, a minor version for new features, and the next major version for breaking changes after 1.0. Before 1.0, document breaking changes in the next minor version.
3. Move the unreleased entries into a dated heading for the new version. Record the verification performed and any remaining hardware checks.
4. Validate and compile the exact release configuration. Commit the version and changelog together, then tag that commit `vMAJOR.MINOR.PATCH`. Keep documentation-only changes under **Unreleased** when they follow an existing release.
