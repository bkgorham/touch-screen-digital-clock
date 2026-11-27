# Rust clock setup and use

This guide applies to the Rust preview on the `rust-port` branch. For the tagged ESPHome firmware, see the [ESPHome end-user guide](user-guide.md).

## Set up Wi-Fi on the clock

1. Power on the clock after installing the Rust firmware. The **Wi-Fi setup** screen opens when the clock has no saved network.
2. Tap **Network** and enter the exact name of your 2.4 GHz network. Tap **Password** and enter its password. The keyboard switch cycles lowercase, uppercase, and symbols. Password characters appear as asterisks. Leave the password field empty for an open network.
3. Tap **Connect** and wait for the attempt to finish. If it fails, correct the details and try again. You can also choose **Skip** and return to setup later by tapping **Wi-Fi** on the clock.
4. After connecting, the clock saves the network and returns to the time and date screen. **Waiting for network time** appears until the first time sync.

On later starts, the clock tries the saved network automatically. If the connection fails, the setup screen opens with the saved network name. The clock defaults to 65% backlight and 12-hour time on its first run. Brightness and time format changes are remembered. The preview defaults to US Eastern time.

## Change or forget Wi-Fi

Tap **Wi-Fi** on the clock and enter the new network details. The saved network is replaced when the new connection succeeds. To clear the saved network and return to first-boot Wi-Fi setup, tap **Forget Wi-Fi** and confirm. Brightness, time format, and alarm settings are retained. If the network goes away after time has synchronized, the clock keeps time while powered and tries to reconnect.

The keyboard accepts printable ASCII. It supports open networks and compatible WPA personal networks using a password of 8–63 characters.

## Use the clock and alarm

- Tap **Light** to cycle through 15%, 65%, and 100%, or tap **24h** or **12h** to change the time format.
- Tap **Alarm** to edit the alarm time, enable the daily alarm, enable the optional speaker, or test the alarm. The alarm starts at 07:00 with the alarm and speaker disabled.
- Tap anywhere while the alarm banner is visible to stop it. The alert also stops after 30 seconds. For speaker installation, see the [speaker wiring](technical-reference.md#speaker).

This preview puts the controls on the clock and uses USB for firmware updates. A cold restart requires another network time sync.
