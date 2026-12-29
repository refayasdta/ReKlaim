import { useEffect, useMemo, useState } from "react";
import {
  Bookmark,
  Check,
  Clock,
  Download,
  GitCompare,
  RefreshCw,
  RotateCcw,
  Trash2,
  Upload,
} from "lucide-react";
import { formatBytes } from "../../lib/format";
import type {
  ActionHistoryEntry,
  BloatwareScanResult,
  ProfileDiffReport,
  ProfileDiffStatus,
  SavedCleanupProfile,
} from "../../types/device";

export type ProfilesModalTab = "profiles" | "diff" | "history";

interface ProfilesExpandedModalProps {
  open: boolean;
  initialTab?: ProfilesModalTab;
  onClose: () => void;
  currentSerial: string;
  currentDeviceName: string;
  bloatScan: BloatwareScanResult | null;
  savedProfiles: SavedCleanupProfile[];
  onSaveCurrentProfile: (name: string) => Promise<void>;
  onDeleteSavedProfile: (profileId: string) => Promise<void>;
  onExportSavedProfile: (profile: SavedCleanupProfile) => void;
  onExportCurrentJson: () => void;
  onTriggerImportJson: () => void;
  diffReport: ProfileDiffReport | null;
  isDiffing: boolean;
  onInspectProfileDiff: (
    profileName: string,
    packages: string[],
    sourceProfile?: SavedCleanupProfile
  ) => Promise<void>;
  onQueueDiffActivePackages: (
    packages: string[],
    sourceProfile?: SavedCleanupProfile | null
  ) => void;
  activeDiffSourceProfile: SavedCleanupProfile | null;
  actionHistory: ActionHistoryEntry[];
  onUndoPackages: (packages: string[]) => Promise<void>;
  restoringPackages: Set<string>;
  onClearHistory: () => Promise<void>;
}

function formatSessionTimestamp(epochSecs: number): string {
  if (!epochSecs) return "Recent session";
  const d = new Date(epochSecs * 1000);
  return d.toLocaleString(undefined, {
    month: "short",
    day: "numeric",
    hour: "2-digit",
    minute: "2-digit",
  });
}

function DiffStatusBadge({ status }: { status: ProfileDiffStatus }) {
  switch (status) {
    case "restored_or_active":
      return (
        <span className="px-2 py-0.5 rounded-md bg-tone-ochreBg text-tone-ochre text-[11px] font-medium shrink-0">
          active / restored
        </span>
      );
    case "already_removed":
      return (
        <span className="px-2 py-0.5 rounded-md bg-tone-sageBg text-tone-sage text-[11px] font-medium shrink-0">
          already removed
        </span>
      );
    case "not_on_device":
      return (
        <span className="px-2 py-0.5 rounded-md bg-paper-subtle text-charcoal-500 text-[11px] font-medium shrink-0">
          not on device
        </span>
      );
    case "unsafe_blocked":
      return (
        <span className="px-2 py-0.5 rounded-md bg-tone-clayBg text-tone-clay text-[11px] font-medium shrink-0">
          unsafe blocked
        </span>
      );
  }
}

export function ProfilesExpandedModal({
  open,
  initialTab = "profiles",
  onClose,
  currentSerial,
  currentDeviceName,
  bloatScan,
  savedProfiles,
  onSaveCurrentProfile,
  onDeleteSavedProfile,
  onExportSavedProfile,
  onExportCurrentJson,
  onTriggerImportJson,
  diffReport,
  isDiffing,
  onInspectProfileDiff,
  onQueueDiffActivePackages,
  activeDiffSourceProfile,
  actionHistory,
  onUndoPackages,
  restoringPackages,
  onClearHistory,
}: ProfilesExpandedModalProps) {
  const [tab, setTab] = useState<ProfilesModalTab>(initialTab);
  const [profileNameInput, setProfileNameInput] = useState("");
  const [isSaving, setIsSaving] = useState(false);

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
      if (e.key === "Escape") onClose();
    }
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, [open, onClose]);

  // Lookup map of live package state & human label on the currently connected phone
  const livePackageMap = useMemo(() => {
    const map = new Map<
      string,
      { label: string; state: "installed" | "disabled" | "uninstalled" }
    >();
    (bloatScan?.packages ?? []).forEach((p) => {
      map.set(p.packageName.toLowerCase(), {
        label: p.label,
        state: p.state,
      });
    });
    return map;
  }, [bloatScan]);

  async function handleSaveSubmit(e: React.FormEvent) {
    e.preventDefault();
    const fallbackName = `${currentDeviceName} clean`;
    const targetName = profileNameInput.trim() || fallbackName;
    setIsSaving(true);
    try {
      await onSaveCurrentProfile(targetName);
      setProfileNameInput("");
    } finally {
      setIsSaving(false);
    }
  }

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
        {/* Header */}
        <div className="flex items-center justify-between gap-4 shrink-0">
          <h2 className="text-[21px] font-medium text-charcoal-900 tracking-tight">
            cleanup profiles & history
          </h2>

          <div className="flex items-center gap-2">
            <button
              type="button"
              onClick={onExportCurrentJson}
              className="h-7 px-2.5 rounded-lg bg-paper-subtle hover:bg-paper-strong text-[12px] font-medium text-charcoal-800 inline-flex items-center gap-1.5 transition-colors duration-150"
            >
              <Download size={12} strokeWidth={1.7} />
              <span>export .json</span>
            </button>
            <button
              type="button"
              onClick={onTriggerImportJson}
              className="h-7 px-2.5 rounded-lg bg-paper-subtle hover:bg-paper-strong text-[12px] font-medium text-charcoal-800 inline-flex items-center gap-1.5 transition-colors duration-150"
            >
              <Upload size={12} strokeWidth={1.7} />
              <span>import & diff .json</span>
            </button>
          </div>
        </div>

        {/* Segmented Control */}
        <div className="flex flex-wrap items-center justify-between gap-2 shrink-0">
          <div className="inline-flex flex-wrap gap-1 p-1 rounded-xl bg-paper-subtle">
            {(
              [
                ["profiles", `saved (${savedProfiles.length})`],
                ["diff", "os-update diff"],
                ["history", `history (${actionHistory.length})`],
              ] as [ProfilesModalTab, string][]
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

          {tab === "history" && actionHistory.length > 0 && (
            <button
              type="button"
              onClick={() => void onClearHistory()}
              className="h-7 px-2.5 rounded-lg bg-paper-subtle hover:bg-paper-strong text-[12px] text-charcoal-500 hover:text-charcoal-900 transition-colors duration-150"
            >
              clear history
            </button>
          )}
        </div>

        {/* Main Content */}
        <div className="flex-1 min-h-0 overflow-y-auto pr-0.5 space-y-3">
          {/* ==================== TAB 1: SAVED PROFILES ==================== */}
          {tab === "profiles" && (
            <>
              <form
                onSubmit={handleSaveSubmit}
                className="rounded-2xl bg-paper-canvas border border-paper-line p-3 flex items-center gap-2.5"
              >
                <Bookmark
                  size={15}
                  strokeWidth={1.6}
                  className="text-charcoal-500 ml-1 shrink-0"
                />
                <input
                  type="text"
                  value={profileNameInput}
                  onChange={(e) => setProfileNameInput(e.target.value)}
                  placeholder={`Save current selection (e.g. ${currentDeviceName} clean)...`}
                  className="flex-1 min-w-0 bg-transparent outline-none text-[13px] text-charcoal-900 placeholder:text-charcoal-400"
                />
                <button
                  type="submit"
                  disabled={isSaving}
                  className="h-8 px-3.5 rounded-xl bg-charcoal-900 hover:bg-charcoal-800 disabled:opacity-50 text-paper-canvas text-[12px] font-medium transition-colors duration-150 shrink-0"
                >
                  {isSaving ? "saving..." : "save profile"}
                </button>
              </form>

              {savedProfiles.length === 0 ? (
                <div className="h-48 flex items-center justify-center text-[13px] text-charcoal-400">
                  No saved profiles yet — save your current selection above or import a .json file
                </div>
              ) : (
                <div className="rounded-2xl bg-paper-canvas border border-paper-line divide-y divide-paper-line">
                  {savedProfiles.map((prof) => {
                    let activeOnPhone = 0;
                    let alreadyClean = 0;
                    prof.debloatPackages.forEach((pkg) => {
                      const live = livePackageMap.get(pkg.toLowerCase());
                      if (!live) return;
                      if (live.state === "uninstalled") alreadyClean += 1;
                      else activeOnPhone += 1;
                    });

                    return (
                      <div
                        key={prof.id}
                        className="px-4 py-3 flex items-center justify-between gap-4 first:rounded-t-2xl last:rounded-b-2xl"
                      >
                        <div className="min-w-0">
                          <div className="flex items-center gap-2">
                            <span className="text-[13.5px] font-medium text-charcoal-900 truncate">
                              {prof.name}
                            </span>
                            <span className="px-1.5 py-0.5 rounded bg-paper-subtle text-charcoal-500 text-[10px] font-medium shrink-0">
                              {prof.oemCatalog}
                            </span>
                            {activeOnPhone > 0 ? (
                              <span className="px-1.5 py-0.5 rounded bg-tone-ochreBg text-tone-ochre text-[10px] font-medium tabular-nums shrink-0">
                                {activeOnPhone} active on device
                              </span>
                            ) : alreadyClean > 0 ? (
                              <span className="px-1.5 py-0.5 rounded bg-tone-sageBg text-tone-sage text-[10px] font-medium shrink-0">
                                all removed
                              </span>
                            ) : null}
                          </div>
                          <div className="text-[11.5px] text-charcoal-400 tabular-nums truncate">
                            {prof.debloatPackages.length} packages ·{" "}
                            {prof.enablePrivateDns ? "Private DNS on" : "Private DNS off"}{" "}
                            · saved {formatSessionTimestamp(prof.updatedEpoch)}
                          </div>
                        </div>

                        <div className="flex items-center gap-1.5 shrink-0">
                          <button
                            type="button"
                            onClick={() => {
                              setTab("diff");
                              void onInspectProfileDiff(
                                prof.name,
                                prof.debloatPackages,
                                prof
                              );
                            }}
                            className="h-7 px-2.5 rounded-lg bg-charcoal-900 hover:bg-charcoal-800 text-paper-canvas text-[11.5px] font-medium inline-flex items-center gap-1 transition-colors duration-150"
                          >
                            <GitCompare size={11.5} strokeWidth={1.8} />
                            <span>diff</span>
                          </button>
                          <button
                            type="button"
                            title="Export profile JSON"
                            onClick={() => onExportSavedProfile(prof)}
                            className="w-7 h-7 rounded-lg bg-paper-subtle hover:bg-paper-strong text-charcoal-700 flex items-center justify-center transition-colors duration-150"
                          >
                            <Download size={12} strokeWidth={1.7} />
                          </button>
                          <button
                            type="button"
                            title="Delete saved profile"
                            onClick={() => void onDeleteSavedProfile(prof.id)}
                            className="w-7 h-7 rounded-lg bg-paper-subtle hover:bg-tone-clayBg text-charcoal-500 hover:text-tone-clay flex items-center justify-center transition-colors duration-150"
                          >
                            <Trash2 size={12} strokeWidth={1.7} />
                          </button>
                        </div>
                      </div>
                    );
                  })}
                </div>
              )}
            </>
          )}

          {/* ==================== TAB 2: OS-UPDATE PROFILE DIFF ==================== */}
          {tab === "diff" && (
            <>
              {isDiffing ? (
                <div className="h-52 flex items-center justify-center gap-2 text-[13px] text-charcoal-500">
                  <RefreshCw size={14} strokeWidth={1.7} className="animate-spin" />
                  <span>Comparing profile packages against connected device...</span>
                </div>
              ) : !diffReport ? (
                <div className="h-52 flex flex-col items-center justify-center gap-3 text-[13px] text-charcoal-400">
                  <span>
                    Select a saved profile to diff or import a .json profile file
                  </span>
                  <button
                    type="button"
                    onClick={onTriggerImportJson}
                    className="h-8 px-3.5 rounded-xl bg-charcoal-900 hover:bg-charcoal-800 text-paper-canvas text-[12px] font-medium inline-flex items-center gap-1.5"
                  >
                    <Upload size={12.5} strokeWidth={1.7} />
                    <span>import .json profile</span>
                  </button>
                </div>
              ) : (
                <div className="space-y-3">
                  {/* Profile Diff Summary Bar */}
                  <div className="rounded-2xl bg-paper-canvas border border-paper-line p-4 flex flex-wrap items-center justify-between gap-3">
                    <div className="min-w-0">
                      <div className="text-[14px] font-semibold text-charcoal-900 truncate">
                        {diffReport.profileName}
                      </div>
                      <div className="mt-0.5 text-[12px] text-charcoal-500 tabular-nums">
                        {diffReport.activeToRemovePackages.length} active/restored on{" "}
                        {currentDeviceName} · {diffReport.alreadyRemovedCount} already
                        removed · {diffReport.notOnDeviceCount} not on device
                      </div>
                    </div>

                    <button
                      type="button"
                      disabled={diffReport.activeToRemovePackages.length === 0}
                      onClick={() => {
                        onQueueDiffActivePackages(
                          diffReport.activeToRemovePackages,
                          activeDiffSourceProfile
                        );
                        onClose();
                      }}
                      className="h-8 px-3.5 rounded-xl bg-charcoal-900 hover:bg-charcoal-800 disabled:opacity-40 text-paper-canvas text-[12px] font-medium inline-flex items-center gap-1.5 transition-colors duration-150 tabular-nums shrink-0"
                    >
                      <Check size={12.5} strokeWidth={2.2} />
                      <span>
                        {diffReport.activeToRemovePackages.length > 0
                          ? `queue ${diffReport.activeToRemovePackages.length} active only`
                          : "device already matches profile"}
                      </span>
                    </button>
                  </div>

                  {/* Per-Package Diff List */}
                  {diffReport.items.length === 0 ? (
                    <div className="h-36 flex items-center justify-center text-[13px] text-charcoal-400">
                      This profile contains no debloat packages
                    </div>
                  ) : (
                    <div className="rounded-2xl bg-paper-canvas border border-paper-line divide-y divide-paper-line">
                      {diffReport.items.map((item) => (
                        <div
                          key={item.packageName}
                          className="px-4 py-3 flex items-center justify-between gap-4 first:rounded-t-2xl last:rounded-b-2xl"
                        >
                          <div className="min-w-0">
                            <div className="text-[13.5px] font-medium text-charcoal-900 truncate">
                              {item.label}
                            </div>
                            <div className="text-[11.5px] text-charcoal-400 truncate">
                              {item.packageName} · {item.description}
                            </div>
                          </div>

                          <DiffStatusBadge status={item.status} />
                        </div>
                      ))}
                    </div>
                  )}
                </div>
              )}
            </>
          )}

          {/* ==================== TAB 3: PERSISTENT ACTION & UNDO HISTORY ==================== */}
          {tab === "history" && (
            <>
              {actionHistory.length === 0 ? (
                <div className="h-52 flex items-center justify-center text-[13px] text-charcoal-400">
                  No past cleanup sessions recorded yet
                </div>
              ) : (
                <div className="space-y-2.5">
                  {actionHistory.map((entry) => {
                    const isSameDevice = entry.deviceSerial === currentSerial;
                    const restoredSetLower = new Set(
                      entry.restoredPackages.map((p) => p.toLowerCase())
                    );

                    const isPkgRestored = (pkg: string): boolean => {
                      const lower = pkg.toLowerCase();
                      if (restoredSetLower.has(lower)) return true;
                      if (isSameDevice) {
                        const live = livePackageMap.get(lower);
                        if (live && live.state === "installed") return true;
                      }
                      return false;
                    };

                    const undoablePackages = entry.removedPackages.filter(
                      (pkg) => !isPkgRestored(pkg)
                    );
                    const isUndoingAny = undoablePackages.some((pkg) =>
                      restoringPackages.has(pkg)
                    );

                    return (
                      <div
                        key={entry.id}
                        className="rounded-2xl bg-paper-canvas border border-paper-line p-4 space-y-2.5"
                      >
                        <div className="flex flex-wrap items-center justify-between gap-3">
                          <div className="min-w-0">
                            <div className="flex items-center gap-2">
                              <Clock
                                size={13.5}
                                strokeWidth={1.7}
                                className="text-charcoal-500 shrink-0"
                              />
                              <span className="text-[13.5px] font-semibold text-charcoal-900 truncate">
                                {entry.deviceName}
                              </span>
                              <span className="text-[11.5px] text-charcoal-400 tabular-nums">
                                · {formatSessionTimestamp(entry.timestampEpoch)}
                              </span>
                            </div>

                            <div className="mt-0.5 text-[11.5px] text-charcoal-500 tabular-nums">
                              {entry.succeededCount}/{entry.totalRequested} tasks
                              completed
                              {entry.removedPackages.length > 0
                                ? ` · ${entry.removedPackages.length} apps removed`
                                : ""}
                              {entry.reclaimedBytes > 0
                                ? ` · ${formatBytes(entry.reclaimedBytes)} cleaned`
                                : ""}
                              {entry.privateDnsEnabled ? " · Private DNS" : ""}
                            </div>
                          </div>

                          {entry.removedPackages.length > 0 && (
                            <div className="shrink-0">
                              {undoablePackages.length === 0 ? (
                                <span className="px-2 py-1 rounded-lg bg-tone-sageBg text-tone-sage text-[11px] font-medium">
                                  all restored
                                </span>
                              ) : isSameDevice ? (
                                <button
                                  type="button"
                                  disabled={isUndoingAny}
                                  onClick={() =>
                                    void onUndoPackages(undoablePackages)
                                  }
                                  className="h-7 px-3 rounded-lg bg-charcoal-900 hover:bg-charcoal-800 disabled:opacity-45 text-paper-canvas text-[11.5px] font-medium inline-flex items-center gap-1.5 transition-colors duration-150 tabular-nums"
                                >
                                  {isUndoingAny ? (
                                    <RefreshCw
                                      size={11.5}
                                      strokeWidth={1.8}
                                      className="animate-spin"
                                    />
                                  ) : (
                                    <RotateCcw size={11.5} strokeWidth={1.8} />
                                  )}
                                  <span>
                                    undo {undoablePackages.length}{" "}
                                    {undoablePackages.length === 1
                                      ? "removal"
                                      : "removals"}
                                  </span>
                                </button>
                              ) : (
                                <span className="text-[11px] text-charcoal-400">
                                  connect {entry.deviceName} to undo
                                </span>
                              )}
                            </div>
                          )}
                        </div>

                        {entry.removedPackages.length > 0 && (
                          <div className="rounded-xl bg-paper-card border border-paper-line divide-y divide-paper-line">
                            {entry.removedPackages.map((pkg) => {
                              const alreadyRestored = isPkgRestored(pkg);
                              const isRestoringPkg = restoringPackages.has(pkg);
                              const label =
                                livePackageMap.get(pkg.toLowerCase())?.label ??
                                pkg;

                              return (
                                <div
                                  key={pkg}
                                  className="px-3 py-2 flex items-center justify-between gap-3 text-[12px]"
                                >
                                  <div className="min-w-0">
                                    <span className="font-medium text-charcoal-900 truncate block">
                                      {label}
                                    </span>
                                    {label !== pkg && (
                                      <span className="text-[11px] text-charcoal-400 truncate block">
                                        {pkg}
                                      </span>
                                    )}
                                  </div>

                                  {alreadyRestored ? (
                                    <span className="px-2 py-0.5 rounded bg-tone-sageBg text-tone-sage text-[10.5px] font-medium shrink-0">
                                      restored
                                    </span>
                                  ) : isSameDevice ? (
                                    <button
                                      type="button"
                                      disabled={isRestoringPkg}
                                      onClick={() => void onUndoPackages([pkg])}
                                      className="h-6 px-2.5 rounded-md bg-paper-subtle hover:bg-paper-strong disabled:opacity-45 text-charcoal-900 text-[11px] font-medium inline-flex items-center gap-1 transition-colors duration-150 shrink-0"
                                    >
                                      {isRestoringPkg ? (
                                        <RefreshCw
                                          size={10.5}
                                          strokeWidth={1.8}
                                          className="animate-spin"
                                        />
                                      ) : (
                                        <RotateCcw
                                          size={10.5}
                                          strokeWidth={1.8}
                                        />
                                      )}
                                      <span>undo</span>
                                    </button>
                                  ) : (
                                    <span className="text-[11px] text-charcoal-400 shrink-0">
                                      removed
                                    </span>
                                  )}
                                </div>
                              );
                            })}
                          </div>
                        )}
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
