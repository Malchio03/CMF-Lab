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

## What it shows, and what not

Checked on 2026-12-28: the package installs, the menu shows the icon, and pairing, music, a typed reply, the map, leaving the
app and connecting again work. The app used 4300 of the 8192 bytes of stack, the loader's functions included; the watch did
not restart.

It does not show how a real radio behaves, how fast or steady the picture is, what the battery says, or whether a real watch
survives the update of its firmware: the emulator has its own start-up code instead of the watch's. The companion's
`BleTransport` was not part of it either; the phone was `scripts/fake_phone.py` behind the SDK's bridge.
