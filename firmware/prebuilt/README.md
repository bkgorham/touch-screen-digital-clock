# Prebuilt firmware

These **1.0.0** images are for the original Sunton ESP32-2432S028R with a single Micro-B USB port. You can install them without building the firmware from source.

| Use | File | Instructions |
| --- | --- | --- |
| Clean USB install or full reinstall | [touch-clock-1.0.0-factory.bin](touch-clock-1.0.0-factory.bin) | [Flash a factory image on macOS](../../docs/user-guide.md#flash-a-factory-image-on-macos). This erases saved settings. |
| Update a working clock over Wi-Fi | [touch-clock-1.0.0.bin](touch-clock-1.0.0.bin) | [Update firmware over Wi-Fi](../../docs/user-guide.md#update-firmware-over-wi-fi). This keeps saved settings. |

If you need to recover over USB and keep settings, follow the [settings-preserving USB procedure](../../docs/technical-reference.md#4-flash-over-usb-and-preserve-settings).

To verify the downloaded files, save both binaries and [SHA256SUMS.txt](SHA256SUMS.txt) in the same directory and run this from that directory on macOS.

```sh
shasum -a 256 -c SHA256SUMS.txt
```

The same files are available under **Assets** on the [GitHub release](https://github.com/bkgorham/touch-screen-digital-clock/releases/tag/v1.0.0).
