export type ConnectionTransport = "usb" | "wireless" | "mock";

export type DeviceAuthState = "ready" | "unauthorized" | "offline" | "unknown";

export type MdnsServiceKind = "pairing" | "connect" | "other";

export interface AdbProvisionStatus {
  ready: boolean;
  source: string;
  adbPath: string | null;
  version: string | null;
  revision: string | null;
  archiveSha256: string | null;
  binarySha256: string | null;
  verifiedChecksum: boolean;
  installDir: string;
}

export interface ProvisionProgressEvent {
  stage: string;
  percent: number;
  message: string;
}

export interface ConnectedDeviceItem {
  serial: string;
  state: DeviceAuthState;
  rawState: string;
  transport: ConnectionTransport;
  modelHint: string | null;
  deviceCodename: string | null;
  productHint: string | null;
  transportId: string | null;
  isMock: boolean;
}

export interface MdnsServiceItem {
  instanceName: string;
  serviceType: string;
  address: string;
  kind: MdnsServiceKind;
}

export interface WirelessActionResult {
  success: boolean;
  address: string;
  message: string;
}

export interface StorageStats {
  totalBytes: number;
  usedBytes: number;
  freeBytes: number;
  usedPercent: number;
  mountPoint: string;
}

export interface MemoryStats {
  totalBytes: number;
  availableBytes: number;
  usedBytes: number;
  usedPercent: number;
}

export interface BatteryStats {
  levelPercent: number;
  statusLabel: string;
  temperatureCelsius: number | null;
}

export interface OemProfileInfo {
  catalogKey: string;
  skinName: string;
  skinVersion: string | null;
  criticalPackagesNote: string;
}

export interface DeviceTelemetry {
  serial: string;
  transport: ConnectionTransport;
  isMock: boolean;
  manufacturer: string;
  brand: string;
  model: string;
  marketingName: string;
  deviceCodename: string;
  androidVersion: string;
  sdkInt: number;
  securityPatch: string;
  buildDisplay: string;
  cpuAbi: string;
  oemProfile: OemProfileInfo;
  storage: StorageStats;
  memory: MemoryStats;
  battery: BatteryStats;
}

export type BloatSafetyTier = "Recommended" | "Advanced" | "Expert" | "Unsafe";

export type DevicePackageState = "installed" | "disabled" | "uninstalled";

export interface BloatPresetItem {
  id: string;
  packageName: string;
  label: string;
  description: string;
  safetyTier: string;
  defaultChecked: boolean;
}

export interface ScannedBloatPackage {
  packageName: string;
  label: string;
  description: string;
  catalog: string;
  category: string;
  safetyTier: BloatSafetyTier;
  defaultChecked: boolean;
  state: DevicePackageState;
}

export interface BloatwareScanResult {
  activeOemCatalog: string;
  totalDevicePackages: number;
  matchedInstalledCount: number;
  restorableCount: number;
  packages: ScannedBloatPackage[];
}

export interface RestorePackagesRequest {
  serial: string;
  packages: string[];
}

export interface RestorePackageResult {
  packageName: string;
  success: boolean;
  detail: string;
}

export interface RestorePackagesReport {
  totalRequested: number;
  succeededCount: number;
  results: RestorePackageResult[];
}

export interface StorageChecklistItem {
  id: string;
  title: string;
  path: string;
  category:
    | "cache"
    | "apk"
    | "messenger"
    | "large"
    | "duplicate"
    | "empty"
    | "media"
    | "temp"
    | string;
  sizeBytes: number;
  safeByDefault: boolean;
  actionKind: "trim_caches" | "delete_path" | string;
}

export interface StorageScanProgressEvent {
  serial: string;
  stage: string;
  percent: number;
  discoveredCount: number;
  discoveredBytes: number;
  latestItems: StorageChecklistItem[];
  done: boolean;
  cancelled: boolean;
}

export interface GalleryMediaItem {
  id: string;
  fileName: string;
  path: string;
  mediaKind: "image" | "video" | string;
  sizeBytes: number;
  modifiedEpoch: number;
  previewDataUrl: string | null;
}

export interface SecurityFinding {
  packageName: string;
  installer: string;
  riskNote: string;
  severity: "review" | "info" | string;
}

export interface SecurityOverview {
  totalUserApps: number;
  sideloadedCount: number;
  findings: SecurityFinding[];
}

export interface ExecutePlanRequest {
  serial: string;
  debloatPackages: string[];
  enablePrivateDns: boolean;
  trimSystemCaches: boolean;
  deleteStoragePaths: string[];
  runSecurityAudit: boolean;
}

export interface ExecutionStepLog {
  label: string;
  success: boolean;
  detail: string;
}

export interface ExecutePlanReport {
  totalRequested: number;
  succeededCount: number;
  steps: ExecutionStepLog[];
}
