<div align="center">

<img src="assets/icon.png" alt="LanShare Pro logo" width="110">

# LanShare Pro

**Send files between your PC and your phone over Wi-Fi.**<br>
No cables. No cloud. No app to install on the phone.

<br>

[![Download](https://img.shields.io/github/v/release/naimkowshik/Lanshare?style=for-the-badge&label=Download&color=6366f1)](https://github.com/naimkowshik/Lanshare/releases/latest)
[![Platform](https://img.shields.io/badge/Windows-10%20%7C%2011-0078D4?style=for-the-badge&logo=windows&logoColor=white)](#-quick-start)
[![Rust](https://img.shields.io/badge/Made%20with-Rust-DEA584?style=for-the-badge&logo=rust&logoColor=white)](https://www.rust-lang.org/)
[![License](https://img.shields.io/github/license/naimkowshik/Lanshare?style=for-the-badge&color=22c55e)](LICENSE)

[Quick start](#-quick-start) · [Features](#-features) · [How it works](#-how-it-works) · [Build from source](#-build-from-source) · [Roadmap](#-roadmap)

<br>

<!-- Add a screenshot: save it as docs/screenshot.png, then delete this line and the closing line below
<img src="docs/screenshot.png" alt="LanShare Pro screenshot" width="860">
-->

</div>

---

## Why LanShare?

Moving a video from your phone to your PC usually means a cable, a cloud upload, or a chat app that squashes the quality. LanShare skips all of that. Your PC runs a tiny server, your phone opens a web page, and the files travel **straight over your own Wi-Fi** at full quality. Nothing is uploaded to the internet.

## ⚡ Quick start

| | Step |
|:-:|---|
| **1** | Download `lanshare.exe` from the [**Releases**](https://github.com/naimkowshik/Lanshare/releases/latest) page and double-click it. There is nothing to install. |
| **2** | Click the **QR button** in the top bar. |
| **3** | Scan the code with your phone camera. Both devices must be on the **same Wi-Fi** (or the phone connected to the PC's hotspot). |
| **4** | Send and receive files in the phone browser. Done. |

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

## ✨ Features

<table>
<tr>
<td width="50%" valign="top">

### 📲 Transfer
- Phone to PC and PC to phone in one app
- Scan a **QR code** to connect
- **Large files** are streamed, so a 2 GB video does not fill your memory
- **Drag and drop** on the desktop window
- Image thumbnails and colour-coded file types

</td>
<td width="50%" valign="top">

### 🗂️ Organise
- Tick **many files** on the phone, then download them as **one ZIP** or **separately**
- Bulk delete
- **Delete preview** window shows the file before it goes
- Choose your shared folder

</td>
</tr>
<tr>
<td width="50%" valign="top">

### 💬 Share text
- Send a link or note from PC to phone and back
- One-tap **copy** button on both sides
- Works even though the phone page runs on plain http

</td>
<td width="50%" valign="top">

### 🛡️ Control and style
- **Connected devices** list with a **Disconnect** button
- **4 themes:** Light, Dark, Midnight, Black
- **6 accent colours:** Indigo, Violet, Rose, Amber, Emerald, Sky
- Light on resources: the window only redraws when something changes

</td>
</tr>
</table>

## 🔌 How it works

```mermaid
flowchart LR
    A["📱 Phone<br/>browser"] <-- "Wi-Fi (local network only)" --> B["🖥️ LanShare Pro<br/>on your PC"]
    B --> C[("📁 Shared folder<br/>C:\\Users\\you\\LanShare")]
```

The desktop app is built with [egui](https://github.com/emilk/egui). Inside it runs a small [axum](https://github.com/tokio-rs/axum) web server on port `8080`. The page your phone opens is built into the exe, so there are no extra files to copy.

## 🛠️ Build from source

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
├── src/
│   ├── main.rs         desktop window (egui)
│   └── server.rs       file server (axum): upload, download, zip, text, devices
└── static/
    └── index.html      the page your phone opens (built into the exe)
```

</details>

## 🧰 Built with

![Rust](https://img.shields.io/badge/Rust-000000?style=flat-square&logo=rust&logoColor=white)
![egui](https://img.shields.io/badge/egui-6366f1?style=flat-square)
![axum](https://img.shields.io/badge/axum-0ea5e9?style=flat-square)
![tokio](https://img.shields.io/badge/tokio-10b981?style=flat-square)
![zip](https://img.shields.io/badge/zip-f59e0b?style=flat-square)
![qrcode](https://img.shields.io/badge/qrcode-8b5cf6?style=flat-square)

## 🔒 Security

> [!WARNING]
> There is **no password**. Anyone on the **same network** who knows your PC's address can open the page, and the connection is plain HTTP (not encrypted). Only use LanShare on networks you trust, such as your home Wi-Fi or your own hotspot.

You can cut off any device at any time with **Disconnect** in the *Connected devices* card.

## 🗺️ Roadmap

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

## 🤝 Contributing

Ideas and bug reports are welcome. Open an [issue](https://github.com/naimkowshik/Lanshare/issues) or send a pull request.

## 📄 License

Released under the [MIT License](LICENSE).

<div align="center">
<br>

**If LanShare saved you a cable, consider giving it a ⭐**

</div>
