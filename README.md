# LanShare Pro

Send files between your **PC and your phone over Wi-Fi**. No cables, no cloud, no app to install on the phone.

LanShare Pro is a small Windows desktop app written in **Rust**. It runs a tiny web server on your PC. You scan a QR code with your phone, and your phone's browser becomes the other end of the transfer. Files go straight from device to device over your local network and never touch the internet.

<!-- Add a screenshot: save it as docs/screenshot.png and uncomment the next line -->
<!-- ![LanShare Pro](docs/screenshot.png) -->

## Features

- **Phone to PC and PC to phone** in the same app. The phone only needs a browser.
- **QR code connect**. Scan it once and you are in.
- **Big files are fine**. Uploads and downloads are streamed to and from disk, so a 2 GB video does not fill your memory.
- **Drag and drop** files onto the desktop window, or use the file picker.
- **Select many files** on the phone, then download them as **one ZIP** or **separately**, or delete them.
- **Shared text**. Send a link or a note from PC to phone and back, with a one-tap copy button.
- **Connected devices**. See which phones are using your share and disconnect any of them.
- **Image thumbnails** and colour-coded file types.
- **Settings**. Four themes (Light, Dark, Midnight, Black), six accent colours, and a choice of shared folder.
- **Delete preview**. A confirmation window shows the file before it is removed.
- **Light on resources**. The app redraws only when something changes, so it sits at almost 0% CPU when idle.

## Download

Get the latest `lanshare.exe` from the **[Releases](../../releases)** page and double-click it. There is nothing to install.

> Windows may show a "Windows protected your PC" (SmartScreen) message because the app is not code-signed. Click **More info**, then **Run anyway**.

## How to use

1. Start `lanshare.exe` on your PC.
2. Click the **QR button** in the top bar.
3. Scan the code with your phone camera (the phone must be on the **same Wi-Fi**, or connected to the PC's hotspot).
4. Send and receive files in the phone browser.

The first time you run it, Windows Firewall asks for permission. Choose **Allow on private networks**, otherwise the phone cannot connect.

Shared files are stored in `C:\Users\<you>\LanShare` by default. You can change this folder in **Settings**.

## Build from source

You need [Rust](https://rustup.rs/) (stable) and Windows with the MSVC build tools.

```powershell
git clone https://github.com/YOUR-USERNAME/lanshare.git
cd lanshare
cargo build --release
.\target\release\lanshare.exe
```

The first build downloads and compiles all libraries, so it takes a few minutes. After that it is fast.

## Project structure

```
lanshare/
├── Cargo.toml          dependencies and release settings
├── build.rs            embeds the app icon into the exe
├── assets/             app icon
├── src/
│   ├── main.rs         desktop window (egui)
│   └── server.rs       file server (axum): upload, download, zip, text, devices
└── static/
    └── index.html      the page your phone opens (built into the exe)
```

## Built with

- [Rust](https://www.rust-lang.org/)
- [egui / eframe](https://github.com/emilk/egui) for the desktop window
- [axum](https://github.com/tokio-rs/axum) and [tokio](https://tokio.rs/) for the web server
- [qrcode](https://crates.io/crates/qrcode), [zip](https://crates.io/crates/zip), [rfd](https://crates.io/crates/rfd), [local-ip-address](https://crates.io/crates/local-ip-address)

## Security notes

- Anyone on the **same network** who knows your PC's address can open the page. Only use LanShare on networks you trust, such as your home Wi-Fi or your own hotspot.
- The connection is plain HTTP and is not encrypted.
- You can cut off a device at any time with **Disconnect** in the Connected devices card.
- A PIN option is planned (see the roadmap).

## Roadmap

- [ ] Folders and subfolders
- [ ] Optional PIN
- [ ] Live progress for phone uploads on the PC
- [ ] Tray icon and start with Windows
- [ ] Installer
- [ ] Stable address such as `lanshare.local`

## License

Released under the [MIT License](LICENSE).
