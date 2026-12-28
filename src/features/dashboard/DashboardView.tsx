import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import {
  AppWindow,
  Check,
  CheckCircle2,
  ChevronRight,
  Download,
  Globe,
  Maximize2,
  Play,
  RefreshCw,
  ShieldCheck,
  Upload,
  X,
} from "lucide-react";
import { AppTopBar } from "../../components/AppTopBar";
import { formatBytes, formatPercent } from "../../lib/format";
import { ipc } from "../../lib/ipc";
import { resolvePhoneImage } from "../../lib/phoneImage";
import { useAppStore } from "../../store/AppContext";
import type {
  BloatPresetItem,
  ExecutePlanReport,
  SecurityOverview,
  StorageChecklistItem,
} from "../../types/device";
import { StorageExpandedModal } from "./StorageExpandedModal";

type ProfileId = "balanced" | "ad_free" | "deep_boost" | "custom";

export function DashboardView() {
  const {
    telemetry,
    isLoadingTelemetry,
    refreshActiveTelemetry,
    disconnectCurrentDevice,
    openAboutPage,
  } = useAppStore();

  const [bloatPresets, setBloatPresets] = useState<BloatPresetItem[]>([]);
  const [checkedBloatPackages, setCheckedBloatPackages] = useState<Set<string>>(
    new Set()
  );
  const [enablePrivateDns, setEnablePrivateDns] = useState(true);

  const [storageItems, setStorageItems] = useState<StorageChecklistItem[]>([]);
  const [checkedStorageIds, setCheckedStorageIds] = useState<Set<string>>(
    new Set()
  );
  const [isScanningStorage, setIsScanningStorage] = useState(false);
  const [isStorageExpanded, setIsStorageExpanded] = useState(false);

  const [activeProfile, setActiveProfile] = useState<ProfileId>("balanced");

  const [securityOverview, setSecurityOverview] =
    useState<SecurityOverview | null>(null);
  const [includeSecurityAudit, setIncludeSecurityAudit] = useState(true);

  const [isExecuting, setIsExecuting] = useState(false);
  const [executionReport, setExecutionReport] =
    useState<ExecutePlanReport | null>(null);

  const fileInputRef = useRef<HTMLInputElement | null>(null);

  const loadDeviceModules = useCallback(async () => {
    if (!telemetry) return;
    setIsScanningStorage(true);
    try {
      const [presets, stor, sec] = await Promise.all([
        ipc.getOemBloatPresets(telemetry.oemProfile.catalogKey),
        ipc.scanStorageChecklist(telemetry.serial),
        ipc.scanSecurityOverview(telemetry.serial),
      ]);

      setBloatPresets(presets);
      setCheckedBloatPackages(
        new Set(presets.filter((p) => p.defaultChecked).map((p) => p.packageName))
      );
      setEnablePrivateDns(true);

      setStorageItems(stor);
      setCheckedStorageIds(
        new Set(stor.filter((s) => s.safeByDefault).map((s) => s.id))
      );

      setSecurityOverview(sec);
      setIncludeSecurityAudit(true);
      setActiveProfile("balanced");
    } finally {
      setIsScanningStorage(false);
    }
  }, [telemetry]);

  useEffect(() => {
    // Defer initial background module scan slightly so entering page transitions never contend for main thread
    const id = window.setTimeout(() => {
      loadDeviceModules();
    }, 320);
    return () => window.clearTimeout(id);
  }, [loadDeviceModules]);

  const rescanStorageOnly = useCallback(async () => {
    if (!telemetry) return;
    setIsScanningStorage(true);
    try {
      const stor = await ipc.scanStorageChecklist(telemetry.serial);
      setStorageItems(stor);
      setCheckedStorageIds(
        new Set(stor.filter((s) => s.safeByDefault).map((s) => s.id))
      );
    } finally {
      setIsScanningStorage(false);
    }
  }, [telemetry]);

  const selectedStorageBytes = useMemo(() => {
    return storageItems
      .filter((i) => checkedStorageIds.has(i.id))
      .reduce((acc, cur) => acc + cur.sizeBytes, 0);
  }, [storageItems, checkedStorageIds]);

  const totalFoundStorageBytes = useMemo(() => {
    return storageItems.reduce((acc, cur) => acc + cur.sizeBytes, 0);
  }, [storageItems]);

  const totalSelectedTasks =
    checkedBloatPackages.size +
    (enablePrivateDns ? 1 : 0) +
    checkedStorageIds.size +
    (includeSecurityAudit ? 1 : 0);

  if (!telemetry) return null;

  const phoneImageSrc = resolvePhoneImage(telemetry);

  const connectionLabel =
    telemetry.transport === "usb"
      ? "Wired USB"
      : telemetry.transport === "wireless"
      ? "Wireless Wi-Fi"
      : "Demo";

  function applyProfilePreset(profile: ProfileId) {
    setActiveProfile(profile);
    if (profile === "balanced") {
      setCheckedBloatPackages(
        new Set(
          bloatPresets.filter((p) => p.defaultChecked).map((p) => p.packageName)
        )
      );
      setEnablePrivateDns(true);
      setCheckedStorageIds(
        new Set(storageItems.filter((s) => s.safeByDefault).map((s) => s.id))
      );
      setIncludeSecurityAudit(true);
    } else if (profile === "ad_free") {
      setCheckedBloatPackages(new Set(bloatPresets.map((p) => p.packageName)));
      setEnablePrivateDns(true);
      setCheckedStorageIds(new Set());
      setIncludeSecurityAudit(false);
    } else if (profile === "deep_boost") {
      setCheckedBloatPackages(new Set(bloatPresets.map((p) => p.packageName)));
      setEnablePrivateDns(true);
      setCheckedStorageIds(
        new Set(
          storageItems
            .filter((s) => s.safeByDefault || s.category === "media")
            .map((s) => s.id)
        )
      );
      setIncludeSecurityAudit(true);
    }
  }

  function exportProfileJson() {
    if (!telemetry) return;
    const payload = {
      app: "ReKlaim",
      version: "0.1.0",
      oemCatalog: telemetry.oemProfile.catalogKey,
      debloatPackages: Array.from(checkedBloatPackages),
      enablePrivateDns,
      storageItemIds: Array.from(checkedStorageIds),
      includeSecurityAudit,
    };
    const blob = new Blob([JSON.stringify(payload, null, 2)], {
      type: "application/json",
    });
    const url = URL.createObjectURL(blob);
    const a = document.createElement("a");
    a.href = url;
    a.download = `reklaim-profile-${telemetry.oemProfile.catalogKey}.json`;
    a.click();
    URL.revokeObjectURL(url);
  }

  function handleImportProfileFile(e: React.ChangeEvent<HTMLInputElement>) {
    const file = e.target.files?.[0];
    if (!file) return;
    const reader = new FileReader();
    reader.onload = () => {
      try {
        const parsed = JSON.parse(String(reader.result));
        if (Array.isArray(parsed.debloatPackages)) {
          setCheckedBloatPackages(new Set(parsed.debloatPackages));
        }
        if (typeof parsed.enablePrivateDns === "boolean") {
          setEnablePrivateDns(parsed.enablePrivateDns);
        }
        if (Array.isArray(parsed.storageItemIds)) {
          const validIds = new Set(storageItems.map((s) => s.id));
          setCheckedStorageIds(
            new Set(parsed.storageItemIds.filter((id: string) => validIds.has(id)))
          );
        }
        if (typeof parsed.includeSecurityAudit === "boolean") {
          setIncludeSecurityAudit(parsed.includeSecurityAudit);
        }
        setActiveProfile("custom");
      } catch {
        // ignore malformed JSON
      }
    };
    reader.readAsText(file);
    e.target.value = "";
  }

  async function handleExecuteAll() {
    if (!telemetry || totalSelectedTasks === 0 || isExecuting) return;
    setIsExecuting(true);
    try {
      const trimCaches = storageItems.some(
        (s) => checkedStorageIds.has(s.id) && s.actionKind === "trim_caches"
      );
      const deletePaths = storageItems
        .filter(
          (s) => checkedStorageIds.has(s.id) && s.actionKind === "delete_path"
        )
        .map((s) => s.path);

      const report = await ipc.executeDashboardPlan({
        serial: telemetry.serial,
        debloatPackages: Array.from(checkedBloatPackages),
        enablePrivateDns,
        trimSystemCaches: trimCaches,
        deleteStoragePaths: deletePaths,
        runSecurityAudit: includeSecurityAudit,
      });
      setExecutionReport(report);
      await refreshActiveTelemetry();
    } finally {
      setIsExecuting(false);
    }
  }

  return (
    <div className="h-screen w-screen bg-paper-canvas text-charcoal-900 flex flex-col overflow-hidden select-none">
      {/* Shared Fixed-Position Top Bar (Zero Logo Shift Across Pages) */}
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

      {/* macOS Six-Widget Bento Dashboard */}
      <main className="flex-1 min-h-0 px-8 pb-6 pt-1 overflow-y-auto lg:overflow-hidden">
        <div className="h-full max-w-[1440px] mx-auto grid grid-cols-1 lg:grid-cols-12 lg:grid-rows-2 gap-4">
          {/* CARD 1: macOS "About This Phone" Hardware Card with Semi-3D Angled Smartphone Render */}
          <section className="lg:col-span-4 rounded-[24px] bg-paper-card border border-paper-line/90 shadow-macos p-5 flex flex-col justify-between gap-3 min-h-0 group">
            <div className="flex items-center gap-3.5 min-h-0">
              {/* Semi-3D Angled Smartphone Showcase */}
              <div className="w-[112px] h-[134px] rounded-2xl bg-paper-canvas/90 border border-paper-line/80 p-1.5 flex items-center justify-center shrink-0 overflow-visible">
                <img
                  src={phoneImageSrc}
                  alt={telemetry.marketingName}
                  draggable={false}
                  className="max-h-[126px] max-w-full object-contain transition-transform duration-300 ease-[cubic-bezier(0.22,1,0.36,1)] group-hover:scale-[1.04] group-hover:-rotate-1"
                />
              </div>

              {/* Device Identity & Connection */}
              <div className="flex-1 min-w-0 space-y-1.5">
                <div className="flex items-center justify-between gap-2">
                  <div className="inline-flex items-center gap-1.5 text-[12px] font-medium text-charcoal-500">
                    <span className="w-2 h-2 rounded-full bg-tone-sage shrink-0" />
                    <span>{connectionLabel}</span>
                  </div>
                  <button
                    type="button"
                    onClick={refreshActiveTelemetry}
                    title="Refresh"
                    className="w-7 h-7 rounded-full bg-paper-subtle hover:bg-paper-strong text-charcoal-700 flex items-center justify-center transition-colors duration-150 shrink-0"
                  >
                    <RefreshCw
                      size={13}
                      strokeWidth={1.6}
                      className={isLoadingTelemetry ? "animate-spin" : ""}
                    />
                  </button>
                </div>

                <div>
                  <h2 className="text-[19px] font-semibold text-charcoal-900 tracking-tight leading-snug truncate">
                    {telemetry.marketingName}
                  </h2>
                  <p className="font-display font-light text-[13.5px] text-charcoal-500 truncate">
                    {telemetry.oemProfile.skinName} · Android{" "}
                    {telemetry.androidVersion}
                  </p>
                </div>

                <div className="text-[11.5px] text-charcoal-400 tabular-nums truncate">
                  Model {telemetry.model}
                </div>
              </div>
            </div>

            {/* macOS Storage Capacity Bar + Compact Specs */}
            <div className="space-y-2.5">
              <div className="space-y-1">
                <div className="flex items-center justify-between text-[11.5px] text-charcoal-500 tabular-nums">
                  <span>{formatPercent(telemetry.storage.usedPercent)} storage used</span>
                  <span>
                    {formatBytes(telemetry.storage.freeBytes)} free /{" "}
                    {formatBytes(telemetry.storage.totalBytes)}
                  </span>
                </div>
                <div className="h-2 w-full rounded-full bg-paper-subtle overflow-hidden">
                  <div
                    className="h-full rounded-full bg-charcoal-900"
                    style={{
                      width: `${Math.min(
                        100,
                        Math.max(4, telemetry.storage.usedPercent)
                      )}%`,
                    }}
                  />
                </div>
              </div>

              <div className="grid grid-cols-2 gap-2 tabular-nums">
                <div className="rounded-xl bg-paper-canvas/90 border border-paper-line px-3 py-2 flex items-center justify-between">
                  <span className="text-[11.5px] text-charcoal-400">RAM free</span>
                  <span className="text-[13px] font-medium text-charcoal-900">
                    {formatBytes(telemetry.memory.availableBytes)}
                  </span>
                </div>
                <div className="rounded-xl bg-paper-canvas/90 border border-paper-line px-3 py-2 flex items-center justify-between">
                  <span className="text-[11.5px] text-charcoal-400">battery</span>
                  <span className="text-[13px] font-medium text-charcoal-900">
                    {telemetry.battery.levelPercent}%
                  </span>
                </div>
              </div>
            </div>
          </section>

          {/* CARD 2: Bloatware & Ads (macOS Grouped Settings List) */}
          <section className="lg:col-span-4 rounded-[24px] bg-paper-card border border-paper-line/90 shadow-macos p-5 flex flex-col justify-between gap-3 min-h-0">
            <div className="flex items-center justify-between gap-2 shrink-0">
              <h2 className="text-[18px] font-medium text-charcoal-900 tracking-tight">
                bloatware & ads
              </h2>
              <span className="text-[12px] text-charcoal-400 tabular-nums">
                {checkedBloatPackages.size + (enablePrivateDns ? 1 : 0)}
              </span>
            </div>

            <div className="flex-1 min-h-0 overflow-y-auto pr-0.5">
              <div className="rounded-2xl bg-paper-canvas/85 border border-paper-line divide-y divide-paper-line">
                <div
                  role="checkbox"
                  aria-checked={enablePrivateDns}
                  tabIndex={0}
                  onClick={() => {
                    setEnablePrivateDns((v) => !v);
                    setActiveProfile("custom");
                  }}
                  onKeyDown={(e) => {
                    if (e.key === "Enter" || e.key === " ") {
                      e.preventDefault();
                      setEnablePrivateDns((v) => !v);
                      setActiveProfile("custom");
                    }
                  }}
                  className="cursor-pointer px-3.5 py-2.5 flex items-center justify-between gap-2.5 hover:bg-paper-subtle/50 transition-colors duration-150 first:rounded-t-2xl last:rounded-b-2xl"
                >
                  <div className="flex items-center gap-2.5 min-w-0">
                    <Globe size={15} strokeWidth={1.6} className="text-charcoal-500 shrink-0" />
                    <div className="min-w-0">
                      <div className="text-[13px] font-medium text-charcoal-900 truncate">
                        Private DNS ad-guard
                      </div>
                      <div className="text-[11px] text-charcoal-400 truncate">
                        dns.adguard-dns.com
                      </div>
                    </div>
                  </div>
                  <span
                    className={`w-[18px] h-[18px] rounded-[6px] border flex items-center justify-center shrink-0 ${
                      enablePrivateDns
                        ? "bg-charcoal-900 border-charcoal-900 text-paper-canvas"
                        : "bg-paper-card border-paper-lineStrong"
                    }`}
                  >
                    {enablePrivateDns && <Check size={11} strokeWidth={2.6} />}
                  </span>
                </div>

                {bloatPresets.map((item) => {
                  const isChecked = checkedBloatPackages.has(item.packageName);
                  return (
                    <div
                      key={item.packageName}
                      role="checkbox"
                      aria-checked={isChecked}
                      tabIndex={0}
                      onClick={() => {
                        setCheckedBloatPackages((prev) => {
                          const next = new Set(prev);
                          if (next.has(item.packageName)) next.delete(item.packageName);
                          else next.add(item.packageName);
                          return next;
                        });
                        setActiveProfile("custom");
                      }}
                      onKeyDown={(e) => {
                        if (e.key === "Enter" || e.key === " ") {
                          e.preventDefault();
                          setCheckedBloatPackages((prev) => {
                            const next = new Set(prev);
                            if (next.has(item.packageName)) next.delete(item.packageName);
                            else next.add(item.packageName);
                            return next;
                          });
                          setActiveProfile("custom");
                        }
                      }}
                      className="cursor-pointer px-3.5 py-2.5 flex items-center justify-between gap-2.5 hover:bg-paper-subtle/50 transition-colors duration-150 first:rounded-t-2xl last:rounded-b-2xl"
                    >
                      <div className="flex items-center gap-2.5 min-w-0">
                        <AppWindow
                          size={15}
                          strokeWidth={1.6}
                          className="text-charcoal-500 shrink-0"
                        />
                        <div className="min-w-0">
                          <div className="text-[13px] font-medium text-charcoal-900 truncate">
                            {item.label}
                          </div>
                          <div className="text-[11px] text-charcoal-400 truncate">
                            {item.packageName}
                          </div>
                        </div>
                      </div>
                      <span
                        className={`w-[18px] h-[18px] rounded-[6px] border flex items-center justify-center shrink-0 ${
                          isChecked
                            ? "bg-charcoal-900 border-charcoal-900 text-paper-canvas"
                            : "bg-paper-card border-paper-lineStrong"
                        }`}
                      >
                        {isChecked && <Check size={11} strokeWidth={2.6} />}
                      </span>
                    </div>
                  );
                })}
              </div>
            </div>
          </section>

          {/* CARD 3: Storage & Cleaner Widget (Tilts & Shifts Back as Off-Screen Bigger Card Replaces It) */}
          <section
            role="button"
            tabIndex={0}
            onClick={() => setIsStorageExpanded(true)}
            onKeyDown={(e) => {
              if (e.key === "Enter" || e.key === " ") setIsStorageExpanded(true);
            }}
            style={{
              transform: isStorageExpanded
                ? "translate3d(-26px, 6px, 0) scale(0.93) rotate(-2.8deg)"
                : "translate3d(0, 0, 0) scale(1) rotate(0deg)",
              opacity: isStorageExpanded ? 0.35 : 1,
              transition:
                "transform 460ms cubic-bezier(0.22, 1, 0.36, 1), opacity 340ms ease, box-shadow 150ms ease, border-color 150ms ease",
            }}
            className="lg:col-span-4 rounded-[24px] bg-paper-card hover:shadow-macos-hover border border-paper-line/90 hover:border-paper-lineStrong shadow-macos p-5 flex flex-col justify-between gap-3 cursor-pointer min-h-0 group will-change-transform"
          >
            <div className="flex items-center justify-between gap-2">
              <h2 className="text-[18px] font-medium text-charcoal-900 tracking-tight">
                storage & cleaner
              </h2>
              <span className="w-7 h-7 rounded-full bg-paper-subtle group-hover:bg-charcoal-900 group-hover:text-paper-canvas text-charcoal-700 flex items-center justify-center transition-colors duration-150">
                <Maximize2 size={13} strokeWidth={1.7} />
              </span>
            </div>

            <div className="space-y-1 tabular-nums">
              <div className="text-[34px] font-medium text-charcoal-900 leading-none tracking-tight">
                {formatBytes(selectedStorageBytes)}
              </div>
              <p className="font-display font-light text-[13.5px] text-charcoal-500">
                of {formatBytes(totalFoundStorageBytes)} selected
              </p>
            </div>

            <div className="rounded-xl bg-paper-canvas/90 border border-paper-line px-3.5 py-2.5 flex items-center justify-between text-[13px]">
              <span className="text-charcoal-700 tabular-nums">
                {checkedStorageIds.size} / {storageItems.length} items
              </span>
              <span className="text-charcoal-500 group-hover:text-charcoal-900 font-medium inline-flex items-center gap-0.5">
                <span>checklist</span>
                <ChevronRight size={14} strokeWidth={1.8} />
              </span>
            </div>
          </section>

          {/* CARD 4: Cleanup Profiles Widget */}
          <section className="lg:col-span-5 rounded-[24px] bg-paper-card border border-paper-line/90 shadow-macos p-5 flex flex-col justify-between gap-3 min-h-0">
            <div className="flex items-center justify-between gap-2">
              <h2 className="text-[18px] font-medium text-charcoal-900 tracking-tight">
                cleanup profiles
              </h2>

              <div className="flex items-center gap-1.5">
                <button
                  type="button"
                  onClick={exportProfileJson}
                  title="Export JSON profile"
                  className="h-7 px-2.5 rounded-lg bg-paper-subtle hover:bg-paper-strong text-[12px] font-medium text-charcoal-800 inline-flex items-center gap-1.5 transition-colors duration-150"
                >
                  <Download size={12} strokeWidth={1.7} />
                  <span>export</span>
                </button>
                <button
                  type="button"
                  onClick={() => fileInputRef.current?.click()}
                  title="Import JSON profile"
                  className="h-7 px-2.5 rounded-lg bg-paper-subtle hover:bg-paper-strong text-[12px] font-medium text-charcoal-800 inline-flex items-center gap-1.5 transition-colors duration-150"
                >
                  <Upload size={12} strokeWidth={1.7} />
                  <span>import</span>
                </button>
                <input
                  ref={fileInputRef}
                  type="file"
                  accept="application/json,.json"
                  onChange={handleImportProfileFile}
                  className="hidden"
                />
              </div>
            </div>

            <div className="flex-1 grid grid-cols-1 sm:grid-cols-3 gap-2.5">
              {(
                [
                  ["balanced", "balanced", "Ads + safe caches"],
                  ["ad_free", "ad-free", "OEM ads + DNS"],
                  ["deep_boost", "low-RAM", "Full bloat + media"],
                ] as [ProfileId, string, string][]
              ).map(([id, title, desc]) => {
                const active = activeProfile === id;
                return (
                  <button
                    key={id}
                    type="button"
                    onClick={() => applyProfilePreset(id)}
                    className={`text-left rounded-2xl border p-3.5 transition-colors duration-150 flex flex-col justify-between gap-2 ${
                      active
                        ? "bg-charcoal-900 border-charcoal-900 text-paper-canvas shadow-macos-knob"
                        : "bg-paper-canvas/90 hover:bg-paper-subtle border-paper-line text-charcoal-900"
                    }`}
                  >
                    <div className="text-[13.5px] font-medium">{title}</div>
                    <div
                      className={`font-display font-light text-[12px] leading-snug ${
                        active ? "text-paper-subtle" : "text-charcoal-500"
                      }`}
                    >
                      {desc}
                    </div>
                  </button>
                );
              })}
            </div>
          </section>

          {/* CARD 5: Security Auditor (macOS Grouped Inset List) */}
          <section className="lg:col-span-4 rounded-[24px] bg-paper-card border border-paper-line/90 shadow-macos p-5 flex flex-col justify-between gap-3 min-h-0">
            <div className="flex items-center justify-between gap-2 shrink-0">
              <h2 className="text-[18px] font-medium text-charcoal-900 tracking-tight">
                security auditor
              </h2>

              <div
                role="checkbox"
                aria-checked={includeSecurityAudit}
                tabIndex={0}
                onClick={() => {
                  setIncludeSecurityAudit((v) => !v);
                  setActiveProfile("custom");
                }}
                onKeyDown={(e) => {
                  if (e.key === "Enter" || e.key === " ") {
                    e.preventDefault();
                    setIncludeSecurityAudit((v) => !v);
                    setActiveProfile("custom");
                  }
                }}
                className={`cursor-pointer w-[18px] h-[18px] rounded-[6px] border flex items-center justify-center shrink-0 ${
                  includeSecurityAudit
                    ? "bg-charcoal-900 border-charcoal-900 text-paper-canvas"
                    : "bg-paper-card border-paper-lineStrong"
                }`}
              >
                {includeSecurityAudit && <Check size={11} strokeWidth={2.6} />}
              </div>
            </div>

            <div className="flex-1 min-h-0 overflow-y-auto pr-0.5">
              <div className="rounded-2xl bg-paper-canvas/85 border border-paper-line divide-y divide-paper-line">
                <div className="px-3.5 py-2.5 flex items-center justify-between tabular-nums">
                  <div className="flex items-center gap-2 text-[13px] font-medium text-charcoal-900">
                    <ShieldCheck size={15} strokeWidth={1.6} className="text-tone-sage" />
                    <span>{securityOverview?.totalUserApps ?? 0} user apps</span>
                  </div>
                  {(securityOverview?.sideloadedCount ?? 0) > 0 && (
                    <span className="px-2 py-0.5 rounded-md bg-tone-ochreBg text-tone-ochre text-[11px] font-medium">
                      {securityOverview?.sideloadedCount} sideloaded
                    </span>
                  )}
                </div>

                {securityOverview && securityOverview.findings.length > 0 ? (
                  securityOverview.findings.slice(0, 2).map((f) => (
                    <div key={f.packageName} className="px-3.5 py-2 space-y-0.5">
                      <div className="text-[12px] font-medium text-charcoal-900 truncate">
                        {f.packageName}
                      </div>
                      <div className="text-[11px] text-charcoal-400 truncate">
                        {f.riskNote}
                      </div>
                    </div>
                  ))
                ) : (
                  <div className="px-3.5 py-2.5 text-[12.5px] text-charcoal-400">
                    No unknown-source sideloads
                  </div>
                )}
              </div>
            </div>
          </section>

          {/* CARD 6: Square macOS Action Widget with Circular Execute Button Inside */}
          <section className="lg:col-span-3 aspect-square max-h-full mx-auto w-full rounded-[24px] bg-paper-card border border-paper-line/90 shadow-macos p-5 flex flex-col items-center justify-between text-center">
            <div className="text-[12px] text-charcoal-400 tabular-nums">
              {totalSelectedTasks} queued
            </div>

            <div className="p-2.5 rounded-full bg-paper-canvas border border-paper-line/80">
              <button
                type="button"
                disabled={totalSelectedTasks === 0 || isExecuting}
                onClick={handleExecuteAll}
                aria-label="Execute selected features"
                className="w-32 h-32 rounded-full bg-charcoal-900 hover:bg-charcoal-800 active:scale-[0.97] disabled:opacity-35 text-paper-canvas shadow-macos-knob flex flex-col items-center justify-center gap-1 transition-[background-color,transform,opacity] duration-150 shrink-0"
              >
                {isExecuting ? (
                  <RefreshCw size={22} strokeWidth={1.8} className="animate-spin" />
                ) : (
                  <Play size={22} strokeWidth={1.8} className="ml-0.5" />
                )}
                <span className="text-[14.5px] font-medium tracking-tight">
                  {isExecuting ? "running" : "execute"}
                </span>
              </button>
            </div>

            <div className="font-display font-light text-[13px] text-charcoal-500 tabular-nums">
              {selectedStorageBytes > 0
                ? formatBytes(selectedStorageBytes)
                : "ready"}
            </div>
          </section>
        </div>
      </main>

      {/* Off-Screen Sweeping Bigger Storage Card (Click Outside Collapses Smoothly) */}
      <StorageExpandedModal
        open={isStorageExpanded}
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
        onRescan={rescanStorageOnly}
        isScanning={isScanningStorage}
      />

      {/* Minimal Frosted Execution Summary Sheet */}
      {executionReport && (
        <div
          className="fixed inset-0 z-50 bg-charcoal-900/18 backdrop-blur-[3px] flex items-center justify-center p-6"
          onClick={() => setExecutionReport(null)}
        >
          <div
            className="w-full max-w-[460px] max-h-[78vh] overflow-y-auto rounded-[26px] bg-paper-card/95 backdrop-blur-2xl border border-paper-lineStrong/90 shadow-macos-sheet p-6 space-y-4"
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

            <div className="rounded-2xl bg-paper-canvas/85 border border-paper-line divide-y divide-paper-line max-h-[46vh] overflow-y-auto">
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
