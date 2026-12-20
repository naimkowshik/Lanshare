<div align="center">

<img src="docs/banner.svg" alt="LanShare Pro: send files between your PC and phone over Wi-Fi" width="100%">

<br>

<a href="https://github.com/naimkowshik/Lanshare/releases"><img src="docs/download.svg" alt="Download for Windows" width="320"></a>

<br>

[![Release](https://img.shields.io/github/v/release/naimkowshik/Lanshare?style=for-the-badge&color=6366f1&label=release)](https://github.com/naimkowshik/Lanshare/releases)
[![Downloads](https://img.shields.io/github/downloads/naimkowshik/Lanshare/total?style=for-the-badge&color=a855f7)](https://github.com/naimkowshik/Lanshare/releases)
[![Stars](https://img.shields.io/github/stars/naimkowshik/Lanshare?style=for-the-badge&logo=github&color=24292f)](https://github.com/naimkowshik/Lanshare/stargazers)
[![License](https://img.shields.io/github/license/naimkowshik/Lanshare?style=for-the-badge&color=22c55e)](LICENSE)

[Highlights](#highlights) &nbsp;·&nbsp; [Get started](#get-started) &nbsp;·&nbsp; [Features](#features) &nbsp;·&nbsp; [Build from source](#build-from-source) &nbsp;·&nbsp; [Roadmap](#roadmap)

</div>

<br>

## Highlights

<table>
<tr>
<td width="33%" valign="top" align="center">
<h3>⚡<br>Fast</h3>
Files go straight over your own Wi-Fi at full quality. Big videos are streamed, so a 2 GB file does not fill your memory.
</td>
<td width="33%" valign="top" align="center">
<h3>📲<br>Nothing to install</h3>
Your phone just opens a web page. Works with Android and iPhone, in any browser.
</td>
<td width="33%" valign="top" align="center">
<h3>🔒<br>Stays local</h3>
Nothing is uploaded to the internet. Your files never leave your network.
</td>
</tr>
</table>

<!-- Add real screenshots: save them in docs/ and show them here, for example:
<p align="center"><img src="docs/screenshot.png" alt="LanShare Pro" width="860"></p>
-->

## Get started

<table>
<tr>
<td width="25%" valign="top" align="center"><b>1. Download</b><br><br>Get <code>lanshare.exe</code> from the <a href="https://github.com/naimkowshik/Lanshare/releases">Releases page</a> and open it. No installer.</td>
<td width="25%" valign="top" align="center"><b>2. Show the code</b><br><br>Click the <b>QR button</b> in the top bar of the app.</td>
<td width="25%" valign="top" align="center"><b>3. Scan</b><br><br>Scan it with your phone camera. Both devices need the <b>same Wi-Fi</b>.</td>
<td width="25%" valign="top" align="center"><b>4. Share</b><br><br>Send and receive files in the phone browser. That is it.</td>
</tr>
</table>

<details>
<summary><b>Windows shows a warning when I open it</b></summary>
<br>

- **Firewall prompt:** the first launch asks for network access. Choose **Allow on private networks**, otherwise the phone cannot connect.
- **"Windows protected your PC" (SmartScreen):** the app is not code-signed yet. Click **More info**, then **Run anyway**.

</details>

<details>
<summary><b>I have no Wi-Fi router</b></summary>
<br>

Turn on your phone's **hotspot** and connect the PC to it, or turn on the Windows **Mobile hotspot** and connect the phone to the PC. LanShare works on any network both devices share.

</details>

## Features

| | |
|---|---|
| **QR connect** | Scan once and you are in. No typing addresses. |
| **Both directions** | Phone to PC and PC to phone, in one app. |
| **Drag and drop** | Drop files on the desktop window, or use the file picker. |
| **Multi-select** | Tick many files on the phone and download them as **one ZIP** or **separately**. Bulk delete too. |
| **Shared text** | Send a link or note between PC and phone, with a one-tap copy button. |
| **Connected devices** | See who is connected and press **Disconnect** to cut a device off. |
| **Previews** | Image thumbnails, colour-coded file types, and a preview window before you delete. |
| **Themes** | Light, Dark, Midnight and Black, with six accent colours. |
| **Your folder** | Choose where shared files are stored (default: `C:\Users\<you>\LanShare`). |
| **Light on resources** | The window only redraws when something changes. |

## How it works

```mermaid
flowchart LR
    A["📱 Phone browser"] <-- "Wi-Fi, local network only" --> B["🖥️ LanShare Pro"]
    B --> C[("📁 Shared folder")]
```

The desktop app is built with [egui](https://github.com/emilk/egui). Inside it runs a small [axum](https://github.com/tokio-rs/axum) web server on port `8080`. The page your phone opens is built into the exe, so there are no extra files to copy.

## Build from source

You need [Rust](https://rustup.rs/) (stable) and Windows with the MSVC build tools.

```powershell
git clone https://github.com/naimkowshik/Lanshare.git
cd Lanshare
cargo build --release
.\target\release\lanshare.exe
```

The first build downloads and compiles all libraries, so it takes a few minutes. Later builds are much faster.

<details>
<summary><b>Project structure</b></summary>
<br>

```
Lanshare/
├── Cargo.toml          dependencies and release settings
├── build.rs            embeds the app icon into the exe
├── assets/             app icon
├── docs/               README images
├── src/
│   ├── main.rs         desktop window (egui)
│   └── server.rs       file server (axum): upload, download, zip, text, devices
└── static/
    └── index.html      the page your phone opens (built into the exe)
```

</details>

![Rust](https://img.shields.io/badge/Rust-000000?style=flat-square&logo=rust&logoColor=white)
![egui](https://img.shields.io/badge/egui-6366f1?style=flat-square)
![axum](https://img.shields.io/badge/axum-0ea5e9?style=flat-square)
![tokio](https://img.shields.io/badge/tokio-10b981?style=flat-square)
![zip](https://img.shields.io/badge/zip-f59e0b?style=flat-square)
![qrcode](https://img.shields.io/badge/qrcode-8b5cf6?style=flat-square)

## Security

> [!WARNING]
> There is **no password**. Anyone on the **same network** who knows your PC's address can open the page, and the connection is plain HTTP (not encrypted). Only use LanShare on networks you trust, such as your home Wi-Fi or your own hotspot.

You can cut off any device at any time with **Disconnect** in the *Connected devices* card.

## Roadmap

- [x] QR connect, upload, download, large files
- [x] Multi-select with ZIP or separate download
- [x] Shared text
- [x] Connected devices and disconnect
- [x] Themes and settings
- [ ] Folders and subfolders
- [ ] Optional PIN
- [ ] Live progress for phone uploads on the PC
- [ ] Tray icon and start with Windows
- [ ] Installer
- [ ] Stable address such as `lanshare.local`

## Contributing

Ideas and bug reports are welcome. Open an [issue](https://github.com/naimkowshik/Lanshare/issues) or send a pull request.

## License

Released under the [MIT License](LICENSE).

<div align="center">
<br>

**If LanShare saved you a cable, consider giving it a ⭐**

<a href="https://github.com/naimkowshik/Lanshare/releases"><img src="docs/download.svg" alt="Download for Windows" width="260"></a>

</div>
