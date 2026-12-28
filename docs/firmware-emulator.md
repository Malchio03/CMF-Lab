# Trying the package on the emulated firmware

The simulator runs the app as a program of the computer. This runs the package itself: the watch's stock firmware 1.0.0.73
with the SDK's stub, its loader, and the app as compiled for the watch, in QEMU. Bluetooth is virtual (Netsim). It takes about
two minutes. No watch is involved, and nothing of this may be committed: the firmware belongs to its vendor, and
`cmf-watch-utils` is AGPL-3.0 and only used as a tool.

## Once

Needs macOS on Apple silicon, the Android emulator (for `netsimd`), and `brew install uv gdb dtc glib pixman`. In a folder
outside the repository, here `~/cmf-emulator`:

1. `cmf-watch-sdk`: a clone of github.com/fmctools/cmf-watch-sdk at the commit of `watch/Cargo.toml`.
2. `cmf-watch-utils`: github.com/fmctools/cmf-watch-utils at the tag `emulator-v0.1.0-preview.10`. From the release of the
   same name, unpack `cmf-emulator-macos-arm64.tar.gz` and `cmf-emulator-wp2-rom.tar.gz` into its `runtime/`, after
   comparing them with `SHA256SUMS`.
3. The stock firmware `JX402_V1.0.0.73.bin` (57 MB, Git LFS) in `dumps/binaries/firmware/`. Its SHA-256 is in the LFS pointer.
4. `llvm-objcopy` and `llvm-nm` on the `PATH`; links to `rust-objcopy` and Xcode's `llvm-nm` do.
5. In `cmf-watch-sdk`: `uv sync --locked`, then `scripts/build-fw`, then `cmf-watch-utils emu prepare-fixtures` as in the
   "First boot" page of cmf-watch-utils, with `--gdb gdb`.

## Each time

```bash
scripts/package
cd ~/cmf-emulator/cmf-watch-sdk
export CMF_WATCH_UTILS=~/cmf-emulator/cmf-watch-utils WP2_QEMU=~/cmf-emulator/cmf-watch-utils/runtime/qemu-system-arm WP2_E2E=1
uv run --locked --with cryptography python ~/Desktop/CMF-Lab/scripts/e2e-firmware ~/cmf-emulator
```

## With the Android companion

The companion's own Bluetooth code runs too, if both emulators share a radio. Stop the Android emulator first, then:

```bash
~/Library/Android/sdk/emulator/emulator -avd <name> -read-only -netsim-args "--hci-port 17310 --no-shutdown"
(cd phone && ./gradlew :app:assembleDebug :app:assembleDebugAndroidTest)
```

and add `--android 17310` to the command above. This `netsimd` does not end with the emulator: stop it by its process id. The
script only talks to emulators (`adb -e`), also when a phone is connected.

It pairs, plays music while a second GATT client is on the same link, answers messages, lets the second client leave, turns
Bluetooth off and on, and restarts the watch without a goodbye.

## Updating the firmware, and going back

Tried on 2026-12-28 with the watch's own update code: it downloaded the images over virtual Bluetooth, checked them and restarted.
The step that then writes the program is the emulator's model, not the watch's bootloader.

| | Result |
|---|---|
| Stock 1.0.0.73 to the SDK's firmware | Accepted, about 75 s for 1.6 MB. `scripts/e2e-firmware` passes on it (`WP2_NOR=<nor.bin>`) |
| The phone disappears at 75 % | The watch restarts by itself and runs the stock firmware as before |
| It disappears at 50 %, then a second try | The watch asks only for the rest and accepts the image |
| Back from the SDK's firmware to stock | Accepted, although its version is not newer. The program is the vendor's, byte for byte; it starts |

The same was done with the SDK's published firmware `stub-v32` and the loader `loader-2026-12-24-5300555`, built from their
source: the update from stock is accepted, and `scripts/e2e-firmware` passes with the fake phone and with the companion. On a
stock watch, without the SDK's firmware, the companion stops with `UNSUPPORTED`, leaves the link, and the watch keeps running
(`--stock` after the port).

`stub-v19` with the loader of the same day passed as well, on 2026-12-28, together with the update back to stock. The measure of the
stack needs the addresses of the loader that is installed, so build that one too.

In the full images only `TEMP.bin` (the program) differs from the vendor's file. The vendor's file, unpacked and packed again
with the SDK's functions, is identical to the original.

The emulator only takes images without the resources (`wp2apps ota-image --temp-only`), and the watch then asks for the 24 bytes
of a GPS trailer: append 24 zeros, or the transfer hangs at the start. Not tried: the full images, going back with the loader and
apps still stored, a power cut while the program is written.

## What it shows, and what not

Checked on 2026-12-28: the package installs, the menu shows the icon, and pairing, music, a typed reply, the map, leaving the
app and connecting again work, both with the fake phone and, but for the map, with the companion over virtual Bluetooth. The app used 4300 of the 8192 bytes of stack, the loader's functions included; the watch did
not restart.

It does not show how a real radio behaves, whether Android lists the real watch among the paired devices (the test finds it by
scanning, which the companion does not do), how it goes next to the real Nothing X, how fast or steady the picture is, what the battery says, or whether a real watch
survives the update of its firmware: the emulator has its own start-up code instead of the watch's.
