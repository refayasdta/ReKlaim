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
  mediaId?: number | null;
  previewDataUrl: string | null;
}

export interface BatchThumbnailRequestItem {
  path: string;
  mediaKind: string;
  mediaId?: number | null;
}

export interface BatchThumbnailResponseItem {
  path: string;
  dataUrl: string | null;
}

export interface SecurityFinding {
  packageName: string;
  label: string;
  apkPath: string | null;
  installer: string;
  isSideloaded: boolean;
  riskScore: number;
  riskTags: string[];
  riskNote: string;
  severity: "high" | "review" | "info" | string;
}

export interface SecurityOverview {
  totalUserApps: number;
  sideloadedCount: number;
  highRiskCount: number;
  reviewCount: number;
  verifiedStoreCount: number;
  findings: SecurityFinding[];
}

export interface ApkHashResult {
  packageName: string;
  apkPath: string;
  sha256: string;
  sizeBytes: number | null;
}

export interface HashLookupRequest {
  sha256: string;
  provider: "malwarebazaar" | "virustotal" | string;
  apiKey?: string | null;
}

export interface HashReputationResult {
  sha256: string;
  provider: string;
  verdict: "malicious" | "suspicious" | "clean" | "not_listed" | "error" | string;
  detections: number | null;
  totalEngines: number | null;
  signature: string | null;
  summary: string;
}

export interface ExecutePlanRequest {
  serial: string;
  debloatPackages: string[];
  enablePrivateDns: boolean;
  trimSystemCaches: boolean;
  deleteStoragePaths: string[];
  runSecurityAudit: boolean;
  deviceName?: string;
  oemCatalog?: string;
  estimatedReclaimedBytes?: number;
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

export interface SavedCleanupProfile {
  id: string;
  name: string;
  createdEpoch: number;
  updatedEpoch: number;
  oemCatalog: string;
  deviceModelHint: string | null;
  debloatPackages: string[];
  enablePrivateDns: boolean;
  storageItemIds: string[];
  includeSecurityAudit: boolean;
}

export interface SaveProfileRequest {
  id?: string | null;
  name: string;
  oemCatalog: string;
  deviceModelHint?: string | null;
  debloatPackages: string[];
  enablePrivateDns: boolean;
  storageItemIds: string[];
  includeSecurityAudit: boolean;
}

export type ProfileDiffStatus =
  | "restored_or_active"
  | "already_removed"
  | "not_on_device"
  | "unsafe_blocked";

export interface ProfilePackageDiffItem {
  packageName: string;
  label: string;
  description: string;
  safetyTier: string;
  status: ProfileDiffStatus;
}

export interface ProfileDiffReport {
  profileName: string;
  totalProfilePackages: number;
  activeToRemovePackages: string[];
  alreadyRemovedCount: number;
  notOnDeviceCount: number;
  unsafeBlockedCount: number;
  items: ProfilePackageDiffItem[];
}

export interface DiffProfileRequest {
  serial: string;
  profileName: string;
  debloatPackages: string[];
}

export interface ActionHistoryEntry {
  id: string;
  timestampEpoch: number;
  deviceSerial: string;
  deviceName: string;
  oemCatalog: string;
  isMock: boolean;
  removedPackages: string[];
  restoredPackages: string[];
  privateDnsEnabled: boolean;
  cachesTrimmed: boolean;
  deletedFilesCount: number;
  reclaimedBytes: number;
  totalRequested: number;
  succeededCount: number;
  steps: ExecutionStepLog[];
}
