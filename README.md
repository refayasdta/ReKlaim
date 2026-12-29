<p align="center">
  <img src="src/assets/reklaim-logo.svg" alt="ReKlaim" width="180" />
</p>

<h3 align="center">Minimalist, non-root Android desktop optimizer</h3>

<p align="center">
  <code>v1.0.0</code> · Windows, macOS & Linux · Official Google ADB · GPL-3.0
</p>

---

**ReKlaim** is a free, open-source desktop app that cleans up your Android phone from your computer over a standard USB cable or home Wi-Fi.

It turns off pre-installed manufacturer junk apps ("bloatware"), blocks ads across apps, clears wasted storage space, and checks for risky apps installed outside official stores—**without rooting your phone, voiding your warranty, or erasing your personal data**.

---

## Is It Safe?

- **Your personal data stays untouched:** Removing bloatware or trimming app caches does not touch your photos, contacts, chats, or logins. Personal files are never deleted unless you explicitly check them inside **Storage & cleaner** and confirm the file list first.
- **Every removed app can be restored in one click:** ReKlaim does not modify your phone's factory system partition. Removing a pre-installed app simply disables and hides it for your user account, so you can restore it anytime from ReKlaim's **Restore** tab (or with a normal factory reset).
- **Essential phone components are locked:** Critical services your phone needs to boot, make calls, manage permissions, and run Google Play are marked with a padlock (`unsafe`) and cannot be removed.

---

## Step-by-Step User Guide

You do not need any programming or command-line knowledge to use ReKlaim. The whole setup takes about three minutes.

### Step 1 — Install ReKlaim on Your Computer

1. Open the [**Releases**](https://github.com/refayasdta/ReKlaim/releases) page on GitHub and download the installer for your computer:
   - **Windows:** Download `ReKlaim_1.0.0_x64-setup.exe` (or `.msi`) and double-click it.  
     *(Note: Because ReKlaim is independent free open-source software, Windows SmartScreen may show "Windows protected your PC". Click **More info → Run anyway**.)*
   - **macOS:** Download the `.dmg` (`aarch64` for Apple Silicon M1/M2/M3/M4 Macs, `x64` for Intel Macs) and drag **ReKlaim** into **Applications**.
   - **Linux:** Download the `.AppImage`, `.deb`, or `.rpm` package.
2. Launch **ReKlaim**, click **`let's start`**, and click **`+ connect a device`**.
3. At the top of the connection window, click **`install`** next to **Official ADB bridge** (one-time download). ReKlaim fetches Google's official Android connection tool directly from Google and verifies its security checksum automatically.

> **Want to explore first without plugging in a phone?**  
> Flip on **`demo phones`** at the bottom of the connection window and click **`connect`** on any simulated phone to try every feature safely. Remember to turn **`demo phones`** back off when you connect your real phone.

---

### Step 2 — Allow Your Phone to Talk to Your Computer

By default, Android hides the switch that lets a computer optimize your phone inside a menu called **Developer options**. Here is how to unlock it on your phone:

#### A. Unlock Developer Options (One-Time Setup)
- **Xiaomi / POCO / Redmi (HyperOS & MIUI):** Open `Settings → About phone` and tap **OS version** (or **MIUI version**) **7 times rapidly** until you see *"You are now a developer!"*.
- **Samsung Galaxy (One UI):** Open `Settings → About phone → Software information` and tap **Build number** **7 times**.  
  *(Important on Samsung One UI 6+: Go to `Settings → Security and privacy → Auto Blocker` and turn **Auto Blocker** temporarily OFF, otherwise USB debugging will be greyed out.)*
- **Oppo / OnePlus / Realme (ColorOS, OxygenOS & Realme UI):** Open `Settings → About device → Version` and tap **Version number** **7 times**.
- **Google Pixel / Motorola / Vivo / Nothing / Asus / Sony:** Open `Settings → About phone` and tap **Build number** **7 times**.

*(Enter your phone's lock-screen PIN if Android asks to confirm.)*

#### B. Connect With a USB Cable (Easiest)
1. On your phone, open **Developer options**:
   - On Xiaomi/POCO/Redmi, Oppo, and Realme: `Settings → Additional settings → Developer options`
   - On Samsung, Pixel, Motorola, and Vivo: `Settings → System → Developer options` (or right at the very bottom of `Settings`)
2. Turn **USB debugging** **ON** and tap **OK** on the confirmation prompt.
   - *Xiaomi / POCO / Redmi tip:* If you also see **USB debugging (Security settings)** slightly below it, turn that **ON** as well.
   - *Oppo / Realme / OnePlus tip:* Scroll near the very bottom of `Developer options` and turn **Disable permission monitoring** **ON** (without this, ColorOS/Realme UI blocks computers from removing bloatware).
3. Keep your phone unlocked and plug it into your computer with a USB data cable.
4. Look at your phone screen: a popup titled **"Allow USB debugging?"** will appear. Check **"Always allow from this computer"** and tap **Allow**.
5. Back in ReKlaim's **`wired`** tab, your phone will appear in the list—click **`connect`**.

#### C. Or Connect Over Wi-Fi (No Cable Needed — Android 11+)
1. Make sure your phone and computer are connected to the **same Wi-Fi network**.
2. On your phone, open `Developer options` and tap the words **Wireless debugging** (tap the text itself to open its sub-menu), then switch it **ON**.
3. Tap **Pair device with pairing code**. Keep this small popup open on your phone—it shows a **Wi-Fi pairing code** (6 digits) and an **IP address & Port** (for example, `192.168.1.48:37829`).
4. In ReKlaim, switch to the **`wireless`** tab:
   - Click the auto-detected **`pair · ...`** button (or type the pairing IP:Port from the popup), type the **6-digit code**, and click **`pair`**.
5. Once paired, look at the main **Wireless debugging** screen on your phone for its main **IP address & Port** (note that the port number after `:` is different from the pairing port). Click the **`connect · ...`** button (or type that IP:Port) and click **`connect`**.

---

### Step 3 — Clean & Optimize Your Phone

Once connected, ReKlaim opens a single-screen dashboard with six cards. You can toggle quick options straight from the dashboard, or **click anywhere on a card** to slide open its full detail view (click anywhere outside the open panel or press `Esc` to close it).

Nothing changes on your phone until you click the round **`execute`** button in the top-right card.

#### 1. Pick a Quick Preset (`Cleanup profiles` card)
If you want a fast, sensible starting point without choosing apps individually, click one of the three preset bars:
- **Balanced clean *(Recommended)*:** Queues safe manufacturer ad/tracking bloatware, turns on system-wide ad blocking, and cleans temporary caches.
- **OEM ad-free:** Only removes ad/tracking services and enables Private DNS ad blocking, leaving all files and caches alone.
- **Low-RAM boost:** Removes additional background bloatware and messenger caches to free memory on older or budget phones.

#### 2. Remove Bloatware & Block In-App Ads (`Bloatware & ads` card)
Click anywhere on **Bloatware & ads** to see every known bloatware package found on your phone:
- **Private DNS ad-guard (`dns.adguard-dns.com`):** Blocks ads and trackers system-wide using Android's built-in Private DNS feature—zero background battery drain and no extra VPN app needed.
- **Safety tiers:**
  - **`recommended`** *(green)* — Safe for everyone to remove (ad engines, background analytics, promotional app installers).
  - **`advanced`** *(amber)* — Pre-loaded apps some people use and others don't (such as Mi Browser, Samsung Internet, Android Auto, or YouTube Music). Check these only if you don't use them.
  - **`expert`** *(red)* — Deeper manufacturer services (like Xiaomi Cloud sync or Samsung Galaxy Store). Leave these unchecked unless you are sure you don't need them.
  - **`unsafe`** *(padlocked)* — Core system packages locked by ReKlaim so you can never break your phone.
- **Restoring an app later:** Switch to the **`restore`** tab inside **Bloatware & ads** and click **`restore`** next to any removed app to bring it back immediately.

#### 3. Reclaim Space & Browse Big Videos/Photos (`Storage & cleaner` card)
Click anywhere on **Storage & cleaner** to inspect what is eating up your storage:
- **Safe caches, APKs & empty folders:** Items without a warning tag (temporary app caches, regenerate-able `.thumbnails`, leftover `.apk` installer downloads, and empty folders) are safe to clean without losing personal data.
- **Items tagged `review`:** Large downloads, duplicate copies, and WhatsApp/Telegram media folders are left unchecked by default so you can double-check their folder path first.
- **`gallery` tab:** Shows your phone's photos and videos sorted **`largest`** first so multi-gigabyte 4K videos appear right at the top. Click the **eye icon** on any tile to preview it larger before marking it for deletion.

#### 4. Run Your Cleanup (`Queued tasks` & `execute`)
- Look at the **Queued tasks** card in the top-right corner to review what is selected, then click the round **`execute`** button.
- If any files, folders, or gallery photos/videos are selected for deletion, ReKlaim shows a confirmation dialog listing every file and the exact size before permanently deleting anything.

#### 5. Undo Past Runs & Re-Clean After System Updates (`Cleanup profiles` card)
Click anywhere on **Cleanup profiles** to open your saved profiles and history:
- **`saved` & `os-update diff`:** Save your current selection to disk (or export it to a `.json` file). Major phone updates (like HyperOS or One UI upgrades) often reinstall bloatware you removed months ago—open your saved profile and click **`diff`** (or import your `.json` file) to highlight and queue *only* the bloatware apps that came back.
- **`history`:** View past cleanup runs—even after closing and reopening ReKlaim—and click **`undo`** on individual apps or an entire session to restore removed apps.

#### 6. Check for Risky Sideloaded Apps (`Security auditor` card)
Click anywhere on **Security auditor** to inspect apps installed from outside official app stores (such as `.apk` files installed from Telegram, WhatsApp, or a web browser):
- Flags dangerous permission combinations like screen-reading **Accessibility** control, **Device Admin**, screen **Overlays**, **SMS / OTP** access, or silent APK installation.
- Click **`hash apk`** to calculate an app's SHA-256 fingerprint directly on your phone, then click **`check hash`** to check that fingerprint against **MalwareBazaar** or **VirusTotal** *(only the 64-character hash code is sent—your files never leave your phone)*.
- Click **`remove`** on any suspicious app to queue it for removal on your next **`execute`** run.

#### 7. Disconnect When Finished
Click **`disconnect`** in the top-right corner and unplug your phone. All your bloatware removals, reclaimed storage, and ad-blocking stay active on your phone—you do not need to keep ReKlaim running. *(If you like, you can also switch **USB debugging** back off in your phone's Developer options until next time.)*

---

## Troubleshooting

- **My phone is plugged in via USB, why doesn't it show up?**
  - Many cheap cables are power-only and have no data wires inside. Try the original cable that came with your phone.
  - Swipe down your phone's notification shade, tap the **Charging this device via USB** notification, and switch USB mode to **File Transfer / Android Auto (MTP)**—this often triggers the *"Allow USB debugging?"* popup.
  - On Samsung One UI 6+, check that `Settings → Security and privacy → Auto Blocker` is turned off while using USB debugging.
- **Removing bloatware says "skipped" or fails on Oppo, Realme, or OnePlus:**
  - Open `Developer options` on your phone, scroll almost all the way to the bottom, and turn **Disable permission monitoring** **ON**.
- **Removing bloatware fails on Xiaomi, POCO, or Redmi:**
  - Open `Developer options` and turn on **USB debugging (Security settings)** (requires a SIM card and Xiaomi account sign-in on some ROMs).
- **A café/airport Wi-Fi login portal won't open after enabling Private DNS:**
  - Some public Wi-Fi captive portals block encrypted DNS until you sign in. On your phone, open `Settings` and search for **Private DNS**—switch it temporarily to **Automatic** to sign into the hotel/airport Wi-Fi, or back to `dns.adguard-dns.com` afterward.

---

## Building From Source (For Developers)

### Prerequisites
- **Node.js** 20+
- **Rust** 1.80+ (`rustup`)
- **Windows:** MinGW-w64 (`x86_64-pc-windows-gnu`) or Visual Studio C++ Build Tools + Edge WebView2
- **Linux (Ubuntu/Debian):** `libwebkit2gtk-4.1-dev`, `libappindicator3-dev`, `librsvg2-dev`, `patchelf`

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

# Build standalone executable + native OS installers (src-tauri/target/release/bundle/)
.\node_modules\.bin\tauri.cmd build
```

---

## Author & License

Created by **Azaria** — [refayasdta.github.io](https://refayasdta.github.io) · [@refayasdta](https://github.com/refayasdta)  
Licensed under the [GNU General Public License v3.0](LICENSE).
