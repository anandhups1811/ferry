# Ferry

Browse your Android phone from a Mac and copy files or whole folders in either direction over USB. Ferry uses the Media Transfer Protocol (MTP). You don’t need USB debugging, an Android app, a cloud account or Wi-Fi.

**[Download Ferry 1.0 for Mac](https://github.com/anandhups1811/ferry/releases/download/v1.0.0/Ferry-1.0-arm64.dmg)** · [All releases](https://github.com/anandhups1811/ferry/releases) · [Report an issue](https://github.com/anandhups1811/ferry/issues/new) · [MIT](LICENSE)

## Compatibility

The Ferry 1.0 download requires **macOS Sonoma 14.0 or later** on a **Mac with Apple silicon (M1 or newer)**. The DMG does not support Intel Macs.

To check your chip and macOS version, open the Apple menu and choose **About This Mac**.

Your Android phone must support **File transfer (MTP)** over USB. A minimum Android version has yet to be verified.

## Install

1. Download **Ferry-1.0-arm64.dmg** from the [release page](https://github.com/anandhups1811/ferry/releases/tag/v1.0.0).
2. Open the disk image, drag **Ferry** into **Applications**, then eject the disk image.
3. Launch Ferry and connect your unlocked phone using a USB cable that supports data. In the phone’s USB notification, choose **File transfer** or **File transfer / Android Auto**. Approve any file-access prompts.

The disk image includes the USB libraries. The app is ad-hoc signed and has not been notarized by Apple. macOS may block the downloaded build. You can also [build from source](#build-from-source).

> **Testing status** — The first release passed seven simulated-device tests and a separate native bridge test. Hardware transfers with a physical Android phone are still unverified. Try a small copy first and keep your originals.

![Ferry's file browser showing folders, storage space, and transfer controls](docs/browser.png)

*The screenshot uses simulated device data.*

## Browse and copy

| Goal | How |
| --- | --- |
| Browse storage | Pick internal storage or an SD card. Double-click a folder to enter it. Use the up arrow or path to go back. |
| Find a file | Use **Search this folder** (⌘F). Click a column heading to sort. |
| Preview | Double-click a file or select one and press Space. Quick Look first downloads a temporary copy, so large files require free space on your Mac. |
| Copy to your Mac | Select files and folders with checkboxes, Shift-click or Command-click, then click **Save to Mac** (⌘S) and choose a destination. |
| Copy to Android | Open the destination on the phone and click **Send to phone** (⌘U). Use the folder-plus button to create a folder. |
| Check progress | Open **Transfers** (⌘2) to see the current session. Return to **Files** with ⌘1. |
| Disconnect | Wait for transfers to finish, then click the eject button beside the device name. |

### What happens to your files

- Ferry only copies files. It keeps existing items and numbers duplicates, for example `notes (2).txt`. A folder that shares a name with an existing folder gets its own separate copy.
- Downloads go into temporary files. Ferry checks the received byte count before saving each file at its final path. Uploads rely on the phone’s MTP status. Ferry does not compare content hashes or resume interrupted transfers.
- Cancelling leaves completed copies in place. A phone may retain a partial upload. Check the destination before trying again.
- Folder copies include hidden children. The hidden-item preference only affects the browser. Mac uploads skip Finder’s `.DS_Store` inside folders and reject symbolic links and special files.
- Transfer history lasts for the current session. Clearing the list leaves your files alone. Temporary previews are cleaned up on normal exit.

## If your phone doesn’t appear

Unlock the phone, confirm the USB mode and click **Scan for devices**. Try a different data cable or port, connect without a USB hub, and quit any other transfer app using the phone. Connect one MTP device at a time. Ferry can only see storage that Android exposes over MTP. Some folders may be restricted or read-only.

<details>
<summary>Show the connection screen</summary>

![Connection steps in Ferry](docs/connect.png)

</details>

For a diagnostic scan, quit Ferry first and run the following command in Terminal. It prints the connection result and available storage as JSON.

```sh
/Applications/Ferry.app/Contents/MacOS/Ferry --probe
```

To report a problem, [open an issue](https://github.com/anandhups1811/ferry/issues/new) with your Mac model, macOS version, phone model, Android version and the steps that triggered it. Remove personal filenames, account names and device identifiers from any logs or screenshots.

## Build from source

Use a Mac with Xcode Command Line Tools and Homebrew. From the project root, install any missing dependencies and build the app.

```sh
brew install rust libmtp libusb
./scripts/package.sh
open dist/Ferry.app
```

The script runs the Rust tests, compiles the release binary, bundles both libraries and verifies the ad-hoc signature. It will not replace an existing bundle. You can pass another output directory as the script’s first argument.

For development, run `cargo run --locked`. Run `cargo test --locked` for the simulated-device tests and `./scripts/test-bridge.sh` to check the Rust-to-C callbacks and file descriptors in an isolated build. The latter uses simulated USB operations and the real libmtp data structures.

### Make the installer

After building the app, run these commands in the same directory.

```sh
python3 -m venv .venv
.venv/bin/python -m pip install -r scripts/dmg-requirements.txt
.venv/bin/python scripts/dmg.py dist/Ferry.app
```

The script renders the installer background, packages the app with an Applications shortcut and checks the resulting disk image.

### Native dependencies

The published build uses Rust 1.101.0 and Apple silicon Sonoma builds of libmtp 1.1.23 and libusb 1.0.30. Other Homebrew builds may target newer macOS versions. To link local or modified copies, set `MTP_PREFIX` and `USB_PREFIX` to their respective installation prefixes and use a fresh `CARGO_TARGET_DIR`. The build expects `include/libmtp.h`, `lib/libmtp.9.dylib` and `lib/libusb-1.0.0.dylib` under the relevant prefixes.

## Project layout

- [Rust source](src) contains the worker, navigation state, MTP interface, copy logic and tests.
- [Native code](native) connects to libmtp, hosts WebKit in an AppKit window, handles USB notifications and presents file pickers and Quick Look.
- [Interface](ui) contains the embedded HTML, CSS, JavaScript and artwork.
- [Build scripts](scripts) package the app, create the DMG and run the native bridge test.

## License

Ferry’s original code and artwork are available under the [MIT License](LICENSE). Third-party components retain their own licenses. libmtp and libusb are dynamically linked under LGPL 2.1 or later. See [notices and credits](licenses) and [the upstream source archives and build recipes](third-party).
