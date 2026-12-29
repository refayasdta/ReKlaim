import { useEffect, useMemo, useState } from "react";
import {
  Activity,
  AppWindow,
  Check,
  Cloud,
  Film,
  Globe,
  Lock,
  Megaphone,
  Radio,
  RefreshCw,
  RotateCcw,
  Search,
  ShieldAlert,
  Sparkles,
  Users,
  X,
} from "lucide-react";
import type {
  BloatSafetyTier,
  BloatwareScanResult,
  ScannedBloatPackage,
} from "../../types/device";

export type BloatwareModalTab =
  | "all"
  | "Recommended"
  | "Advanced"
  | "Expert"
  | "Unsafe"
  | "restore";

interface BloatwareExpandedModalProps {
  open: boolean;
  initialTab?: BloatwareModalTab;
  onClose: () => void;
  scan: BloatwareScanResult | null;
  checkedPackages: Set<string>;
  onTogglePackage: (packageName: string) => void;
  enablePrivateDns: boolean;
  onTogglePrivateDns: () => void;
  onSelectSafeOnly: () => void;
  onClearAll: () => void;
  onRestorePackages: (packages: string[]) => Promise<void>;
  restoringPackages: Set<string>;
  onRescan: () => void;
  isScanning: boolean;
}

function PackageCategoryIcon({ category, tier }: { category: string; tier: BloatSafetyTier }) {
  if (tier === "Unsafe") {
    return <ShieldAlert size={15} strokeWidth={1.6} className="text-charcoal-500 shrink-0" />;
  }
  switch (category) {
    case "ads":
      return <Megaphone size={15} strokeWidth={1.6} className="text-charcoal-700 shrink-0" />;
    case "telemetry":
      return <Activity size={15} strokeWidth={1.6} className="text-charcoal-700 shrink-0" />;
    case "carrier":
      return <Radio size={15} strokeWidth={1.6} className="text-charcoal-700 shrink-0" />;
    case "social":
      return <Users size={15} strokeWidth={1.6} className="text-charcoal-700 shrink-0" />;
    case "cloud":
      return <Cloud size={15} strokeWidth={1.6} className="text-charcoal-700 shrink-0" />;
    case "media":
      return <Film size={15} strokeWidth={1.6} className="text-charcoal-700 shrink-0" />;
    case "assistant":
      return <Sparkles size={15} strokeWidth={1.6} className="text-charcoal-700 shrink-0" />;
    default:
      return <AppWindow size={15} strokeWidth={1.6} className="text-charcoal-700 shrink-0" />;
  }
}

function SafetyTierBadge({ tier }: { tier: BloatSafetyTier }) {
  switch (tier) {
    case "Recommended":
      return (
        <span className="px-2 py-0.5 rounded-md bg-tone-sageBg text-tone-sage text-[11px] font-medium shrink-0">
          recommended
        </span>
      );
    case "Advanced":
      return (
        <span className="px-2 py-0.5 rounded-md bg-tone-ochreBg text-tone-ochre text-[11px] font-medium shrink-0">
          advanced
        </span>
      );
    case "Expert":
      return (
        <span className="px-2 py-0.5 rounded-md bg-tone-clayBg text-tone-clay text-[11px] font-medium shrink-0">
          expert
        </span>
      );
    case "Unsafe":
      return (
        <span className="px-2 py-0.5 rounded-md bg-paper-subtle text-charcoal-500 text-[11px] font-medium shrink-0">
          unsafe
        </span>
      );
  }
}

export function BloatwareExpandedModal({
  open,
  initialTab = "all",
  onClose,
  scan,
  checkedPackages,
  onTogglePackage,
  enablePrivateDns,
  onTogglePrivateDns,
  onSelectSafeOnly,
  onClearAll,
  onRestorePackages,
  restoringPackages,
  onRescan,
  isScanning,
}: BloatwareExpandedModalProps) {
  const [tab, setTab] = useState<BloatwareModalTab>(initialTab);
  const [query, setQuery] = useState("");
  const [shouldRender, setShouldRender] = useState(open);
  const [isEntered, setIsEntered] = useState(false);

  useEffect(() => {
    if (open) {
      setTab(initialTab);
    }
  }, [open, initialTab]);

  useEffect(() => {
    let raf1 = 0;
    let raf2 = 0;
    let exitTimer = 0;

    if (open) {
      setShouldRender(true);
      raf1 = window.requestAnimationFrame(() => {
        raf2 = window.requestAnimationFrame(() => {
          setIsEntered(true);
        });
      });
    } else {
      setIsEntered(false);
      exitTimer = window.setTimeout(() => {
        setShouldRender(false);
        setQuery("");
      }, 380);
    }

    return () => {
      window.cancelAnimationFrame(raf1);
      window.cancelAnimationFrame(raf2);
      window.clearTimeout(exitTimer);
    };
  }, [open]);

  useEffect(() => {
    if (!open) return;
    function onKeyDown(e: KeyboardEvent) {
      if (e.key === "Escape") {
        onClose();
      }
    }
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, [open, onClose]);

  const allPackages = useMemo(() => scan?.packages ?? [], [scan]);

  const installedOrDisabled = useMemo(
    () => allPackages.filter((p) => p.state !== "uninstalled"),
    [allPackages]
  );

  const restorablePackages = useMemo(
    () =>
      allPackages.filter(
        (p) => p.state === "uninstalled" || p.state === "disabled"
      ),
    [allPackages]
  );

  const normalizedQuery = query.trim().toLowerCase();

  const matchesSearch = (p: ScannedBloatPackage) => {
    if (!normalizedQuery) return true;
    return (
      p.label.toLowerCase().includes(normalizedQuery) ||
      p.packageName.toLowerCase().includes(normalizedQuery) ||
      p.description.toLowerCase().includes(normalizedQuery) ||
      p.catalog.toLowerCase().includes(normalizedQuery) ||
      p.category.toLowerCase().includes(normalizedQuery)
    );
  };

  const filteredRemovalItems = useMemo(() => {
    return installedOrDisabled.filter((p) => {
      if (
        tab === "Recommended" ||
        tab === "Advanced" ||
        tab === "Expert" ||
        tab === "Unsafe"
      ) {
        if (p.safetyTier !== tab) return false;
      }
      return matchesSearch(p);
    });
  }, [installedOrDisabled, tab, normalizedQuery]);

  const filteredRestorable = useMemo(() => {
    return restorablePackages.filter(matchesSearch);
  }, [restorablePackages, normalizedQuery]);

  const showPrivateDnsRow =
    (tab === "all" || tab === "Recommended") &&
    (!normalizedQuery ||
      "private dns ad-guard dns.adguard-dns.com".includes(normalizedQuery));

  const isBulkRestoring = restoringPackages.size > 0;

  if (!shouldRender) return null;

  return (
    <div
      className={`fixed inset-0 z-50 overflow-hidden transition-[background-color,backdrop-filter] duration-300 ${
        isEntered
          ? "bg-charcoal-900/25 backdrop-blur-[2px]"
          : "bg-charcoal-900/0 backdrop-blur-0 pointer-events-none"
      }`}
      onClick={onClose}
    >
      {/* Off-Screen Sweeping Solid Opaque Card */}
      <div
        style={{
          transform: isEntered
            ? "translate3d(0%, 0px, 0) rotate(0deg)"
            : "translate3d(112%, 22px, 0) rotate(3.8deg)",
          transition: isEntered
            ? "transform 500ms cubic-bezier(0.19, 1, 0.22, 1)"
            : "transform 360ms cubic-bezier(0.32, 0, 0.67, 0)",
        }}
        className="fixed top-5 bottom-5 right-6 left-6 lg:left-[21%] rounded-[26px] bg-paper-card border border-paper-lineStrong shadow-macos-sheet p-6 sm:p-7 flex flex-col justify-between gap-4 overflow-hidden will-change-transform"
        onClick={(e) => e.stopPropagation()}
      >
        {/* Minimal Title & Queued / Scanned Summary */}
        <div className="flex items-center justify-between gap-4 shrink-0">
          <div className="flex items-baseline gap-3 min-w-0">
            <h2 className="text-[21px] font-medium text-charcoal-900 tracking-tight">
              bloatware & ads
            </h2>
            {scan && (
              <span className="text-[12px] text-charcoal-400 tabular-nums truncate">
                {scan.matchedInstalledCount} matched of {scan.totalDevicePackages} device packages
              </span>
            )}
          </div>

          <div className="flex items-center gap-2.5 shrink-0">
            <span className="text-[14px] font-medium text-charcoal-900 tabular-nums">
              {tab === "restore"
                ? `${restorablePackages.length} restorable`
                : `${checkedPackages.size + (enablePrivateDns ? 1 : 0)} queued`}
            </span>
            <button
              type="button"
              disabled={isScanning}
              onClick={onRescan}
              title="Rescan installed & removed packages"
              className="w-8 h-8 rounded-xl bg-paper-subtle hover:bg-paper-strong text-charcoal-700 flex items-center justify-center transition-colors duration-150"
            >
              <RefreshCw
                size={14}
                strokeWidth={1.6}
                className={isScanning ? "animate-spin" : ""}
              />
            </button>
          </div>
        </div>

        {/* Segmented Safety Tiers + Restore Tab + Search & Quick Actions */}
        <div className="flex flex-wrap items-center justify-between gap-2.5 shrink-0">
          <div className="inline-flex flex-wrap gap-1 p-1 rounded-xl bg-paper-subtle">
            {(
              [
                ["all", "all"],
                ["Recommended", "recommended"],
                ["Advanced", "advanced"],
                ["Expert", "expert"],
                ["Unsafe", "unsafe"],
                ["restore", `restore (${restorablePackages.length})`],
              ] as [BloatwareModalTab, string][]
            ).map(([key, label]) => (
              <button
                key={key}
                type="button"
                onClick={() => setTab(key)}
                className={`h-7 px-3 rounded-[9px] text-[12px] transition-colors duration-150 ${
                  tab === key
                    ? "bg-paper-card text-charcoal-900 font-medium shadow-macos-pill"
                    : "text-charcoal-500 hover:text-charcoal-900"
                }`}
              >
                {label}
              </button>
            ))}
          </div>

          <div className="flex items-center gap-1.5 text-[12px]">
            {/* Solid Package Search Input */}
            <div className="h-7 w-44 sm:w-52 rounded-lg bg-paper-canvas border border-paper-line focus-within:border-paper-lineStrong px-2.5 flex items-center gap-1.5 transition-colors duration-150">
              <Search
                size={12.5}
                strokeWidth={1.7}
                className="text-charcoal-400 shrink-0"
              />
              <input
                type="text"
                value={query}
                onChange={(e) => setQuery(e.target.value)}
                placeholder="search package..."
                aria-label="Search packages"
                className="w-full bg-transparent outline-none text-[12px] text-charcoal-900 placeholder:text-charcoal-400"
              />
              {query && (
                <button
                  type="button"
                  onClick={() => setQuery("")}
                  aria-label="Clear search"
                  className="text-charcoal-400 hover:text-charcoal-800 flex items-center justify-center shrink-0"
                >
                  <X size={12} strokeWidth={1.8} />
                </button>
              )}
            </div>

            {tab === "restore" ? (
              <button
                type="button"
                disabled={filteredRestorable.length === 0 || isBulkRestoring}
                onClick={() =>
                  onRestorePackages(
                    filteredRestorable.map((p) => p.packageName)
                  )
                }
                className="h-7 px-2.5 rounded-lg bg-paper-subtle hover:bg-paper-strong disabled:opacity-40 text-charcoal-800 transition-colors duration-150"
              >
                restore all
              </button>
            ) : (
              <>
                <button
                  type="button"
                  onClick={onSelectSafeOnly}
                  className="h-7 px-2.5 rounded-lg bg-paper-subtle hover:bg-paper-strong text-charcoal-800 transition-colors duration-150"
                >
                  safe only
                </button>
                <button
                  type="button"
                  onClick={onClearAll}
                  className="h-7 px-2.5 rounded-lg bg-paper-subtle hover:bg-paper-strong text-charcoal-500 hover:text-charcoal-900 transition-colors duration-150"
                >
                  clear
                </button>
              </>
            )}
          </div>
        </div>

        {/* Main Content: Removal Checklist OR One-Click Restore List */}
        <div className="flex-1 min-h-0 overflow-y-auto pr-0.5 space-y-2.5">
          {tab === "restore" ? (
            filteredRestorable.length === 0 ? (
              <div className="h-full flex items-center justify-center text-[13px] text-charcoal-400">
                {normalizedQuery
                  ? "No removed or disabled packages match your search"
                  : "No removed or disabled system packages on this device"}
              </div>
            ) : (
              <div className="rounded-2xl bg-paper-canvas border border-paper-line divide-y divide-paper-line">
                {filteredRestorable.map((item) => {
                  const isRestoring = restoringPackages.has(item.packageName);
                  return (
                    <div
                      key={item.packageName}
                      className="px-4 py-3 flex items-center justify-between gap-4 first:rounded-t-2xl last:rounded-b-2xl"
                    >
                      <div className="flex items-center gap-3 min-w-0">
                        <div className="w-8 h-8 rounded-xl bg-paper-subtle flex items-center justify-center shrink-0">
                          <PackageCategoryIcon
                            category={item.category}
                            tier={item.safetyTier}
                          />
                        </div>

                        <div className="min-w-0">
                          <div className="flex items-center gap-2">
                            <span className="text-[13.5px] font-medium text-charcoal-900 truncate">
                              {item.label}
                            </span>
                            <span className="px-1.5 py-0.5 rounded bg-paper-subtle text-charcoal-500 text-[10px] font-medium shrink-0">
                              {item.state === "disabled" ? "disabled" : "removed"}
                            </span>
                          </div>
                          <div className="text-[11.5px] text-charcoal-400 truncate">
                            {item.packageName} · {item.description}
                          </div>
                        </div>
                      </div>

                      <button
                        type="button"
                        disabled={isRestoring}
                        onClick={() => onRestorePackages([item.packageName])}
                        className="h-7 px-3 rounded-lg bg-charcoal-900 hover:bg-charcoal-800 disabled:opacity-45 text-paper-canvas text-[11.5px] font-medium inline-flex items-center gap-1.5 transition-colors duration-150 shrink-0"
                      >
                        {isRestoring ? (
                          <RefreshCw
                            size={11.5}
                            strokeWidth={1.8}
                            className="animate-spin"
                          />
                        ) : (
                          <RotateCcw size={11.5} strokeWidth={1.8} />
                        )}
                        <span>{isRestoring ? "restoring" : "restore"}</span>
                      </button>
                    </div>
                  );
                })}
              </div>
            )
          ) : (
            <>
              {showPrivateDnsRow && (
                <div
                  role="switch"
                  aria-checked={enablePrivateDns}
                  tabIndex={0}
                  onClick={onTogglePrivateDns}
                  onKeyDown={(e) => {
                    if (e.key === "Enter" || e.key === " ") {
                      e.preventDefault();
                      onTogglePrivateDns();
                    }
                  }}
                  className={`cursor-pointer rounded-2xl border px-4 py-3 flex items-center justify-between gap-4 transition-colors duration-150 select-none ${
                    enablePrivateDns
                      ? "bg-paper-card border-paper-lineStrong"
                      : "bg-paper-canvas border-paper-line hover:bg-paper-subtle/50"
                  }`}
                >
                  <div className="flex items-center gap-3 min-w-0">
                    <div className="w-8 h-8 rounded-xl bg-paper-subtle flex items-center justify-center shrink-0">
                      <Globe
                        size={15}
                        strokeWidth={1.6}
                        className="text-charcoal-700 shrink-0"
                      />
                    </div>
                    <div className="min-w-0">
                      <div className="text-[13.5px] font-medium text-charcoal-900 truncate">
                        Private DNS ad-guard
                      </div>
                      <div className="text-[11.5px] text-charcoal-400 truncate">
                        dns.adguard-dns.com · Blocks system-wide ads and trackers with zero VPN battery overhead
                      </div>
                    </div>
                  </div>

                  <span
                    className={`w-9 h-5 rounded-full p-0.5 flex items-center shrink-0 transition-colors duration-150 ${
                      enablePrivateDns
                        ? "bg-charcoal-900 justify-end"
                        : "bg-paper-strong justify-start"
                    }`}
                  >
                    <span className="w-4 h-4 rounded-full bg-paper-card shadow-macos-pill" />
                  </span>
                </div>
              )}

              {filteredRemovalItems.length === 0 ? (
                !showPrivateDnsRow && (
                  <div className="h-48 flex items-center justify-center text-[13px] text-charcoal-400">
                    No matching packages on this device
                  </div>
                )
              ) : (
                <div className="rounded-2xl bg-paper-canvas border border-paper-line divide-y divide-paper-line">
                  {filteredRemovalItems.map((item) => {
                    const isUnsafe = item.safetyTier === "Unsafe";
                    const checked =
                      !isUnsafe && checkedPackages.has(item.packageName);

                    return (
                      <div
                        key={item.packageName}
                        role={isUnsafe ? undefined : "checkbox"}
                        aria-checked={isUnsafe ? undefined : checked}
                        aria-disabled={isUnsafe}
                        tabIndex={isUnsafe ? -1 : 0}
                        onClick={() => {
                          if (!isUnsafe) onTogglePackage(item.packageName);
                        }}
                        onKeyDown={(e) => {
                          if (
                            !isUnsafe &&
                            (e.key === "Enter" || e.key === " ")
                          ) {
                            e.preventDefault();
                            onTogglePackage(item.packageName);
                          }
                        }}
                        className={`px-4 py-3 flex items-center justify-between gap-4 transition-colors duration-150 select-none first:rounded-t-2xl last:rounded-b-2xl ${
                          isUnsafe
                            ? "cursor-not-allowed opacity-75"
                            : checked
                            ? "cursor-pointer bg-paper-card"
                            : "cursor-pointer hover:bg-paper-subtle/50"
                        }`}
                      >
                        <div className="flex items-center gap-3 min-w-0">
                          {isUnsafe ? (
                            <span
                              title="Locked to prevent bootloop"
                              className="w-[18px] h-[18px] rounded-[6px] bg-paper-subtle border border-paper-line text-charcoal-500 flex items-center justify-center shrink-0"
                            >
                              <Lock size={11} strokeWidth={2.2} />
                            </span>
                          ) : (
                            <span
                              className={`w-[18px] h-[18px] rounded-[6px] border flex items-center justify-center shrink-0 transition-colors duration-150 ${
                                checked
                                  ? "bg-charcoal-900 border-charcoal-900 text-paper-canvas"
                                  : "bg-paper-card border-paper-lineStrong"
                              }`}
                            >
                              {checked && <Check size={12} strokeWidth={2.5} />}
                            </span>
                          )}

                          <div className="w-8 h-8 rounded-xl bg-paper-subtle flex items-center justify-center shrink-0">
                            <PackageCategoryIcon
                              category={item.category}
                              tier={item.safetyTier}
                            />
                          </div>

                          <div className="min-w-0">
                            <div className="flex items-center gap-2">
                              <span className="text-[13.5px] font-medium text-charcoal-900 truncate">
                                {item.label}
                              </span>
                              {item.state === "disabled" && (
                                <span className="px-1.5 py-0.5 rounded bg-paper-subtle text-charcoal-500 text-[10px] font-medium shrink-0">
                                  disabled
                                </span>
                              )}
                            </div>
                            <div className="text-[11.5px] text-charcoal-400 truncate">
                              {item.packageName} · {item.description}
                            </div>
                          </div>
                        </div>

                        <SafetyTierBadge tier={item.safetyTier} />
                      </div>
                    );
                  })}
                </div>
              )}
            </>
          )}
        </div>
      </div>
    </div>
  );
}
