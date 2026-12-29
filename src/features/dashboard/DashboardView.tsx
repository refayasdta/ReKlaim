import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import {
  AlertTriangle,
  AppWindow,
  Check,
  CheckCircle2,
  Download,
  Globe,
  Layers,
  Play,
  RefreshCw,
  ShieldCheck,
  Sliders,
  Sparkles,
  Upload,
  X,
} from "lucide-react";
import { AppTopBar } from "../../components/AppTopBar";
import { formatBytes, formatPercent } from "../../lib/format";
import { ipc } from "../../lib/ipc";
import { resolvePhoneImage } from "../../lib/phoneImage";
import { useAppStore } from "../../store/AppContext";
import type {
  ActionHistoryEntry,
  BloatwareScanResult,
  ExecutePlanReport,
  GalleryMediaItem,
  ProfileDiffReport,
  SavedCleanupProfile,
  SecurityOverview,
  StorageChecklistItem,
  StorageScanProgressEvent,
} from "../../types/device";
import {
  BloatwareExpandedModal,
  type BloatwareModalTab,
} from "./BloatwareExpandedModal";
import {
  ProfilesExpandedModal,
  type ProfilesModalTab,
} from "./ProfilesExpandedModal";
import {
  SecurityExpandedModal,
  type SecurityModalTab,
} from "./SecurityExpandedModal";
import {
  StorageExpandedModal,
  type StorageModalTab,
} from "./StorageExpandedModal";

type ProfileId = "balanced" | "ad_free" | "deep_boost" | "custom";

const STORAGE_TICK_COUNT = 38;

export function DashboardView() {
  const {
    telemetry,
    isLoadingTelemetry,
    refreshActiveTelemetry,
    disconnectCurrentDevice,
    openAboutPage,
  } = useAppStore();

  const [bloatScan, setBloatScan] = useState<BloatwareScanResult | null>(null);
  const [checkedBloatPackages, setCheckedBloatPackages] = useState<Set<string>>(
    new Set()
  );
  const [enablePrivateDns, setEnablePrivateDns] = useState(true);
  const [isScanningBloatware, setIsScanningBloatware] = useState(false);
  const [isBloatwareExpanded, setIsBloatwareExpanded] = useState(false);
  const [bloatwareInitialTab, setBloatwareInitialTab] =
    useState<BloatwareModalTab>("all");
  const [restoringPackages, setRestoringPackages] = useState<Set<string>>(
    new Set()
  );

  const [storageItems, setStorageItems] = useState<StorageChecklistItem[]>([]);
  const [checkedStorageIds, setCheckedStorageIds] = useState<Set<string>>(
    new Set()
  );

  const [galleryItems, setGalleryItems] = useState<GalleryMediaItem[]>([]);
  const [checkedGalleryPaths, setCheckedGalleryPaths] = useState<Set<string>>(
    new Set()
  );

  const [isScanningStorage, setIsScanningStorage] = useState(false);
  const [storageScanProgress, setStorageScanProgress] =
    useState<StorageScanProgressEvent | null>(null);
  const [isStorageExpanded, setIsStorageExpanded] = useState(false);
  const [storageInitialTab, setStorageInitialTab] =
    useState<StorageModalTab>("all");
  const [showDeleteConfirm, setShowDeleteConfirm] = useState(false);

  const [activeProfile, setActiveProfile] = useState<ProfileId>("balanced");
  const [isProfilesExpanded, setIsProfilesExpanded] = useState(false);
  const [profilesInitialTab, setProfilesInitialTab] =
    useState<ProfilesModalTab>("profiles");
  const [savedProfiles, setSavedProfiles] = useState<SavedCleanupProfile[]>([]);
  const [actionHistory, setActionHistory] = useState<ActionHistoryEntry[]>([]);
  const [profileDiffReport, setProfileDiffReport] =
    useState<ProfileDiffReport | null>(null);
  const [activeDiffSourceProfile, setActiveDiffSourceProfile] =
    useState<SavedCleanupProfile | null>(null);
  const [isDiffingProfile, setIsDiffingProfile] = useState(false);

  const [securityOverview, setSecurityOverview] =
    useState<SecurityOverview | null>(null);
  const [includeSecurityAudit, setIncludeSecurityAudit] = useState(true);
  const [isScanningSecurity, setIsScanningSecurity] = useState(false);
  const [isSecurityExpanded, setIsSecurityExpanded] = useState(false);
  const [securityInitialTab, setSecurityInitialTab] =
    useState<SecurityModalTab>("all");

  const [isExecuting, setIsExecuting] = useState(false);
  const [executionReport, setExecutionReport] =
    useState<ExecutePlanReport | null>(null);

  const fileInputRef = useRef<HTMLInputElement | null>(null);
  const streamedStorageIdsRef = useRef<Set<string>>(new Set());

  // Subscribe to streaming storage scan batches so items appear live stage-by-stage
  useEffect(() => {
    let unlisten: (() => void) | null = null;
    ipc
      .onStorageScanProgress((evt) => {
        if (!telemetry || evt.serial !== telemetry.serial) return;
        setStorageScanProgress(evt);
        if (evt.latestItems.length > 0) {
          const freshItems = evt.latestItems.filter(
            (i) => !streamedStorageIdsRef.current.has(i.id)
          );
          if (freshItems.length > 0) {
            freshItems.forEach((i) => streamedStorageIdsRef.current.add(i.id));
            setStorageItems((prev) => {
              const seen = new Set(prev.map((i) => i.id));
              const additions = freshItems.filter((i) => !seen.has(i.id));
              return additions.length > 0 ? [...prev, ...additions] : prev;
            });
            setCheckedStorageIds((prev) => {
              const next = new Set(prev);
              freshItems.forEach((item) => {
                if (item.safeByDefault) next.add(item.id);
              });
              return next;
            });
          }
        }
      })
      .then((fn) => {
        unlisten = fn;
      });

    return () => {
      if (unlisten) unlisten();
    };
  }, [telemetry]);

  useEffect(() => {
    if (!showDeleteConfirm) return;
    function onKeyDown(e: KeyboardEvent) {
      if (e.key === "Escape") setShowDeleteConfirm(false);
    }
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, [showDeleteConfirm]);

  const refreshProfilesAndHistory = useCallback(async () => {
    const [profs, hist] = await Promise.all([
      ipc.listSavedProfiles(),
      ipc.listActionHistory(),
    ]);
    setSavedProfiles(profs);
    setActionHistory(hist);
  }, []);

  useEffect(() => {
    void refreshProfilesAndHistory();
  }, [refreshProfilesAndHistory]);

  const loadDeviceModules = useCallback(async () => {
    if (!telemetry) return;
    setIsScanningStorage(true);
    setIsScanningBloatware(true);
    setStorageScanProgress(null);
    setProfileDiffReport(null);
    setActiveDiffSourceProfile(null);
    streamedStorageIdsRef.current = new Set();
    setStorageItems([]);
    setCheckedStorageIds(new Set());
    try {
      const [bloat, stor, gal, sec] = await Promise.all([
        ipc.scanDeviceBloatware(
          telemetry.serial,
          telemetry.oemProfile.catalogKey
        ),
        ipc.scanStorageChecklist(telemetry.serial),
        ipc.scanDeviceGallery(telemetry.serial),
        ipc.scanSecurityOverview(telemetry.serial),
      ]);

      setBloatScan(bloat);
      setCheckedBloatPackages(
        new Set(
          bloat.packages
            .filter(
              (p) =>
                p.state !== "uninstalled" &&
                p.safetyTier === "Recommended" &&
                p.defaultChecked
            )
            .map((p) => p.packageName)
        )
      );
      setEnablePrivateDns(true);

      setStorageItems(stor);
      setCheckedStorageIds((prev) => {
        const next = new Set(prev);
        stor.forEach((s) => {
          if (!streamedStorageIdsRef.current.has(s.id) && s.safeByDefault) {
            next.add(s.id);
          }
        });
        const validIds = new Set(stor.map((s) => s.id));
        return new Set(Array.from(next).filter((id) => validIds.has(id)));
      });

      setGalleryItems(gal);
      setCheckedGalleryPaths(new Set());

      setSecurityOverview(sec);
      setIncludeSecurityAudit(true);
      setActiveProfile("balanced");
    } finally {
      setIsScanningStorage(false);
      setIsScanningBloatware(false);
    }
  }, [telemetry]);

  useEffect(() => {
    const id = window.setTimeout(() => {
      loadDeviceModules();
    }, 320);
    return () => window.clearTimeout(id);
  }, [loadDeviceModules]);

  const rescanBloatware = useCallback(async () => {
    if (!telemetry) return;
    setIsScanningBloatware(true);
    try {
      const bloat = await ipc.scanDeviceBloatware(
        telemetry.serial,
        telemetry.oemProfile.catalogKey
      );
      setBloatScan(bloat);
      const selectableSet = new Set(
        bloat.packages
          .filter(
            (p) => p.state !== "uninstalled" && p.safetyTier !== "Unsafe"
          )
          .map((p) => p.packageName)
      );
      (securityOverview?.findings ?? []).forEach((f) =>
        selectableSet.add(f.packageName)
      );
      setCheckedBloatPackages((prev) => {
        return new Set(Array.from(prev).filter((pkg) => selectableSet.has(pkg)));
      });
    } finally {
      setIsScanningBloatware(false);
    }
  }, [telemetry, securityOverview]);

  const rescanSecurity = useCallback(async () => {
    if (!telemetry) return;
    setIsScanningSecurity(true);
    try {
      const sec = await ipc.scanSecurityOverview(telemetry.serial);
      setSecurityOverview(sec);
    } finally {
      setIsScanningSecurity(false);
    }
  }, [telemetry]);

  const rescanStorageAndGallery = useCallback(async () => {
    if (!telemetry) return;
    setIsScanningStorage(true);
    setStorageScanProgress(null);
    streamedStorageIdsRef.current = new Set();
    setStorageItems([]);
    setCheckedStorageIds(new Set());
    try {
      const [stor, gal] = await Promise.all([
        ipc.scanStorageChecklist(telemetry.serial),
        ipc.scanDeviceGallery(telemetry.serial),
      ]);
      setStorageItems(stor);
      setCheckedStorageIds((prev) => {
        const next = new Set(prev);
        stor.forEach((s) => {
          if (!streamedStorageIdsRef.current.has(s.id) && s.safeByDefault) {
            next.add(s.id);
          }
        });
        const validIds = new Set(stor.map((s) => s.id));
        return new Set(Array.from(next).filter((id) => validIds.has(id)));
      });
      setGalleryItems(gal);
      setCheckedGalleryPaths((prev) => {
        const valid = new Set(gal.map((g) => g.path));
        return new Set(Array.from(prev).filter((p) => valid.has(p)));
      });
    } finally {
      setIsScanningStorage(false);
    }
  }, [telemetry]);

  const handleCancelStorageScan = useCallback(() => {
    void ipc.cancelStorageScan();
  }, []);

  const selectableBloatPackages = useMemo(
    () =>
      (bloatScan?.packages ?? []).filter(
        (p) => p.state !== "uninstalled" && p.safetyTier !== "Unsafe"
      ),
    [bloatScan]
  );

  const compactBloatPreview = useMemo(() => {
    return [...selectableBloatPackages]
      .sort((a, b) => {
        const aChecked = checkedBloatPackages.has(a.packageName) ? 1 : 0;
        const bChecked = checkedBloatPackages.has(b.packageName) ? 1 : 0;
        if (bChecked !== aChecked) return bChecked - aChecked;
        return 0;
      })
      .slice(0, 8);
  }, [selectableBloatPackages, checkedBloatPackages]);

  const destructiveDeleteEntries = useMemo(() => {
    const entries: { key: string; label: string; path: string; sizeBytes: number }[] = [];
    const seenPaths = new Set<string>();

    storageItems.forEach((item) => {
      if (checkedStorageIds.has(item.id) && item.actionKind === "delete_path") {
        if (!seenPaths.has(item.path)) {
          seenPaths.add(item.path);
          entries.push({
            key: `stor-${item.id}`,
            label: item.title,
            path: item.path,
            sizeBytes: item.sizeBytes,
          });
        }
      }
    });

    galleryItems.forEach((g) => {
      if (checkedGalleryPaths.has(g.path) && !seenPaths.has(g.path)) {
        seenPaths.add(g.path);
        entries.push({
          key: `gal-${g.id}`,
          label: g.fileName,
          path: g.path,
          sizeBytes: g.sizeBytes,
        });
      }
    });

    return entries;
  }, [storageItems, checkedStorageIds, galleryItems, checkedGalleryPaths]);

  const destructiveDeleteBytes = useMemo(
    () => destructiveDeleteEntries.reduce((acc, cur) => acc + cur.sizeBytes, 0),
    [destructiveDeleteEntries]
  );

  const selectedStorageBytes = useMemo(() => {
    const checklistSum = storageItems
      .filter((i) => checkedStorageIds.has(i.id))
      .reduce((acc, cur) => acc + cur.sizeBytes, 0);
    const gallerySum = galleryItems
      .filter((g) => checkedGalleryPaths.has(g.path))
      .reduce((acc, cur) => acc + cur.sizeBytes, 0);
    return checklistSum + gallerySum;
  }, [storageItems, checkedStorageIds, galleryItems, checkedGalleryPaths]);

  const totalSelectedTasks =
    checkedBloatPackages.size +
    (enablePrivateDns ? 1 : 0) +
    checkedStorageIds.size +
    checkedGalleryPaths.size +
    (includeSecurityAudit ? 1 : 0);

  if (!telemetry) return null;

  const phoneImageSrc = resolvePhoneImage(telemetry);

  const connectionLabel =
    telemetry.transport === "usb"
      ? "Wired USB"
      : telemetry.transport === "wireless"
      ? "Wireless Wi-Fi"
      : "Demo";

  const filledTicks = Math.round(
    (Math.min(100, Math.max(0, telemetry.storage.usedPercent)) / 100) *
      STORAGE_TICK_COUNT
  );

  function openStorageModal(tab: StorageModalTab) {
    setStorageInitialTab(tab);
    setIsStorageExpanded(true);
  }

  function openBloatwareModal(tab: BloatwareModalTab) {
    setBloatwareInitialTab(tab);
    setIsBloatwareExpanded(true);
  }

  function openProfilesModal(tab: ProfilesModalTab) {
    setProfilesInitialTab(tab);
    setIsProfilesExpanded(true);
  }

  function openSecurityModal(tab: SecurityModalTab) {
    setSecurityInitialTab(tab);
    setIsSecurityExpanded(true);
  }

  function applyProfilePreset(profile: ProfileId) {
    setActiveProfile(profile);
    if (profile === "balanced") {
      setCheckedBloatPackages(
        new Set(
          selectableBloatPackages
            .filter((p) => p.safetyTier === "Recommended" && p.defaultChecked)
            .map((p) => p.packageName)
        )
      );
      setEnablePrivateDns(true);
      setCheckedStorageIds(
        new Set(storageItems.filter((s) => s.safeByDefault).map((s) => s.id))
      );
      setIncludeSecurityAudit(true);
    } else if (profile === "ad_free") {
      setCheckedBloatPackages(
        new Set(
          selectableBloatPackages
            .filter((p) => p.safetyTier === "Recommended")
            .map((p) => p.packageName)
        )
      );
      setEnablePrivateDns(true);
      setCheckedStorageIds(new Set());
      setIncludeSecurityAudit(false);
    } else if (profile === "deep_boost") {
      const deepCategories = new Set([
        "ads",
        "telemetry",
        "bloatware",
        "carrier",
        "social",
      ]);
      setCheckedBloatPackages(
        new Set(
          selectableBloatPackages
            .filter(
              (p) =>
                p.safetyTier === "Recommended" ||
                (p.safetyTier === "Advanced" && deepCategories.has(p.category))
            )
            .map((p) => p.packageName)
        )
      );
      setEnablePrivateDns(true);
      setCheckedStorageIds(
        new Set(
          storageItems
            .filter(
              (s) =>
                s.safeByDefault ||
                s.category === "media" ||
                s.category === "messenger"
            )
            .map((s) => s.id)
        )
      );
      setIncludeSecurityAudit(true);
    }
  }

  function downloadProfilePayload(
    fileName: string,
    payload: {
      name?: string;
      oemCatalog: string;
      debloatPackages: string[];
      enablePrivateDns: boolean;
      storageItemIds: string[];
      includeSecurityAudit: boolean;
    }
  ) {
    const full = {
      app: "ReKlaim",
      version: "1.0.0",
      ...payload,
    };
    const blob = new Blob([JSON.stringify(full, null, 2)], {
      type: "application/json",
    });
    const url = URL.createObjectURL(blob);
    const a = document.createElement("a");
    a.href = url;
    a.download = fileName;
    a.click();
    URL.revokeObjectURL(url);
  }

  function exportProfileJson() {
    if (!telemetry) return;
    downloadProfilePayload(
      `reklaim-profile-${telemetry.oemProfile.catalogKey}.json`,
      {
        name: `${telemetry.marketingName} clean`,
        oemCatalog: telemetry.oemProfile.catalogKey,
        debloatPackages: Array.from(checkedBloatPackages),
        enablePrivateDns,
        storageItemIds: Array.from(checkedStorageIds),
        includeSecurityAudit,
      }
    );
  }

  function exportSavedProfileJson(prof: SavedCleanupProfile) {
    const slug = prof.name
      .toLowerCase()
      .replace(/[^a-z0-9]+/g, "-")
      .replace(/^-|-$/g, "");
    downloadProfilePayload(`reklaim-profile-${slug || prof.oemCatalog}.json`, {
      name: prof.name,
      oemCatalog: prof.oemCatalog,
      debloatPackages: prof.debloatPackages,
      enablePrivateDns: prof.enablePrivateDns,
      storageItemIds: prof.storageItemIds,
      includeSecurityAudit: prof.includeSecurityAudit,
    });
  }

  async function handleInspectProfileDiff(
    profileName: string,
    packages: string[],
    sourceProfile?: SavedCleanupProfile
  ) {
    if (!telemetry) return;
    setIsDiffingProfile(true);
    setActiveDiffSourceProfile(sourceProfile ?? null);
    try {
      const diff = await ipc.diffCleanupProfile({
        serial: telemetry.serial,
        profileName,
        debloatPackages: packages,
      });
      setProfileDiffReport(diff);
    } finally {
      setIsDiffingProfile(false);
    }
  }

  function applyDiffActivePackages(
    activePackages: string[],
    sourceProfile?: SavedCleanupProfile | null
  ) {
    setCheckedBloatPackages(new Set(activePackages));
    if (sourceProfile) {
      setEnablePrivateDns(sourceProfile.enablePrivateDns);
      const validIds = new Set(storageItems.map((s) => s.id));
      const matchedIds = sourceProfile.storageItemIds.filter((id) =>
        validIds.has(id)
      );
      if (matchedIds.length > 0 || sourceProfile.storageItemIds.length === 0) {
        setCheckedStorageIds(new Set(matchedIds));
      }
      setIncludeSecurityAudit(sourceProfile.includeSecurityAudit);
    }
    setActiveProfile("custom");
  }

  function handleImportProfileFile(e: React.ChangeEvent<HTMLInputElement>) {
    const file = e.target.files?.[0];
    if (!file || !telemetry) return;
    const baseFileName = file.name.replace(/\.json$/i, "");
    const reader = new FileReader();
    reader.onload = async () => {
      try {
        const parsed = JSON.parse(String(reader.result));
        const profileName =
          typeof parsed.name === "string" && parsed.name.trim()
            ? parsed.name.trim()
            : baseFileName;

        const rawPackages: string[] = Array.isArray(parsed.debloatPackages)
          ? parsed.debloatPackages.filter(
              (pkg: unknown): pkg is string => typeof pkg === "string"
            )
          : [];

        if (typeof parsed.enablePrivateDns === "boolean") {
          setEnablePrivateDns(parsed.enablePrivateDns);
        }
        if (Array.isArray(parsed.storageItemIds)) {
          const validIds = new Set(storageItems.map((s) => s.id));
          setCheckedStorageIds(
            new Set(
              parsed.storageItemIds.filter((id: string) => validIds.has(id))
            )
          );
        }
        if (typeof parsed.includeSecurityAudit === "boolean") {
          setIncludeSecurityAudit(parsed.includeSecurityAudit);
        }

        // Diff imported .json against the connected phone and highlight/queue ONLY active/restored bloatware
        setIsDiffingProfile(true);
        openProfilesModal("diff");
        try {
          const diff = await ipc.diffCleanupProfile({
            serial: telemetry.serial,
            profileName,
            debloatPackages: rawPackages,
          });
          setProfileDiffReport(diff);
          setActiveDiffSourceProfile(null);
          setCheckedBloatPackages(new Set(diff.activeToRemovePackages));
          setActiveProfile("custom");
        } finally {
          setIsDiffingProfile(false);
        }
      } catch {
        // ignore malformed JSON
      }
    };
    reader.readAsText(file);
    e.target.value = "";
  }

  async function handleSaveCurrentProfile(name: string) {
    if (!telemetry) return;
    await ipc.saveCleanupProfile({
      name,
      oemCatalog: telemetry.oemProfile.catalogKey,
      deviceModelHint: telemetry.marketingName,
      debloatPackages: Array.from(checkedBloatPackages),
      enablePrivateDns,
      storageItemIds: Array.from(checkedStorageIds),
      includeSecurityAudit,
    });
    await refreshProfilesAndHistory();
  }

  async function handleDeleteSavedProfile(profileId: string) {
    const next = await ipc.deleteCleanupProfile(profileId);
    setSavedProfiles(next);
  }

  async function handleClearHistory() {
    await ipc.clearActionHistory();
    await Promise.all([refreshProfilesAndHistory(), rescanBloatware()]);
  }

  function handleRequestExecute() {
    if (!telemetry || totalSelectedTasks === 0 || isExecuting) return;
    if (destructiveDeleteEntries.length > 0) {
      setShowDeleteConfirm(true);
      return;
    }
    void runExecutePlan();
  }

  async function runExecutePlan() {
    if (!telemetry || totalSelectedTasks === 0 || isExecuting) return;
    setShowDeleteConfirm(false);
    setIsExecuting(true);
    try {
      const trimCaches = storageItems.some(
        (s) => checkedStorageIds.has(s.id) && s.actionKind === "trim_caches"
      );
      const allDeletePaths = destructiveDeleteEntries.map((e) => e.path);

      const report = await ipc.executeDashboardPlan({
        serial: telemetry.serial,
        debloatPackages: Array.from(checkedBloatPackages),
        enablePrivateDns,
        trimSystemCaches: trimCaches,
        deleteStoragePaths: allDeletePaths,
        runSecurityAudit: includeSecurityAudit,
        deviceName: telemetry.marketingName,
        oemCatalog: telemetry.oemProfile.catalogKey,
        estimatedReclaimedBytes: selectedStorageBytes,
      });
      setExecutionReport(report);
      setCheckedGalleryPaths(new Set());
      await Promise.all([
        refreshActiveTelemetry(),
        rescanStorageAndGallery(),
        rescanBloatware(),
        rescanSecurity(),
        refreshProfilesAndHistory(),
      ]);
    } finally {
      setIsExecuting(false);
    }
  }

  async function handleRestorePackages(packages: string[]) {
    if (!telemetry || packages.length === 0) return;
    setRestoringPackages((prev) => {
      const next = new Set(prev);
      packages.forEach((p) => next.add(p));
      return next;
    });
    try {
      await ipc.restoreBloatwarePackages({
        serial: telemetry.serial,
        packages,
      });
      await Promise.all([
        rescanBloatware(),
        refreshActiveTelemetry(),
        refreshProfilesAndHistory(),
      ]);
    } finally {
      setRestoringPackages((prev) => {
        const next = new Set(prev);
        packages.forEach((p) => next.delete(p));
        return next;
      });
    }
  }

  return (
    <div className="h-screen w-screen bg-transparent text-charcoal-900 flex flex-col overflow-hidden select-none">
      {/* Shared Fixed-Position Top Bar (Opaque Disconnect Button) */}
      <AppTopBar
        onLogoClick={openAboutPage}
        rightSlot={
          <button
            type="button"
            onClick={disconnectCurrentDevice}
            className="h-9 px-4 rounded-xl bg-paper-card hover:bg-tone-clayBg border border-paper-line hover:border-tone-clay/30 shadow-macos text-[13px] font-medium text-charcoal-900 hover:text-tone-clay transition-colors duration-150"
          >
            disconnect
          </button>
        }
      />

      {/* Full-Viewport Non-Scrolling 3-Row Layout with Solid Opaque Cards */}
      <main className="flex-1 min-h-0 px-8 pb-5 pt-0.5 overflow-hidden">
        <div className="h-full max-w-[1440px] mx-auto grid grid-cols-12 grid-rows-[auto_auto_minmax(0,1fr)] gap-3">
          {/* ==================== ROW 1: 8 COLS + 4 COLS ==================== */}

          {/* ROW 1 LEFT (8 cols): Connected Device Overview */}
          <section className="col-span-8 rounded-[20px] bg-paper-card border border-paper-line shadow-macos px-4 py-3.5 flex flex-col justify-between gap-2.5 min-h-0">
            <div className="flex items-center justify-between gap-3">
              <div className="flex items-center gap-3.5 min-w-0">
                <div className="w-12 h-14 rounded-xl bg-paper-canvas border border-paper-line p-1 flex items-center justify-center shrink-0">
                  <img
                    src={phoneImageSrc}
                    alt={telemetry.marketingName}
                    draggable={false}
                    className="max-h-full max-w-full object-contain"
                  />
                </div>
                <div className="min-w-0">
                  <div className="text-[11.5px] text-charcoal-500">
                    Connected device
                  </div>
                  <h2 className="text-[20px] font-semibold text-charcoal-900 tracking-tight leading-tight truncate">
                    {telemetry.marketingName}
                  </h2>
                </div>
              </div>

              <button
                type="button"
                onClick={refreshActiveTelemetry}
                className="h-8 px-3 rounded-xl bg-paper-canvas hover:bg-paper-subtle border border-paper-line text-[12px] font-medium text-charcoal-900 inline-flex items-center gap-1.5 transition-colors duration-150 shrink-0"
              >
                <RefreshCw
                  size={12}
                  strokeWidth={1.7}
                  className={isLoadingTelemetry ? "animate-spin" : ""}
                />
                <span>Refresh</span>
              </button>
            </div>

            {/* 4 Horizontal Stat Sub-Cards */}
            <div className="grid grid-cols-4 gap-2 tabular-nums">
              <div className="rounded-xl bg-paper-canvas border border-paper-line px-3 py-2">
                <div className="text-[11px] text-charcoal-500">Connection</div>
                <div className="mt-0.5 text-[13.5px] font-semibold text-charcoal-900 truncate">
                  {connectionLabel}
                </div>
              </div>

              <div className="rounded-xl bg-paper-canvas border border-paper-line px-3 py-2">
                <div className="text-[11px] text-charcoal-500">OS skin</div>
                <div className="mt-0.5 text-[13.5px] font-semibold text-charcoal-900 truncate">
                  {telemetry.oemProfile.skinName}
                </div>
              </div>

              <div className="rounded-xl bg-paper-canvas border border-paper-line px-3 py-2">
                <div className="text-[11px] text-charcoal-500">RAM free</div>
                <div className="mt-0.5 text-[13.5px] font-semibold text-charcoal-900">
                  {formatBytes(telemetry.memory.availableBytes)}
                </div>
              </div>

              <div className="rounded-xl bg-paper-canvas border border-paper-line px-3 py-2">
                <div className="text-[11px] text-charcoal-500">Battery</div>
                <div className="mt-0.5 text-[13.5px] font-semibold text-charcoal-900">
                  {telemetry.battery.levelPercent}%
                </div>
              </div>
            </div>

            {/* Compact 3-Column Spec Check Strip */}
            <div className="grid grid-cols-3 gap-2 text-[11.5px] text-charcoal-700 tabular-nums">
              <div className="flex items-center gap-1.5 truncate">
                <span className="w-3.5 h-3.5 rounded-full bg-paper-subtle text-charcoal-700 flex items-center justify-center shrink-0">
                  <Check size={9} strokeWidth={2.5} />
                </span>
                <span className="truncate">Model {telemetry.model}</span>
              </div>
              <div className="flex items-center gap-1.5 truncate">
                <span className="w-3.5 h-3.5 rounded-full bg-paper-subtle text-charcoal-700 flex items-center justify-center shrink-0">
                  <Check size={9} strokeWidth={2.5} />
                </span>
                <span className="truncate">
                  Android {telemetry.androidVersion} (SDK {telemetry.sdkInt})
                </span>
              </div>
              <div className="flex items-center gap-1.5 truncate">
                <span className="w-3.5 h-3.5 rounded-full bg-paper-subtle text-charcoal-700 flex items-center justify-center shrink-0">
                  <Check size={9} strokeWidth={2.5} />
                </span>
                <span className="truncate">
                  {formatBytes(telemetry.storage.freeBytes)} free of{" "}
                  {formatBytes(telemetry.storage.totalBytes)}
                </span>
              </div>
            </div>
          </section>

          {/* ROW 1 RIGHT (4 cols): Queued Summary & Circular Execute Button */}
          <section className="col-span-4 rounded-[20px] bg-paper-card border border-paper-line shadow-macos px-4 py-3.5 flex flex-col justify-between gap-2 min-h-0">
            <div className="flex items-center justify-between gap-2">
              <div>
                <div className="text-[11.5px] text-charcoal-500">
                  Queued tasks
                </div>
                <div className="text-[21px] font-semibold text-charcoal-900 tracking-tight leading-tight tabular-nums">
                  {formatBytes(selectedStorageBytes)}
                </div>
              </div>

              <span className="h-7 px-2.5 rounded-lg bg-paper-canvas border border-paper-line text-[11.5px] font-medium text-charcoal-900 inline-flex items-center tabular-nums">
                {totalSelectedTasks} queued
              </span>
            </div>

            <div className="flex items-center justify-between gap-4">
              <dl className="flex-1 space-y-1 text-[12px] tabular-nums">
                <div className="flex items-center justify-between text-charcoal-500">
                  <dt>Bloatware & DNS</dt>
                  <dd className="font-medium text-charcoal-900">
                    {checkedBloatPackages.size + (enablePrivateDns ? 1 : 0)}
                  </dd>
                </div>
                <div className="flex items-center justify-between text-charcoal-500">
                  <dt>Files & caches</dt>
                  <dd className="font-medium text-charcoal-900">
                    {checkedStorageIds.size}
                  </dd>
                </div>
                <div className="flex items-center justify-between text-charcoal-500">
                  <dt>Gallery media</dt>
                  <dd className="font-medium text-charcoal-900">
                    {checkedGalleryPaths.size}
                  </dd>
                </div>
              </dl>

              <button
                type="button"
                disabled={totalSelectedTasks === 0 || isExecuting}
                onClick={handleRequestExecute}
                aria-label="Execute selected features"
                className="w-20 h-20 rounded-full bg-charcoal-900 hover:bg-charcoal-800 active:scale-[0.97] disabled:opacity-35 text-paper-canvas shadow-macos-knob flex flex-col items-center justify-center gap-0.5 transition-[background-color,transform,opacity] duration-150 shrink-0"
              >
                {isExecuting ? (
                  <RefreshCw size={16} strokeWidth={1.8} className="animate-spin" />
                ) : (
                  <Play size={16} strokeWidth={1.8} className="ml-0.5" />
                )}
                <span className="text-[11.5px] font-medium tracking-tight">
                  {isExecuting ? "running" : "execute"}
                </span>
              </button>
            </div>
          </section>

          {/* ==================== ROW 2: 6 COLS + 6 COLS ==================== */}

          {/* ROW 2 LEFT (6 cols): Storage & Cleaner + Gallery (Entire Card Clickable, No Buttons) */}
          <section
            role="button"
            tabIndex={0}
            onClick={() => openStorageModal("all")}
            onKeyDown={(e) => {
              if (e.key === "Enter" || e.key === " ") openStorageModal("all");
            }}
            style={{
              transform: isStorageExpanded
                ? "translate3d(-24px, 6px, 0) scale(0.95) rotate(-2.2deg)"
                : "translate3d(0, 0, 0) scale(1) rotate(0deg)",
              opacity: isStorageExpanded ? 0.4 : 1,
              transition:
                "transform 460ms cubic-bezier(0.22, 1, 0.36, 1), opacity 340ms ease",
            }}
            className="col-span-6 rounded-[20px] bg-paper-card hover:bg-paper-canvas/60 border border-paper-line hover:border-paper-lineStrong shadow-macos px-5 py-4 flex flex-col justify-between gap-3 cursor-pointer will-change-transform min-h-0"
          >
            <div>
              <div className="text-[11.5px] text-charcoal-500">
                Storage & cleaner
              </div>
              <div className="mt-1 flex items-baseline gap-1.5 tabular-nums">
                <span className="text-[24px] font-semibold text-charcoal-900 tracking-tight leading-none">
                  {formatBytes(telemetry.storage.usedBytes)}
                </span>
                <span className="text-[13px] text-charcoal-500">
                  of {formatBytes(telemetry.storage.totalBytes)}
                </span>
              </div>
            </div>

            <div className="space-y-2">
              <div className="flex items-center justify-between h-5">
                {Array.from({ length: STORAGE_TICK_COUNT }, (_, idx) => {
                  const isFilled = idx < filledTicks;
                  return (
                    <span
                      key={idx}
                      className={`w-[5px] h-full rounded-full ${
                        isFilled ? "bg-charcoal-900" : "bg-paper-subtle"
                      }`}
                    />
                  );
                })}
              </div>
              <div className="text-[12px] text-charcoal-500 tabular-nums">
                {formatPercent(telemetry.storage.usedPercent)} used ·{" "}
                {checkedStorageIds.size + checkedGalleryPaths.size} items (
                {formatBytes(selectedStorageBytes)}) selected
              </div>
            </div>
          </section>

          {/* ROW 2 RIGHT (6 cols): Cleanup Profiles & History (Entire Card Clickable to Slide Open) */}
          <section
            role="button"
            tabIndex={0}
            onClick={() => openProfilesModal("profiles")}
            onKeyDown={(e) => {
              if (
                e.target === e.currentTarget &&
                (e.key === "Enter" || e.key === " ")
              ) {
                e.preventDefault();
                openProfilesModal("profiles");
              }
            }}
            style={{
              transform: isProfilesExpanded
                ? "translate3d(-24px, 6px, 0) scale(0.95) rotate(-2.2deg)"
                : "translate3d(0, 0, 0) scale(1) rotate(0deg)",
              opacity: isProfilesExpanded ? 0.4 : 1,
              transition:
                "transform 460ms cubic-bezier(0.22, 1, 0.36, 1), opacity 340ms ease",
            }}
            className="col-span-6 rounded-[20px] bg-paper-card hover:bg-paper-canvas/60 border border-paper-line hover:border-paper-lineStrong shadow-macos px-4 py-3.5 flex flex-col justify-between gap-2 cursor-pointer will-change-transform min-h-0"
          >
            <div className="flex items-center justify-between border-b border-paper-line pb-2">
              <div className="flex items-center gap-2">
                <span className="text-[12.5px] font-medium text-charcoal-900 relative after:content-[''] after:absolute after:left-0 after:right-0 after:-bottom-[9px] after:h-[2px] after:bg-charcoal-900">
                  Cleanup profiles
                </span>
                {(savedProfiles.length > 0 || actionHistory.length > 0) && (
                  <span className="text-[11px] text-charcoal-400 tabular-nums">
                    {savedProfiles.length} saved · {actionHistory.length} runs
                  </span>
                )}
              </div>

              <div className="flex items-center gap-1.5">
                <button
                  type="button"
                  onClick={(e) => {
                    e.stopPropagation();
                    exportProfileJson();
                  }}
                  className="h-6 px-2 rounded-lg bg-paper-canvas hover:bg-paper-subtle border border-paper-line text-[11px] font-medium text-charcoal-800 inline-flex items-center gap-1 transition-colors duration-150"
                >
                  <Download size={11} strokeWidth={1.7} />
                  <span>export</span>
                </button>
                <button
                  type="button"
                  onClick={(e) => {
                    e.stopPropagation();
                    fileInputRef.current?.click();
                  }}
                  className="h-6 px-2 rounded-lg bg-paper-canvas hover:bg-paper-subtle border border-paper-line text-[11px] font-medium text-charcoal-800 inline-flex items-center gap-1 transition-colors duration-150"
                >
                  <Upload size={11} strokeWidth={1.7} />
                  <span>import</span>
                </button>
                <input
                  ref={fileInputRef}
                  type="file"
                  accept="application/json,.json"
                  onClick={(e) => e.stopPropagation()}
                  onChange={handleImportProfileFile}
                  className="hidden"
                />
              </div>
            </div>

            <div className="space-y-1.5">
              {(
                [
                  ["balanced", "Balanced clean", "100%", Sparkles, "Ads + safe caches"],
                  ["ad_free", "OEM ad-free", "76%", Sliders, "OEM ads + Private DNS"],
                  ["deep_boost", "Low-RAM boost", "58%", Layers, "Full bloat + media caches"],
                ] as const
              ).map(([id, label, widthPct, Icon, meta]) => {
                const active = activeProfile === id;
                return (
                  <button
                    key={id}
                    type="button"
                    onClick={(e) => {
                      e.stopPropagation();
                      applyProfilePreset(id);
                    }}
                    className="w-full relative h-8 rounded-xl bg-paper-canvas hover:bg-paper-subtle border border-paper-line overflow-hidden flex items-center justify-between px-3 text-[12.5px] transition-colors duration-150"
                  >
                    <span
                      style={{ width: widthPct }}
                      className={`absolute inset-y-0 left-0 rounded-xl transition-colors duration-150 ${
                        active ? "bg-paper-strong" : "bg-paper-subtle"
                      }`}
                    />
                    <span className="relative z-10 flex items-center gap-2 font-medium text-charcoal-900">
                      <Icon size={13} strokeWidth={1.7} className="text-charcoal-700" />
                      <span>{label}</span>
                    </span>
                    <span className="relative z-10 text-[11.5px] font-medium text-charcoal-500">
                      {active ? "Active" : meta}
                    </span>
                  </button>
                );
              })}
            </div>
          </section>

          {/* ==================== ROW 3: 6 COLS + 6 COLS (FILLS REMAINING VIEWPORT) ==================== */}

          {/* ROW 3 LEFT (6 cols): Bloatware & Ads (Entire Card Clickable to Slide Open) */}
          <section
            role="button"
            tabIndex={0}
            onClick={() => openBloatwareModal("all")}
            onKeyDown={(e) => {
              if (e.target === e.currentTarget && (e.key === "Enter" || e.key === " ")) {
                e.preventDefault();
                openBloatwareModal("all");
              }
            }}
            style={{
              transform: isBloatwareExpanded
                ? "translate3d(-24px, 6px, 0) scale(0.95) rotate(-2.2deg)"
                : "translate3d(0, 0, 0) scale(1) rotate(0deg)",
              opacity: isBloatwareExpanded ? 0.4 : 1,
              transition:
                "transform 460ms cubic-bezier(0.22, 1, 0.36, 1), opacity 340ms ease",
            }}
            className="col-span-6 rounded-[20px] bg-paper-card hover:bg-paper-canvas/60 border border-paper-line hover:border-paper-lineStrong shadow-macos px-4 py-3.5 flex flex-col gap-2 cursor-pointer will-change-transform min-h-0 overflow-hidden"
          >
            <div className="flex items-center justify-between shrink-0">
              <h3 className="text-[14.5px] font-semibold text-charcoal-900">
                Bloatware & ads
              </h3>
              <span className="text-[11.5px] text-charcoal-500 tabular-nums">
                {checkedBloatPackages.size + (enablePrivateDns ? 1 : 0)} active
                {bloatScan && bloatScan.restorableCount > 0
                  ? ` · ${bloatScan.restorableCount} restorable`
                  : ""}
              </span>
            </div>

            <div className="flex-1 min-h-0 overflow-y-auto space-y-1.5 pr-0.5">
              <div className="rounded-xl bg-paper-canvas border border-paper-line px-3.5 py-2 flex items-center justify-between gap-3">
                <div className="flex items-center gap-2.5 min-w-0">
                  <Globe size={15} strokeWidth={1.6} className="text-charcoal-700 shrink-0" />
                  <div className="min-w-0">
                    <div className="text-[12.5px] font-medium text-charcoal-900 truncate">
                      Private DNS ad-guard
                    </div>
                    <div className="text-[11px] text-charcoal-500 truncate">
                      dns.adguard-dns.com
                    </div>
                  </div>
                </div>

                <button
                  type="button"
                  role="switch"
                  aria-checked={enablePrivateDns}
                  aria-label="Toggle Private DNS ad-guard"
                  onClick={(e) => {
                    e.stopPropagation();
                    setEnablePrivateDns((v) => !v);
                    setActiveProfile("custom");
                  }}
                  className={`w-9 h-5 rounded-full p-0.5 flex items-center shrink-0 transition-colors duration-150 ${
                    enablePrivateDns
                      ? "bg-charcoal-900 justify-end"
                      : "bg-paper-strong justify-start"
                  }`}
                >
                  <span className="w-4 h-4 rounded-full bg-paper-card shadow-macos-pill" />
                </button>
              </div>

              {compactBloatPreview.map((item) => {
                const isChecked = checkedBloatPackages.has(item.packageName);
                return (
                  <div
                    key={item.packageName}
                    className="rounded-xl bg-paper-canvas border border-paper-line px-3.5 py-2 flex items-center justify-between gap-3"
                  >
                    <div className="flex items-center gap-2.5 min-w-0">
                      <AppWindow
                        size={15}
                        strokeWidth={1.6}
                        className="text-charcoal-700 shrink-0"
                      />
                      <div className="min-w-0">
                        <div className="text-[12.5px] font-medium text-charcoal-900 truncate">
                          {item.label}
                        </div>
                        <div className="text-[11px] text-charcoal-500 truncate">
                          {item.packageName}
                        </div>
                      </div>
                    </div>

                    <button
                      type="button"
                      role="switch"
                      aria-checked={isChecked}
                      aria-label={`Toggle ${item.label}`}
                      onClick={(e) => {
                        e.stopPropagation();
                        setCheckedBloatPackages((prev) => {
                          const next = new Set(prev);
                          if (next.has(item.packageName)) next.delete(item.packageName);
                          else next.add(item.packageName);
                          return next;
                        });
                        setActiveProfile("custom");
                      }}
                      className={`w-9 h-5 rounded-full p-0.5 flex items-center shrink-0 transition-colors duration-150 ${
                        isChecked
                          ? "bg-charcoal-900 justify-end"
                          : "bg-paper-strong justify-start"
                      }`}
                    >
                      <span className="w-4 h-4 rounded-full bg-paper-card shadow-macos-pill" />
                    </button>
                  </div>
                );
              })}
            </div>
          </section>

          {/* ROW 3 RIGHT (6 cols): Security Auditor (Entire Card Clickable to Slide Open) */}
          <section
            role="button"
            tabIndex={0}
            onClick={() => openSecurityModal("all")}
            onKeyDown={(e) => {
              if (
                e.target === e.currentTarget &&
                (e.key === "Enter" || e.key === " ")
              ) {
                e.preventDefault();
                openSecurityModal("all");
              }
            }}
            style={{
              transform: isSecurityExpanded
                ? "translate3d(-24px, 6px, 0) scale(0.95) rotate(-2.2deg)"
                : "translate3d(0, 0, 0) scale(1) rotate(0deg)",
              opacity: isSecurityExpanded ? 0.4 : 1,
              transition:
                "transform 460ms cubic-bezier(0.22, 1, 0.36, 1), opacity 340ms ease",
            }}
            className="col-span-6 rounded-[20px] bg-paper-card hover:bg-paper-canvas/60 border border-paper-line hover:border-paper-lineStrong shadow-macos px-4 py-3.5 flex flex-col gap-2 cursor-pointer will-change-transform min-h-0 overflow-hidden"
          >
            <div className="flex items-center justify-between shrink-0">
              <h3 className="text-[14.5px] font-semibold text-charcoal-900">
                Security auditor
              </h3>
              <span className="text-[11.5px] text-charcoal-500 tabular-nums">
                {securityOverview?.totalUserApps ?? 0} apps
                {securityOverview && securityOverview.highRiskCount > 0
                  ? ` · ${securityOverview.highRiskCount} high risk`
                  : ""}
              </span>
            </div>

            <div className="flex-1 min-h-0 overflow-y-auto space-y-1.5 pr-0.5">
              <div className="rounded-xl bg-paper-canvas border border-paper-line px-3.5 py-2 flex items-center justify-between gap-3">
                <div className="flex items-center gap-2.5 min-w-0">
                  <ShieldCheck size={15} strokeWidth={1.6} className="text-tone-sage shrink-0" />
                  <div className="min-w-0">
                    <div className="text-[12.5px] font-medium text-charcoal-900 truncate">
                      Offline sideload & permission scan
                    </div>
                    <div className="text-[11px] text-charcoal-500 tabular-nums">
                      {securityOverview?.sideloadedCount ?? 0} non-store installs detected
                    </div>
                  </div>
                </div>

                <button
                  type="button"
                  onClick={(e) => {
                    e.stopPropagation();
                    setIncludeSecurityAudit((v) => !v);
                    setActiveProfile("custom");
                  }}
                  className={`h-7 px-2.5 rounded-lg border text-[11.5px] font-medium shrink-0 transition-colors duration-150 ${
                    includeSecurityAudit
                      ? "bg-charcoal-900 border-charcoal-900 text-paper-canvas"
                      : "bg-paper-card hover:bg-paper-subtle border-paper-line text-charcoal-900"
                  }`}
                >
                  {includeSecurityAudit ? "Enabled" : "Enable"}
                </button>
              </div>

              {securityOverview && securityOverview.findings.length > 0 ? (
                securityOverview.findings.slice(0, 3).map((f) => (
                  <div
                    key={f.packageName}
                    className="rounded-xl bg-paper-canvas border border-paper-line px-3.5 py-2 flex items-center justify-between gap-3"
                  >
                    <div className="min-w-0">
                      <div className="text-[12.5px] font-medium text-charcoal-900 truncate">
                        {f.packageName}
                      </div>
                      <div className="text-[11px] text-charcoal-500 truncate">
                        {f.riskNote}
                      </div>
                    </div>

                    <span
                      className={`h-6 px-2 rounded-lg text-[11px] font-medium inline-flex items-center shrink-0 ${
                        f.severity === "high"
                          ? "bg-tone-clayBg text-tone-clay"
                          : f.severity === "review"
                          ? "bg-tone-ochreBg text-tone-ochre"
                          : "bg-paper-subtle border border-paper-line text-charcoal-700"
                      }`}
                    >
                      {f.severity === "high"
                        ? "High risk"
                        : f.severity === "review"
                        ? "Review"
                        : "Sideloaded"}
                    </span>
                  </div>
                ))
              ) : (
                <div className="rounded-xl bg-paper-canvas border border-paper-line px-3.5 py-2 flex items-center justify-between gap-3">
                  <div className="min-w-0">
                    <div className="text-[12.5px] font-medium text-charcoal-900">
                      Installer verification
                    </div>
                    <div className="text-[11px] text-charcoal-500">
                      All user apps verified from official store
                    </div>
                  </div>
                  <span className="h-6 px-2 rounded-lg bg-tone-sageBg text-tone-sage text-[11px] font-medium inline-flex items-center shrink-0">
                    Verified
                  </span>
                </div>
              )}
            </div>
          </section>
        </div>
      </main>

      {/* Off-Screen Sweeping Bigger Storage & Device Gallery Card */}
      <StorageExpandedModal
        open={isStorageExpanded}
        initialTab={storageInitialTab}
        serial={telemetry.serial}
        onClose={() => setIsStorageExpanded(false)}
        items={storageItems}
        checkedIds={checkedStorageIds}
        onToggleItem={(id) => {
          setCheckedStorageIds((prev) => {
            const next = new Set(prev);
            if (next.has(id)) next.delete(id);
            else next.add(id);
            return next;
          });
          setActiveProfile("custom");
        }}
        onSelectSafeOnly={() => {
          setCheckedStorageIds(
            new Set(storageItems.filter((s) => s.safeByDefault).map((s) => s.id))
          );
          setActiveProfile("custom");
        }}
        onClearAll={() => {
          setCheckedStorageIds(new Set());
          setActiveProfile("custom");
        }}
        galleryItems={galleryItems}
        checkedGalleryPaths={checkedGalleryPaths}
        onToggleGalleryPath={(path) => {
          setCheckedGalleryPaths((prev) => {
            const next = new Set(prev);
            if (next.has(path)) next.delete(path);
            else next.add(path);
            return next;
          });
          setActiveProfile("custom");
        }}
        onSelectVisibleGallery={(paths) => {
          setCheckedGalleryPaths((prev) => {
            const next = new Set(prev);
            paths.forEach((p) => next.add(p));
            return next;
          });
          setActiveProfile("custom");
        }}
        onClearGallery={() => {
          setCheckedGalleryPaths(new Set());
          setActiveProfile("custom");
        }}
        onRescan={rescanStorageAndGallery}
        onCancelScan={handleCancelStorageScan}
        isScanning={isScanningStorage}
        scanProgress={storageScanProgress}
      />

      {/* Off-Screen Sweeping Bigger Bloatware & One-Click Restore Card */}
      <BloatwareExpandedModal
        open={isBloatwareExpanded}
        initialTab={bloatwareInitialTab}
        onClose={() => setIsBloatwareExpanded(false)}
        scan={bloatScan}
        checkedPackages={checkedBloatPackages}
        onTogglePackage={(pkg) => {
          setCheckedBloatPackages((prev) => {
            const next = new Set(prev);
            if (next.has(pkg)) next.delete(pkg);
            else next.add(pkg);
            return next;
          });
          setActiveProfile("custom");
        }}
        enablePrivateDns={enablePrivateDns}
        onTogglePrivateDns={() => {
          setEnablePrivateDns((v) => !v);
          setActiveProfile("custom");
        }}
        onSelectSafeOnly={() => {
          setCheckedBloatPackages(
            new Set(
              selectableBloatPackages
                .filter(
                  (p) => p.safetyTier === "Recommended" && p.defaultChecked
                )
                .map((p) => p.packageName)
            )
          );
          setActiveProfile("custom");
        }}
        onClearAll={() => {
          setCheckedBloatPackages(new Set());
          setActiveProfile("custom");
        }}
        onRestorePackages={handleRestorePackages}
        restoringPackages={restoringPackages}
        onRescan={rescanBloatware}
        isScanning={isScanningBloatware}
      />

      {/* Off-Screen Sweeping Bigger Cleanup Profiles, OS-Update Diff & Undo History Card */}
      <ProfilesExpandedModal
        open={isProfilesExpanded}
        initialTab={profilesInitialTab}
        onClose={() => setIsProfilesExpanded(false)}
        currentSerial={telemetry.serial}
        currentDeviceName={telemetry.marketingName}
        bloatScan={bloatScan}
        savedProfiles={savedProfiles}
        onSaveCurrentProfile={handleSaveCurrentProfile}
        onDeleteSavedProfile={handleDeleteSavedProfile}
        onExportSavedProfile={exportSavedProfileJson}
        onExportCurrentJson={exportProfileJson}
        onTriggerImportJson={() => fileInputRef.current?.click()}
        diffReport={profileDiffReport}
        isDiffing={isDiffingProfile}
        onInspectProfileDiff={handleInspectProfileDiff}
        onQueueDiffActivePackages={applyDiffActivePackages}
        activeDiffSourceProfile={activeDiffSourceProfile}
        actionHistory={actionHistory}
        onUndoPackages={async (pkgs) => {
          await handleRestorePackages(pkgs);
          await rescanSecurity();
        }}
        restoringPackages={restoringPackages}
        onClearHistory={handleClearHistory}
      />

      {/* Off-Screen Sweeping Bigger Offline Security Auditor & APK SHA-256 Sheet */}
      <SecurityExpandedModal
        open={isSecurityExpanded}
        initialTab={securityInitialTab}
        serial={telemetry.serial}
        onClose={() => setIsSecurityExpanded(false)}
        overview={securityOverview}
        isScanning={isScanningSecurity}
        onRescan={() => void rescanSecurity()}
        queuedRemovalPackages={checkedBloatPackages}
        onToggleQueueRemoval={(pkg) => {
          setCheckedBloatPackages((prev) => {
            const next = new Set(prev);
            if (next.has(pkg)) next.delete(pkg);
            else next.add(pkg);
            return next;
          });
          setActiveProfile("custom");
        }}
      />

      {/* Explicit Destructive Storage & Gallery Deletion Confirmation Dialog */}
      {showDeleteConfirm && (
        <div
          className="fixed inset-0 z-50 bg-charcoal-900/25 backdrop-blur-[2px] flex items-center justify-center p-6"
          onClick={() => setShowDeleteConfirm(false)}
        >
          <div
            className="w-full max-w-[480px] rounded-[26px] bg-paper-card border border-paper-lineStrong shadow-macos-sheet p-6 space-y-4"
            onClick={(e) => e.stopPropagation()}
          >
            <div className="flex items-start justify-between gap-4">
              <div className="flex items-center gap-3 min-w-0">
                <div className="w-9 h-9 rounded-xl bg-tone-clayBg text-tone-clay flex items-center justify-center shrink-0">
                  <AlertTriangle size={17} strokeWidth={1.8} />
                </div>
                <div className="min-w-0">
                  <h3 className="text-[16px] font-semibold text-charcoal-900 leading-snug">
                    Delete {destructiveDeleteEntries.length}{" "}
                    {destructiveDeleteEntries.length === 1 ? "item" : "items"}{" "}
                    permanently?
                  </h3>
                  <div className="text-[12.5px] text-charcoal-500 tabular-nums">
                    {formatBytes(destructiveDeleteBytes)} will be permanently
                    removed from device storage
                  </div>
                </div>
              </div>

              <button
                type="button"
                onClick={() => setShowDeleteConfirm(false)}
                className="w-7 h-7 rounded-full bg-paper-subtle hover:bg-paper-strong text-charcoal-500 hover:text-charcoal-900 flex items-center justify-center shrink-0"
              >
                <X size={14} strokeWidth={1.8} />
              </button>
            </div>

            <div className="rounded-2xl bg-paper-canvas border border-paper-line divide-y divide-paper-line max-h-[34vh] overflow-y-auto">
              {destructiveDeleteEntries.map((entry) => (
                <div
                  key={entry.key}
                  className="px-3.5 py-2.5 flex items-center justify-between gap-3 text-[12px]"
                >
                  <div className="min-w-0">
                    <div className="font-medium text-charcoal-900 truncate">
                      {entry.label}
                    </div>
                    <div className="text-[11px] text-charcoal-400 truncate">
                      {entry.path}
                    </div>
                  </div>
                  <span className="font-medium text-charcoal-700 tabular-nums shrink-0">
                    {entry.sizeBytes === 0
                      ? "empty"
                      : formatBytes(entry.sizeBytes)}
                  </span>
                </div>
              ))}
            </div>

            <div className="flex items-center justify-end gap-2 pt-1">
              <button
                type="button"
                onClick={() => setShowDeleteConfirm(false)}
                className="h-9 px-4 rounded-xl bg-paper-subtle hover:bg-paper-strong text-[12.5px] font-medium text-charcoal-800 transition-colors duration-150"
              >
                cancel
              </button>
              <button
                type="button"
                onClick={() => void runExecutePlan()}
                className="h-9 px-4 rounded-xl bg-tone-clay hover:opacity-90 text-[12.5px] font-medium text-paper-card transition-opacity duration-150 tabular-nums"
              >
                delete {destructiveDeleteEntries.length} & execute
              </button>
            </div>
          </div>
        </div>
      )}

      {/* Opaque Execution Summary Sheet */}
      {executionReport && (
        <div
          className="fixed inset-0 z-50 bg-charcoal-900/20 backdrop-blur-[2px] flex items-center justify-center p-6"
          onClick={() => setExecutionReport(null)}
        >
          <div
            className="w-full max-w-[460px] max-h-[78vh] overflow-y-auto rounded-[26px] bg-paper-card border border-paper-lineStrong shadow-macos-sheet p-6 space-y-4"
            onClick={(e) => e.stopPropagation()}
          >
            <div className="flex items-center justify-between gap-4">
              <div className="flex items-center gap-2.5">
                <CheckCircle2 size={18} strokeWidth={1.7} className="text-tone-sage" />
                <span className="text-[16px] font-medium text-charcoal-900 tabular-nums">
                  {executionReport.succeededCount} / {executionReport.totalRequested}{" "}
                  completed
                </span>
              </div>
              <button
                type="button"
                onClick={() => setExecutionReport(null)}
                className="w-7 h-7 rounded-full bg-paper-subtle hover:bg-paper-strong text-charcoal-500 hover:text-charcoal-900 flex items-center justify-center"
              >
                <X size={14} strokeWidth={1.8} />
              </button>
            </div>

            <div className="rounded-2xl bg-paper-canvas border border-paper-line divide-y divide-paper-line max-h-[46vh] overflow-y-auto">
              {executionReport.steps.map((step, idx) => (
                <div
                  key={`${step.label}-${idx}`}
                  className="px-3.5 py-2.5 flex items-center justify-between gap-3 text-[12.5px]"
                >
                  <span className="font-medium text-charcoal-900 truncate">
                    {step.label}
                  </span>
                  {!step.success && (
                    <span className="px-1.5 py-0.5 rounded bg-tone-clayBg text-tone-clay text-[10px] font-medium shrink-0">
                      skipped
                    </span>
                  )}
                </div>
              ))}
            </div>
          </div>
        </div>
      )}
    </div>
  );
}
