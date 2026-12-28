<p align="center">
  <img src="src/assets/reklaim-logo.svg" alt="ReKlaim" width="180" />
</p>

<h3 align="center">Minimalist, non-root Android desktop optimizer</h3>

<p align="center">
  Early build (<code>v0.1.0</code>) · Tauri v2 · Rust · React · Official ADB
</p>

---

**ReKlaim** is an open-source native desktop application that connects to Android phones over **wired USB** or **Android 11+ Wireless Debugging**—without root—to remove OEM bloatware and ad services, clean verified storage hogs, audit sideloaded apps, and save reusable cleanup profiles.

> **Project Status — Early Development (`v0.1.0`):**  
> Phase 1 (auto-provisioned official ADB engine, USB & mDNS Wireless Debugging connection flow, OEM telemetry detection, simulated demo-phone mode, and the complete 6-card desktop UI) is live. Expanded OEM package catalogs, one-click system app restore, full streaming `/sdcard` scans, and release installers are in active development (see [Roadmap](#roadmap)).

---

## What Works Today (`v0.1.0`)

- **Auto-Provisioned Official ADB:** Downloads Google's official `platform-tools` over HTTPS and verifies cryptographic SHA-256 / SDK manifest checksums automatically—no manual Android SDK setup needed.
- **Wired USB & Wireless Debugging (Android 11+):** Live USB hotplug detection, local Wi-Fi mDNS discovery (`_adb-tls-pairing` & `_adb-tls-connect`), 6-digit pairing, and wireless connection.
- **Simulated Demo Phones:** Built-in mock device mode (`POCO X6 Pro`, `Galaxy A54`, `Moto G54`, `Redmi Note 12`, `Realme 12 Pro+`) to preview and test the full dashboard without plugging in hardware.
- **6-Card Desktop Dashboard:**
  1. **Phone Overview:** Semi-3D device preview, connection type, OEM skin detection (**HyperOS / MIUI**, **One UI**, **ColorOS / OxygenOS / Realme UI**, **Funtouch / OriginOS**, **Pixel / AOSP**), storage usage, free RAM, and battery level.
  2. **Bloatware & Ads:** Starter OEM ad/telemetry removal presets (`pm uninstall -k --user 0`) + system-wide **Private DNS** (`dns.adguard-dns.com`) toggle.
  3. **Storage, Cleaner & Device Gallery:** Clickable card that slides open a full verification checklist separating safe caches (`pm trim-caches`, `.thumbnails`, debug logs, leftover `.apk` installers) from large files, plus a **Gallery** tab with on-demand photo/video thumbnail previews, lightbox zoom, and selection for deletion.
  4. **Cleanup Profiles:** Quick presets (`balanced`, `ad-free`, `low-RAM`) plus `.json` profile export and import.
  5. **Security Auditor:** Offline user-app scan highlighting non-store sideloaded packages.
  6. **One-Click Batch Execution:** Runs all checked tasks across the dashboard in a single pass with bootloop and path-safety guardrails.

---

## Roadmap

- [x] **Phase 1:** Tauri v2 desktop foundation, custom macOS-inspired UI, SHA-256 ADB auto-provisioning, USB & Wireless Debugging, OEM telemetry, and demo devices
- [ ] **Phase 2:** Expanded community JSON bloatware catalogs (`data/packages/`), live on-device package matching, safety tier filters, and one-click app restore (`cmd package install-existing`)
- [ ] **Phase 3:** Full streaming `/storage/emulated/0` scanner with live progress, cancellation, messaging media caches, duplicates, and empty folders
- [ ] **Phase 4:** Persistent action history, local undo log, and post-OS-update `.json` profile diffing
- [ ] **Phase 5:** Deep offline permission risk scoring (`dumpsys package`) and opt-in on-device `sha256sum` APK hash checks
- [ ] **Phase 6:** Cross-platform installers (`.exe` / `.msi`, `.dmg`, `.AppImage`) and automated GitHub Actions releases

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

# Compile standalone release executable (outputs src-tauri/target/release/reklaim.exe)
.\node_modules\.bin\tauri.cmd build --no-bundle
```

---

## Author & License

Created by **Azaria** — [refayasdta.github.io](https://refayasdta.github.io) · [@refayasdta](https://github.com/refayasdta)  
Licensed under the [GNU General Public License v3.0](LICENSE).
