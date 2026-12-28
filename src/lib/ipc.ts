import { invoke } from "@tauri-apps/api/core";
import { listen, UnlistenFn } from "@tauri-apps/api/event";
import type {
  AdbProvisionStatus,
  BloatPresetItem,
  ConnectedDeviceItem,
  DeviceTelemetry,
  ExecutePlanReport,
  ExecutePlanRequest,
  GalleryMediaItem,
  MdnsServiceItem,
  ProvisionProgressEvent,
  SecurityOverview,
  StorageChecklistItem,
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
          label: "MIUI / HyperOS System Ads",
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
          label: "Wallpaper Carousel / Glance Ads",
          description: "Removes lock-screen sponsored stories",
          safetyTier: "Recommended",
          defaultChecked: true,
        },
      ];
    }
    return invoke<BloatPresetItem[]>("get_oem_bloat_presets", { catalogKey });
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
          title: "Gallery regenerate-able thumbnail cache",
          path: "/storage/emulated/0/DCIM/.thumbnails",
          category: "cache",
          sizeBytes: 640 * MB,
          safeByDefault: true,
          actionKind: "delete_path",
        },
        {
          id: "apk-1",
          title: "Leftover game installer package (.apk)",
          path: "/storage/emulated/0/Download/GenshinImpact_Updater_v5.apk",
          category: "apk",
          sizeBytes: 385 * MB,
          safeByDefault: true,
          actionKind: "delete_path",
        },
        {
          id: "large-rec",
          title: "Old 60fps screen recording (verify before deleting)",
          path: "/storage/emulated/0/Movies/ScreenRecorder/Screenrecord-2026-10-14.mp4",
          category: "large",
          sizeBytes: 1840 * MB,
          safeByDefault: false,
          actionKind: "delete_path",
        },
      ];
    }
    return invoke<StorageChecklistItem[]>("scan_storage_checklist", { serial });
  },

  async scanSecurityOverview(serial: string): Promise<SecurityOverview> {
    if (!isTauriRuntime()) {
      return {
        totalUserApps: 58,
        sideloadedCount: 2,
        findings: [
          {
            packageName: "com.ext.quickscreen.assist",
            installer: "Sideloaded APK",
            riskNote: "Installed outside Play Store; holds Overlay permission",
            severity: "review",
          },
          {
            packageName: "org.videolan.vlc",
            installer: "Sideloaded APK",
            riskNote: "Known open-source media player",
            severity: "info",
          },
        ],
      };
    }
    return invoke<SecurityOverview>("scan_security_overview", { serial });
  },

  async executeDashboardPlan(
    request: ExecutePlanRequest
  ): Promise<ExecutePlanReport> {
    if (!isTauriRuntime()) {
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
    highRes = false
  ): Promise<string | null> {
    if (!isTauriRuntime()) {
      return null;
    }
    return invoke<string | null>("get_gallery_thumbnail", {
      serial,
      path,
      mediaKind,
      highRes,
    });
  },
};
