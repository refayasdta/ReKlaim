import { invoke } from "@tauri-apps/api/core";
import { listen, UnlistenFn } from "@tauri-apps/api/event";
import type {
  ActionHistoryEntry,
  AdbProvisionStatus,
  ApkHashResult,
  BatchThumbnailRequestItem,
  BatchThumbnailResponseItem,
  BloatPresetItem,
  BloatwareScanResult,
  ConnectedDeviceItem,
  DeviceTelemetry,
  DiffProfileRequest,
  ExecutePlanReport,
  ExecutePlanRequest,
  GalleryMediaItem,
  HashLookupRequest,
  HashReputationResult,
  MdnsServiceItem,
  ProfileDiffReport,
  ProvisionProgressEvent,
  RestorePackagesReport,
  RestorePackagesRequest,
  SavedCleanupProfile,
  SaveProfileRequest,
  ScannedBloatPackage,
  SecurityOverview,
  StorageChecklistItem,
  StorageScanProgressEvent,
  WirelessActionResult,
} from "../types/device";

export function isTauriRuntime(): boolean {
  return (
    typeof window !== "undefined" &&
    ("__TAURI_INTERNALS__" in window || "__TAURI__" in window)
  );
}

const browserFallbackState = {
  adbReady: false,
  mockMode: true,
  redmiAuthorized: false,
  wirelessConnected: false,
  removedPackages: new Set<string>(["com.mipay.wallet.in", "com.booking"]),
  disabledPackages: new Set<string>(["com.miui.yellowpage"]),
  savedProfiles: [] as SavedCleanupProfile[],
  actionHistory: [] as ActionHistoryEntry[],
};

const GB = 1024 * 1024 * 1024;
const MB = 1024 * 1024;

export const ipc = {
  async getAdbStatus(): Promise<AdbProvisionStatus> {
    if (!isTauriRuntime()) {
      return {
        ready: browserFallbackState.adbReady,
        source: browserFallbackState.adbReady ? "browser_preview" : "not_installed",
        adbPath: browserFallbackState.adbReady
          ? "C:\\Users\\USER\\AppData\\Local\\org.reklaim.desktop\\platform-tools\\adb.exe"
          : null,
        version: browserFallbackState.adbReady
          ? "Android Debug Bridge version 1.0.41 (37.0.3)"
          : null,
        revision: browserFallbackState.adbReady ? "37.0.3" : null,
        archiveSha256: browserFallbackState.adbReady
          ? "89d108360a3bf2924d3bea837239edaccc22fd6ff5befd3787c4348a9fe4f09d"
          : null,
        binarySha256: browserFallbackState.adbReady
          ? "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
          : null,
        verifiedChecksum: browserFallbackState.adbReady,
        installDir: "C:\\Users\\USER\\AppData\\Local\\org.reklaim.desktop\\platform-tools",
      };
    }
    return invoke<AdbProvisionStatus>("get_adb_status");
  },

  async provisionAdb(): Promise<AdbProvisionStatus> {
    if (!isTauriRuntime()) {
      browserFallbackState.adbReady = true;
      return this.getAdbStatus();
    }
    return invoke<AdbProvisionStatus>("provision_adb");
  },

  async onProvisionProgress(
    handler: (event: ProvisionProgressEvent) => void
  ): Promise<UnlistenFn> {
    if (!isTauriRuntime()) {
      return () => {};
    }
    return listen<ProvisionProgressEvent>("adb://provision-progress", (e) => {
      handler(e.payload);
    });
  },

  async getMockMode(): Promise<boolean> {
    if (!isTauriRuntime()) {
      return browserFallbackState.mockMode;
    }
    return invoke<boolean>("get_mock_mode");
  },

  async setMockMode(enabled: boolean): Promise<boolean> {
    if (!isTauriRuntime()) {
      browserFallbackState.mockMode = enabled;
      if (!enabled) {
        browserFallbackState.redmiAuthorized = false;
        browserFallbackState.wirelessConnected = false;
      }
      return enabled;
    }
    return invoke<boolean>("set_mock_mode", { enabled });
  },

  async authorizeMockDevice(serial: string): Promise<void> {
    if (!isTauriRuntime()) {
      if (serial === "mock-redmi-note12") {
        browserFallbackState.redmiAuthorized = true;
      }
      return;
    }
    return invoke<void>("authorize_mock_device", { serial });
  },

  async listDevices(): Promise<ConnectedDeviceItem[]> {
    if (!isTauriRuntime()) {
      if (!browserFallbackState.mockMode) return [];
      const items: ConnectedDeviceItem[] = [
        {
          serial: "mock-poco-x6-pro",
          state: "ready",
          rawState: "device",
          transport: "mock",
          modelHint: "POCO X6 Pro 5G",
          deviceCodename: "duchamp",
          productHint: "duchamp_global",
          transportId: "mock-1",
          isMock: true,
        },
        {
          serial: "mock-galaxy-a54",
          state: "ready",
          rawState: "device",
          transport: "mock",
          modelHint: "Samsung Galaxy A54 5G",
          deviceCodename: "a54x",
          productHint: "a54xnsxx",
          transportId: "mock-2",
          isMock: true,
        },
        {
          serial: "mock-moto-g54-lowram",
          state: "ready",
          rawState: "device",
          transport: "mock",
          modelHint: "Moto G54 5G (64 GB Budget)",
          deviceCodename: "cancunf",
          productHint: "cancunf_g",
          transportId: "mock-3",
          isMock: true,
        },
        {
          serial: "mock-redmi-note12",
          state: browserFallbackState.redmiAuthorized ? "ready" : "unauthorized",
          rawState: browserFallbackState.redmiAuthorized ? "device" : "unauthorized",
          transport: "mock",
          modelHint: "Redmi Note 12",
          deviceCodename: "tapas",
          productHint: "tapas_global",
          transportId: "mock-4",
          isMock: true,
        },
      ];
      if (browserFallbackState.wirelessConnected) {
        items.push({
          serial: "192.168.1.48:41553",
          state: "ready",
          rawState: "device",
          transport: "wireless",
          modelHint: "Realme 12 Pro+ 5G (Sim Wi-Fi)",
          deviceCodename: "RMX3840",
          productHint: "RMX3840",
          transportId: "mock-wifi",
          isMock: true,
        });
      }
      return items;
    }
    return invoke<ConnectedDeviceItem[]>("list_devices");
  },

  async discoverWirelessServices(): Promise<MdnsServiceItem[]> {
    if (!isTauriRuntime()) {
      if (!browserFallbackState.mockMode) return [];
      return [
        {
          instanceName: "adb-RMX3840-sim",
          serviceType: "_adb-tls-pairing._tcp.",
          address: "192.168.1.48:37829",
          kind: "pairing",
        },
        {
          instanceName: "adb-RMX3840-sim",
          serviceType: "_adb-tls-connect._tcp.",
          address: "192.168.1.48:41553",
          kind: "connect",
        },
      ];
    }
    return invoke<MdnsServiceItem[]>("discover_wireless_services");
  },

  async pairWireless(
    address: string,
    pairingCode: string
  ): Promise<WirelessActionResult> {
    if (!isTauriRuntime()) {
      return {
        success: true,
        address,
        message: `Successfully paired to ${address}`,
      };
    }
    return invoke<WirelessActionResult>("pair_wireless", {
      address,
      pairingCode,
    });
  },

  async connectWireless(address: string): Promise<WirelessActionResult> {
    if (!isTauriRuntime()) {
      if (address.trim() === "192.168.1.48:41553") {
        browserFallbackState.wirelessConnected = true;
      }
      return {
        success: true,
        address,
        message: `connected to ${address}`,
      };
    }
    return invoke<WirelessActionResult>("connect_wireless", { address });
  },

  async disconnectWireless(address: string): Promise<WirelessActionResult> {
    if (!isTauriRuntime()) {
      if (address.trim() === "192.168.1.48:41553") {
        browserFallbackState.wirelessConnected = false;
      }
      return {
        success: true,
        address,
        message: `disconnected ${address}`,
      };
    }
    return invoke<WirelessActionResult>("disconnect_wireless", { address });
  },

  async getDeviceTelemetry(serial: string): Promise<DeviceTelemetry> {
    if (!isTauriRuntime()) {
      return {
        serial,
        transport: serial.includes(":") ? "wireless" : "mock",
        isMock: true,
        manufacturer: "Xiaomi",
        brand: "POCO",
        model: "2311DRK48G",
        marketingName: "POCO X6 Pro 5G",
        deviceCodename: "duchamp",
        androidVersion: "14",
        sdkInt: 34,
        securityPatch: "2026-11-01",
        buildDisplay: "UP1A.230905.011 / OS1.0.14.0.UNLMIXM",
        cpuAbi: "arm64-v8a",
        oemProfile: {
          catalogKey: "xiaomi",
          skinName: "Xiaomi HyperOS",
          skinVersion: "OS1.0.14.0.UNLMIXM",
          criticalPackagesNote:
            "Protects com.miui.securitycenter and com.xiaomi.finddevice",
        },
        storage: {
          totalBytes: 228 * GB,
          usedBytes: 179 * GB,
          freeBytes: 49 * GB,
          usedPercent: 78.5,
          mountPoint: "/data",
        },
        memory: {
          totalBytes: 7824 * MB,
          availableBytes: 2740 * MB,
          usedBytes: 5084 * MB,
          usedPercent: 65.0,
        },
        battery: {
          levelPercent: 82,
          statusLabel: "Charging",
          temperatureCelsius: 33.4,
        },
      };
    }
    return invoke<DeviceTelemetry>("get_device_telemetry", { serial });
  },

  async getOemBloatPresets(catalogKey: string): Promise<BloatPresetItem[]> {
    if (!isTauriRuntime()) {
      return [
        {
          id: "msa",
          packageName: "com.miui.msa.global",
          label: "MSA System Ads (Global)",
          description: "Removes system banner and splash ad delivery service",
          safetyTier: "Recommended",
          defaultChecked: true,
        },
        {
          id: "analytics",
          packageName: "com.miui.analytics",
          label: "Xiaomi Analytics Tracker",
          description: "Stops background usage telemetry wakeups",
          safetyTier: "Recommended",
          defaultChecked: true,
        },
        {
          id: "carousel",
          packageName: "com.miui.android.fashiongallery",
          label: "Wallpaper Carousel",
          description: "Removes lock-screen sponsored stories",
          safetyTier: "Recommended",
          defaultChecked: true,
        },
      ];
    }
    return invoke<BloatPresetItem[]>("get_oem_bloat_presets", { catalogKey });
  },

  async scanDeviceBloatware(
    serial: string,
    catalogKey?: string
  ): Promise<BloatwareScanResult> {
    if (!isTauriRuntime()) {
      const base: Omit<ScannedBloatPackage, "state">[] = [
        {
          packageName: "com.miui.msa.global",
          label: "MSA System Ads (Global)",
          description:
            "Removes MIUI and HyperOS system-wide banner and splash ad delivery service.",
          catalog: "xiaomi",
          category: "ads",
          safetyTier: "Recommended",
          defaultChecked: true,
        },
        {
          packageName: "com.miui.analytics",
          label: "Xiaomi Analytics Tracker",
          description:
            "Stops background usage telemetry uploads and ad-targeting wakeups.",
          catalog: "xiaomi",
          category: "telemetry",
          safetyTier: "Recommended",
          defaultChecked: true,
        },
        {
          packageName: "com.miui.android.fashiongallery",
          label: "Wallpaper Carousel",
          description:
            "Removes lock-screen sponsored stories and background image fetches.",
          catalog: "xiaomi",
          category: "ads",
          safetyTier: "Recommended",
          defaultChecked: true,
        },
        {
          packageName: "com.glance.internet",
          label: "Glance Lock-Screen Feed",
          description:
            "Disables lock-screen ad cards, live shopping promos, and background data wakeups.",
          catalog: "carriers",
          category: "ads",
          safetyTier: "Recommended",
          defaultChecked: true,
        },
        {
          packageName: "com.facebook.services",
          label: "Meta Background Services",
          description:
            "Removes factory-installed Meta background telemetry and integration daemon.",
          catalog: "aosp",
          category: "social",
          safetyTier: "Recommended",
          defaultChecked: true,
        },
        {
          packageName: "com.miui.yellowpage",
          label: "Xiaomi Yellow Pages",
          description:
            "Removes commercial directory lookup integration in the stock dialer.",
          catalog: "xiaomi",
          category: "bloatware",
          safetyTier: "Recommended",
          defaultChecked: false,
        },
        {
          packageName: "com.mipay.wallet.in",
          label: "Mi Pay Regional Wallet",
          description:
            "Removes regional Mi Pay promotional financial services app.",
          catalog: "xiaomi",
          category: "bloatware",
          safetyTier: "Recommended",
          defaultChecked: false,
        },
        {
          packageName: "com.booking",
          label: "Booking.com Partner Preload",
          description: "Removes OEM-bundled Booking.com promotional install.",
          catalog: "carriers",
          category: "bloatware",
          safetyTier: "Recommended",
          defaultChecked: false,
        },
        {
          packageName: "com.mi.globalbrowser",
          label: "Mi Browser",
          description:
            "Xiaomi web browser with news feed notifications; keep another browser installed.",
          catalog: "xiaomi",
          category: "bloatware",
          safetyTier: "Advanced",
          defaultChecked: false,
        },
        {
          packageName: "com.xiaomi.mipicks",
          label: "GetApps Store",
          description:
            "Xiaomi app store that sends frequent app promos; Play Store still handles apps.",
          catalog: "xiaomi",
          category: "bloatware",
          safetyTier: "Advanced",
          defaultChecked: false,
        },
        {
          packageName: "com.miui.cloudservice",
          label: "Xiaomi Cloud Sync",
          description:
            "Disables Xiaomi Cloud photo, note, and settings synchronization.",
          catalog: "xiaomi",
          category: "cloud",
          safetyTier: "Expert",
          defaultChecked: false,
        },
        {
          packageName: "com.miui.securitycenter",
          label: "HyperOS / MIUI Security Core",
          description:
            "Protected: Removing triggers an immediate recovery bootloop on MIUI and HyperOS.",
          catalog: "xiaomi",
          category: "system",
          safetyTier: "Unsafe",
          defaultChecked: false,
        },
        {
          packageName: "com.google.android.gms",
          label: "Google Play Services",
          description:
            "Protected: Core Google APIs, push notifications, and account authentication.",
          catalog: "google",
          category: "system",
          safetyTier: "Unsafe",
          defaultChecked: false,
        },
      ];

      const packages: ScannedBloatPackage[] = base.map((p) => ({
        ...p,
        state: browserFallbackState.removedPackages.has(p.packageName)
          ? "uninstalled"
          : browserFallbackState.disabledPackages.has(p.packageName)
          ? "disabled"
          : "installed",
      }));

      return {
        activeOemCatalog: catalogKey ?? "xiaomi",
        totalDevicePackages: 184,
        matchedInstalledCount: packages.filter((p) => p.state !== "uninstalled")
          .length,
        restorableCount: packages.filter(
          (p) => p.state === "uninstalled" || p.state === "disabled"
        ).length,
        packages,
      };
    }
    return invoke<BloatwareScanResult>("scan_device_bloatware", {
      serial,
      catalogKey: catalogKey ?? null,
    });
  },

  async restoreBloatwarePackages(
    request: RestorePackagesRequest
  ): Promise<RestorePackagesReport> {
    if (!isTauriRuntime()) {
      request.packages.forEach((pkg) => {
        browserFallbackState.removedPackages.delete(pkg);
        browserFallbackState.disabledPackages.delete(pkg);
      });
      browserFallbackState.actionHistory = browserFallbackState.actionHistory.map(
        (entry) => {
          if (entry.deviceSerial !== request.serial) return entry;
          const nextRestored = new Set(entry.restoredPackages);
          request.packages.forEach((pkg) => {
            if (entry.removedPackages.includes(pkg)) nextRestored.add(pkg);
          });
          return { ...entry, restoredPackages: Array.from(nextRestored) };
        }
      );
      return {
        totalRequested: request.packages.length,
        succeededCount: request.packages.length,
        results: request.packages.map((packageName) => ({
          packageName,
          success: true,
          detail: "Restored factory package for user 0 (preview)",
        })),
      };
    }
    return invoke<RestorePackagesReport>("restore_bloatware_packages", {
      request,
    });
  },

  async scanStorageChecklist(serial: string): Promise<StorageChecklistItem[]> {
    if (!isTauriRuntime()) {
      return [
        {
          id: "sys-trim-caches",
          title: "System & app temporary caches",
          path: "pm trim-caches (all user app cache directories)",
          category: "cache",
          sizeBytes: 1420 * MB,
          safeByDefault: true,
          actionKind: "trim_caches",
        },
        {
          id: "dcim-thumbs",
          title: "Camera & Gallery thumbnail cache",
          path: "/storage/emulated/0/DCIM/.thumbnails",
          category: "cache",
          sizeBytes: 640 * MB,
          safeByDefault: true,
          actionKind: "delete_path",
        },
        {
          id: "wa-sent-vid",
          title: "WhatsApp duplicated Sent videos",
          path: "/storage/emulated/0/Android/media/com.whatsapp/WhatsApp/Media/WhatsApp Video/Sent",
          category: "messenger",
          sizeBytes: 920 * MB,
          safeByDefault: false,
          actionKind: "delete_path",
        },
        {
          id: "apk-1",
          title: "Leftover installer: GenshinImpact_Updater_v5.apk",
          path: "/storage/emulated/0/Download/GenshinImpact_Updater_v5.apk",
          category: "apk",
          sizeBytes: 385 * MB,
          safeByDefault: true,
          actionKind: "delete_path",
        },
        {
          id: "large-ota",
          title: "Large archive: HyperOS_OTA_Manual_Package.zip",
          path: "/storage/emulated/0/Download/HyperOS_OTA_Manual_Package.zip",
          category: "large",
          sizeBytes: 1940 * MB,
          safeByDefault: false,
          actionKind: "delete_path",
        },
        {
          id: "dup-1",
          title: "Duplicate copy: GenshinImpact_Updater_v5 (1).apk",
          path: "/storage/emulated/0/Download/GenshinImpact_Updater_v5 (1).apk",
          category: "duplicate",
          sizeBytes: 385 * MB,
          safeByDefault: false,
          actionKind: "delete_path",
        },
        {
          id: "empty-1",
          title: "Empty folder: Download/OldTempUnpack",
          path: "/storage/emulated/0/Download/OldTempUnpack",
          category: "empty",
          sizeBytes: 0,
          safeByDefault: true,
          actionKind: "delete_path",
        },
      ];
    }
    return invoke<StorageChecklistItem[]>("scan_storage_checklist", { serial });
  },

  async cancelStorageScan(): Promise<void> {
    if (!isTauriRuntime()) {
      return;
    }
    return invoke<void>("cancel_storage_scan");
  },

  async onStorageScanProgress(
    handler: (event: StorageScanProgressEvent) => void
  ): Promise<UnlistenFn> {
    if (!isTauriRuntime()) {
      return () => {};
    }
    return listen<StorageScanProgressEvent>("storage://scan-progress", (e) => {
      handler(e.payload);
    });
  },

  async scanSecurityOverview(serial: string): Promise<SecurityOverview> {
    if (!isTauriRuntime()) {
      return {
        totalUserApps: 58,
        sideloadedCount: 4,
        highRiskCount: 2,
        reviewCount: 1,
        verifiedStoreCount: 54,
        findings: [
          {
            packageName: "com.ext.quickscreen.assist",
            label: "QuickScreen Assist",
            apkPath:
              "/data/app/~~qS91mK2==/com.ext.quickscreen.assist-xR44p==/base.apk",
            installer: "Sideloaded from Telegram",
            isSideloaded: true,
            riskScore: 92,
            riskTags: [
              "Sideloaded",
              "Accessibility (Active)",
              "Overlay",
              "SMS / OTP",
            ],
            riskNote:
              "Installed directly from messenger/browser, active Accessibility screen control, draw over other apps, granted SMS read/intercept",
            severity: "high",
          },
          {
            packageName: "com.apkmod.updater.dropper",
            label: "Updater Dropper",
            apkPath:
              "/data/app/~~dP18zL0==/com.apkmod.updater.dropper-mN72a==/base.apk",
            installer: "Sideloaded via Browser (com.android.chrome)",
            isSideloaded: true,
            riskScore: 74,
            riskTags: ["Sideloaded", "Install APKs", "Notification Read"],
            riskNote:
              "Installed directly from messenger/browser, notification listener service, can silently prompt APK installs",
            severity: "high",
          },
          {
            packageName: "com.utility.floating.clipboard",
            label: "Floating Clipboard",
            apkPath:
              "/data/app/~~fC63wQ1==/com.utility.floating.clipboard-bT19e==/base.apk",
            installer: "Manual APK Sideload (Package Installer)",
            isSideloaded: true,
            riskScore: 44,
            riskTags: ["Sideloaded", "Overlay"],
            riskNote: "Installed outside verified app store, draw over other apps",
            severity: "review",
          },
          {
            packageName: "org.videolan.vlc",
            label: "Vlc",
            apkPath: "/data/app/~~vL04nP8==/org.videolan.vlc-kW51c==/base.apk",
            installer: "Manual APK Sideload (Package Installer)",
            isSideloaded: true,
            riskScore: 24,
            riskTags: ["Sideloaded"],
            riskNote:
              "Sideloaded APK with no high-risk permission combinations",
            severity: "info",
          },
        ],
      };
    }
    return invoke<SecurityOverview>("scan_security_overview", { serial });
  },

  async hashDeviceApk(
    serial: string,
    packageName: string,
    apkPath?: string | null
  ): Promise<ApkHashResult> {
    if (!isTauriRuntime()) {
      const sha256 =
        packageName === "com.ext.quickscreen.assist"
          ? "d4f8c9a120b74e93c8a056e1f29d4b3789c6a1b2c3d4e5f60718293a4b5c6d7e"
          : packageName === "com.apkmod.updater.dropper"
          ? "8e31b5c092a4f6d817263544536271809a8b7c6d5e4f3a2b1c0d9e8f7a6b5c4d"
          : "3a7f9e1c4b8d2056718293a4b5c6d7e8f90123456789abcdef0123456789abcd";
      return {
        packageName,
        apkPath: apkPath ?? `/data/app/~~sim==/${packageName}/base.apk`,
        sha256,
        sizeBytes: 14_820_416,
      };
    }
    return invoke<ApkHashResult>("hash_device_apk", {
      serial,
      packageName,
      apkPath: apkPath ?? null,
    });
  },

  async lookupApkHashReputation(
    request: HashLookupRequest
  ): Promise<HashReputationResult> {
    if (!isTauriRuntime()) {
      const isMalicious = request.sha256.startsWith("d4f8c9a1");
      return {
        sha256: request.sha256,
        provider: request.provider,
        verdict: isMalicious ? "malicious" : "clean",
        detections: isMalicious ? 34 : 0,
        totalEngines: 66,
        signature: isMalicious
          ? "Android.Trojan.Banker.Overlay (Preview)"
          : null,
        summary: isMalicious
          ? "Known Android Accessibility + SMS overlay trojan signature"
          : "0/66 engines flagged · clean",
      };
    }
    return invoke<HashReputationResult>("lookup_apk_hash_reputation", {
      request,
    });
  },

  async executeDashboardPlan(
    request: ExecutePlanRequest
  ): Promise<ExecutePlanReport> {
    if (!isTauriRuntime()) {
      const removed: string[] = [];
      request.debloatPackages.forEach((pkg) => {
        if (
          pkg !== "com.miui.securitycenter" &&
          pkg !== "com.google.android.gms"
        ) {
          browserFallbackState.removedPackages.add(pkg);
          removed.push(pkg);
        }
      });
      const total =
        request.debloatPackages.length +
        request.deleteStoragePaths.length +
        (request.enablePrivateDns ? 1 : 0) +
        (request.trimSystemCaches ? 1 : 0) +
        (request.runSecurityAudit ? 1 : 0);

      if (total > 0) {
        const now = Math.floor(Date.now() / 1000);
        browserFallbackState.actionHistory.unshift({
          id: `hist-preview-${now}`,
          timestampEpoch: now,
          deviceSerial: request.serial,
          deviceName: request.deviceName ?? request.serial,
          oemCatalog: request.oemCatalog ?? "xiaomi",
          isMock: true,
          removedPackages: removed,
          restoredPackages: [],
          privateDnsEnabled: request.enablePrivateDns,
          cachesTrimmed: request.trimSystemCaches,
          deletedFilesCount: request.deleteStoragePaths.length,
          reclaimedBytes: request.estimatedReclaimedBytes ?? 0,
          totalRequested: total,
          succeededCount: total,
          steps: [
            {
              label: "Simulated batch execution",
              success: true,
              detail: "Completed all selected tasks in preview mode",
            },
          ],
        });
      }
      return {
        totalRequested:
          request.debloatPackages.length +
          request.deleteStoragePaths.length +
          (request.enablePrivateDns ? 1 : 0) +
          (request.trimSystemCaches ? 1 : 0) +
          (request.runSecurityAudit ? 1 : 0),
        succeededCount:
          request.debloatPackages.length +
          request.deleteStoragePaths.length +
          (request.enablePrivateDns ? 1 : 0) +
          (request.trimSystemCaches ? 1 : 0) +
          (request.runSecurityAudit ? 1 : 0),
        steps: [
          {
            label: "Simulated batch execution",
            success: true,
            detail: "Completed all selected tasks in preview mode",
          },
        ],
      };
    }
    return invoke<ExecutePlanReport>("execute_dashboard_plan", { request });
  },

  async openExternalUrl(url: string): Promise<void> {
    if (!isTauriRuntime()) {
      window.open(url, "_blank", "noopener,noreferrer");
      return;
    }
    return invoke<void>("open_external_url", { url });
  },

  async scanDeviceGallery(serial: string): Promise<GalleryMediaItem[]> {
    if (!isTauriRuntime()) {
      return [
        {
          id: "gal-1",
          fileName: "IMG_20261227_Sunset_Coast.jpg",
          path: "/storage/emulated/0/DCIM/Camera/IMG_20261227_Sunset_Coast.jpg",
          mediaKind: "image",
          sizeBytes: 6840000,
          modifiedEpoch: 1798368000,
          previewDataUrl: null,
        },
        {
          id: "gal-2",
          fileName: "VID_20261225_Stage_4K60.mp4",
          path: "/storage/emulated/0/DCIM/Camera/VID_20261225_Stage_4K60.mp4",
          mediaKind: "video",
          sizeBytes: 412 * MB,
          modifiedEpoch: 1798200000,
          previewDataUrl: null,
        },
      ];
    }
    return invoke<GalleryMediaItem[]>("scan_device_gallery", { serial });
  },

  async getGalleryThumbnail(
    serial: string,
    path: string,
    mediaKind: string,
    highRes = false,
    mediaId?: number | null
  ): Promise<string | null> {
    if (!isTauriRuntime()) {
      return null;
    }
    return invoke<string | null>("get_gallery_thumbnail", {
      serial,
      path,
      mediaKind,
      mediaId: mediaId ?? null,
      highRes,
    });
  },

  async getGalleryThumbnailsBatch(
    serial: string,
    items: BatchThumbnailRequestItem[],
    highRes = false
  ): Promise<BatchThumbnailResponseItem[]> {
    if (!isTauriRuntime()) {
      return items.map((it) => ({ path: it.path, dataUrl: null }));
    }
    return invoke<BatchThumbnailResponseItem[]>(
      "get_gallery_thumbnails_batch",
      {
        serial,
        items,
        highRes,
      }
    );
  },

  async listSavedProfiles(): Promise<SavedCleanupProfile[]> {
    if (!isTauriRuntime()) {
      return [...browserFallbackState.savedProfiles];
    }
    return invoke<SavedCleanupProfile[]>("list_saved_profiles");
  },

  async saveCleanupProfile(
    request: SaveProfileRequest
  ): Promise<SavedCleanupProfile> {
    if (!isTauriRuntime()) {
      const now = Math.floor(Date.now() / 1000);
      const saved: SavedCleanupProfile = {
        id: request.id ?? `prof-${now}`,
        name: request.name.trim(),
        createdEpoch: now,
        updatedEpoch: now,
        oemCatalog: request.oemCatalog,
        deviceModelHint: request.deviceModelHint ?? null,
        debloatPackages: request.debloatPackages,
        enablePrivateDns: request.enablePrivateDns,
        storageItemIds: request.storageItemIds,
        includeSecurityAudit: request.includeSecurityAudit,
      };
      browserFallbackState.savedProfiles = [
        saved,
        ...browserFallbackState.savedProfiles.filter(
          (p) =>
            p.id !== saved.id &&
            p.name.toLowerCase() !== saved.name.toLowerCase()
        ),
      ];
      return saved;
    }
    return invoke<SavedCleanupProfile>("save_cleanup_profile", { request });
  },

  async deleteCleanupProfile(
    profileId: string
  ): Promise<SavedCleanupProfile[]> {
    if (!isTauriRuntime()) {
      browserFallbackState.savedProfiles =
        browserFallbackState.savedProfiles.filter((p) => p.id !== profileId);
      return [...browserFallbackState.savedProfiles];
    }
    return invoke<SavedCleanupProfile[]>("delete_cleanup_profile", {
      profileId,
    });
  },

  async diffCleanupProfile(
    request: DiffProfileRequest
  ): Promise<ProfileDiffReport> {
    if (!isTauriRuntime()) {
      const scan = await this.scanDeviceBloatware(request.serial);
      const byPkg = new Map(
        scan.packages.map((p) => [p.packageName.toLowerCase(), p])
      );
      const activeToRemovePackages: string[] = [];
      let alreadyRemovedCount = 0;
      let notOnDeviceCount = 0;
      let unsafeBlockedCount = 0;

      const items = request.debloatPackages.map((pkg) => {
        const found = byPkg.get(pkg.toLowerCase());
        if (!found) {
          notOnDeviceCount += 1;
          return {
            packageName: pkg,
            label: pkg,
            description: "Custom package from cleanup profile.",
            safetyTier: "Advanced",
            status: "not_on_device" as const,
          };
        }
        if (found.safetyTier === "Unsafe") {
          unsafeBlockedCount += 1;
          return {
            packageName: found.packageName,
            label: found.label,
            description: found.description,
            safetyTier: found.safetyTier,
            status: "unsafe_blocked" as const,
          };
        }
        if (found.state === "uninstalled") {
          alreadyRemovedCount += 1;
          return {
            packageName: found.packageName,
            label: found.label,
            description: found.description,
            safetyTier: found.safetyTier,
            status: "already_removed" as const,
          };
        }
        activeToRemovePackages.push(found.packageName);
        return {
          packageName: found.packageName,
          label: found.label,
          description: found.description,
          safetyTier: found.safetyTier,
          status: "restored_or_active" as const,
        };
      });

      return {
        profileName: request.profileName,
        totalProfilePackages: items.length,
        activeToRemovePackages,
        alreadyRemovedCount,
        notOnDeviceCount,
        unsafeBlockedCount,
        items,
      };
    }
    return invoke<ProfileDiffReport>("diff_cleanup_profile", { request });
  },

  async listActionHistory(): Promise<ActionHistoryEntry[]> {
    if (!isTauriRuntime()) {
      return [...browserFallbackState.actionHistory];
    }
    return invoke<ActionHistoryEntry[]>("list_action_history");
  },

  async clearActionHistory(): Promise<void> {
    if (!isTauriRuntime()) {
      browserFallbackState.actionHistory = [];
      return;
    }
    return invoke<void>("clear_action_history_cmd");
  },
};
