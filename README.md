<p align="center">
  <img src="src/assets/reklaim-logo.svg" alt="ReKlaim" width="180" />
</p>

<h3 align="center">Minimalist, non-root Android desktop optimizer</h3>

<p align="center">
  Tauri v2 · Rust · React · Official SHA-256 Verified ADB · GPL-3.0
</p>

---

**ReKlaim** is an open-source native desktop application that connects to Android phones over **wired USB** or **Android 11+ Wireless Debugging**—without root—to remove OEM bloatware and ad services, clean verified storage hogs, audit sideloaded apps, and save reusable cleanup profiles.

---

## Features

- **Auto-Provisioned Official ADB:** Downloads Google's official `platform-tools` over HTTPS and verifies cryptographic SHA-256 & SDK manifest checksums automatically—no manual Android SDK setup needed.
- **Wired USB & Wireless Debugging (Android 11+):** Live USB hotplug detection, local Wi-Fi mDNS discovery (`_adb-tls-pairing` & `_adb-tls-connect`), 6-digit pairing, and wireless connection.
- **Simulated Demo Phones:** Built-in stateful mock device mode (`POCO X6 Pro`, `Galaxy A54`, `Moto G54`, `Redmi Note 12`, `Realme 12 Pro+`) to preview and test every workflow without plugging in hardware.
- **Zero-Scroll 6-Card Desktop Dashboard + Slide-In Detail Sheets:**
  1. **Connected Device Overview:** Semi-3D device cutout, connection transport, OEM skin detection (**HyperOS / MIUI**, **One UI**, **ColorOS / OxygenOS / Realme UI**, **Funtouch / OriginOS**, **Pixel / AOSP**), storage usage, free RAM, and battery telemetry.
  2. **Bloatware, Ads & One-Click Restore:** Community-editable OEM JSON package catalogs (`data/packages/`) across `Recommended`, `Advanced`, `Expert`, and locked `Unsafe` bootloop guardrails, live `pm list packages` matching, system-wide **Private DNS** (`dns.adguard-dns.com`), and **One-Click Restore** (`cmd package install-existing --user 0`).
  3. **Streaming Storage Cleaner & Lazy Device Gallery:** Streaming, cancellable `/storage/emulated/0/` scanner covering caches (`pm trim-caches`, `.thumbnails`, OEM logs), WhatsApp/Telegram media folders, leftover `.apk` installers, large files, duplicate candidates, and empty folders—paired with an infinite-scroll **Gallery** (`IntersectionObserver` + 3-concurrent ADB thumbnail queue + `Largest` / `Newest` / `Oldest` sorting) and explicit destructive deletion confirmation.
  4. **Persistent Cleanup Profiles & Undo History:** Quick presets (`Balanced clean`, `OEM ad-free`, `Low-RAM boost`), persistent saved profiles on disk, `.json` export/import with post-OS-update package diffing, and persistent session history with cross-restart package undo.
  5. **Offline Security Auditor & Opt-In APK SHA-256 Checks:** Offline `dumpsys package`, Accessibility, and Device Admin permission risk scoring for user and sideloaded apps, plus opt-in on-device `sha256sum` APK hashing and hash-only **MalwareBazaar** / **VirusTotal** lookups (never transmitting APK files).
  6. **One-Click Batch Execution:** Runs all queued tasks across the dashboard in a single guarded pass.

---

## Roadmap

- [x] **Phase 1:** Tauri v2 desktop foundation, custom macOS-inspired UI, SHA-256 ADB auto-provisioning, USB & Wireless Debugging, OEM telemetry, and demo devices
- [x] **Phase 2:** Expanded community JSON bloatware catalogs (`data/packages/`), live on-device package matching, safety tier filters, and one-click app restore (`cmd package install-existing`)
- [x] **Phase 3:** Full streaming `/storage/emulated/0` scanner with live progress, cancellation, messaging media caches, duplicates, empty folders, lazy multi-thousand gallery, and deletion confirmation
- [x] **Phase 4:** Persistent action history, cross-restart undo log, and post-OS-update `.json` profile diffing
- [x] **Phase 5:** Deep offline permission risk scoring (`dumpsys package`) and opt-in on-device `sha256sum` APK hash checks
- [x] **Phase 6:** LTO-stripped binary optimization, Windows installers (`.exe` NSIS / `.msi`), and automated GitHub Actions CI & multi-OS releases

---

## Preparing Your Android Phone (No Root)

### 1. Enable Developer Options
- **Xiaomi / POCO / Redmi (HyperOS & MIUI):** `Settings → About phone` → tap **OS version** (or **MIUI version**) **7 times**.
- **Samsung Galaxy (One UI):** `Settings → About phone → Software information` → tap **Build number** **7 times**. *(On One UI 6+, temporarily turn off `Security and privacy → Auto Blocker` if USB debugging is disabled.)*
- **Oppo / OnePlus / Realme:** `Settings → About device → Version` → tap **Version number** **7 times**.
- **Pixel / Motorola / Vivo / Generic Android:** `Settings → About phone` → tap **Build number** **7 times**.

*(Note: Huawei EMUI and HarmonyOS 2–4 are Android-based and compatible; HarmonyOS NEXT drops Android/ADB support.)*

### 2. Connect Over USB or Wi-Fi
- **Wired USB:** Open `Developer options`, enable **USB debugging** *(on Oppo/Realme, also enable **Disable permission monitoring**)*, plug in via USB, click **`+ connect a device → wired`** in ReKlaim, and tap **Allow** on your phone screen.
- **Wireless (Android 11+):** Ensure PC and phone share the same Wi-Fi network, open `Developer options → Wireless debugging`, tap **Pair device with pairing code**, and pair + connect inside **`+ connect a device → wireless`**.

---

## Building From Source

### Prerequisites
- **Node.js** 20+
- **Rust** 1.80+ (`rustup`)
- **Windows:** MinGW-w64 (`x86_64-pc-windows-gnu`) or Visual Studio C++ Build Tools + Edge WebView2

### Commands
```powershell
# Install frontend dependencies
npm.cmd install

# Launch native desktop app in live development mode
npm.cmd run tauri:dev

# Run Rust unit tests
cd src-tauri; cargo test; cd ..

# Compile standalone release executable (outputs src-tauri/target/release/reklaim.exe)
.\node_modules\.bin\tauri.cmd build --no-bundle

# Build standalone executable + Windows installers (NSIS .exe & WiX .msi under src-tauri/target/release/bundle/)
.\node_modules\.bin\tauri.cmd build
```

---

## Author & License

Created by **Azaria** — [refayasdta.github.io](https://refayasdta.github.io) · [@refayasdta](https://github.com/refayasdta)  
Licensed under the [GNU General Public License v3.0](LICENSE).
