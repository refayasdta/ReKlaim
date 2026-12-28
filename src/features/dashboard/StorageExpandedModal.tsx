import { useEffect, useMemo, useState } from "react";
import {
  Check,
  Database,
  FileText,
  FileVideo,
  Image,
  Package,
  RefreshCw,
} from "lucide-react";
import { formatBytes } from "../../lib/format";
import type { StorageChecklistItem } from "../../types/device";

type CategoryFilter = "all" | "cache" | "apk" | "media";

interface StorageExpandedModalProps {
  open: boolean;
  onClose: () => void;
  items: StorageChecklistItem[];
  checkedIds: Set<string>;
  onToggleItem: (id: string) => void;
  onSelectSafeOnly: () => void;
  onClearAll: () => void;
  onRescan: () => void;
  isScanning: boolean;
}

function FileKindIcon({ item }: { item: StorageChecklistItem }) {
  const lower = item.path.toLowerCase();
  if (item.category === "apk" || lower.endsWith(".apk") || lower.endsWith(".xapk")) {
    return <Package size={15} strokeWidth={1.6} className="text-charcoal-700 shrink-0" />;
  }
  if (
    item.category === "media" ||
    item.category === "large" ||
    lower.endsWith(".mp4") ||
    lower.endsWith(".mkv")
  ) {
    return <FileVideo size={15} strokeWidth={1.6} className="text-charcoal-700 shrink-0" />;
  }
  if (lower.includes("thumbnail") || lower.endsWith(".jpg") || lower.endsWith(".png")) {
    return <Image size={15} strokeWidth={1.6} className="text-charcoal-700 shrink-0" />;
  }
  if (item.category === "temp" || lower.includes("log")) {
    return <FileText size={15} strokeWidth={1.6} className="text-charcoal-700 shrink-0" />;
  }
  return <Database size={15} strokeWidth={1.6} className="text-charcoal-700 shrink-0" />;
}

/**
 * Off-screen sweeping bigger-card replacement animation modeled after reference video 2 (main.mp4):
 * - Mounts off-screen right with slight card tilt (`translate3d(112%, 20px, 0) rotate(3.8deg)`)
 * - Sweeps onto screen with spring deceleration (`cubic-bezier(0.19, 1, 0.22, 1)`) to replace the small card
 * - On click-outside or Escape, tilts and glides smoothly back off-screen right before unmounting
 */
export function StorageExpandedModal({
  open,
  onClose,
  items,
  checkedIds,
  onToggleItem,
  onSelectSafeOnly,
  onClearAll,
  onRescan,
  isScanning,
}: StorageExpandedModalProps) {
  const [filter, setFilter] = useState<CategoryFilter>("all");
  const [shouldRender, setShouldRender] = useState(open);
  const [isEntered, setIsEntered] = useState(false);

  useEffect(() => {
    let raf1 = 0;
    let raf2 = 0;
    let exitTimer = 0;

    if (open) {
      setShouldRender(true);
      // Double rAF guarantees initial off-screen transform paints before transitioning in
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

  const filteredItems = useMemo(() => {
    return items.filter((item) => {
      if (filter === "cache") {
        return item.category === "cache" || item.category === "temp";
      }
      if (filter === "apk") return item.category === "apk";
      if (filter === "media") {
        return item.category === "media" || item.category === "large";
      }
      return true;
    });
  }, [items, filter]);

  const selectedBytes = useMemo(() => {
    return items
      .filter((i) => checkedIds.has(i.id))
      .reduce((acc, cur) => acc + cur.sizeBytes, 0);
  }, [items, checkedIds]);

  if (!shouldRender) return null;

  return (
    <div
      className={`fixed inset-0 z-50 overflow-hidden transition-[background-color,backdrop-filter] duration-300 ${
        isEntered
          ? "bg-charcoal-900/16 backdrop-blur-[2px]"
          : "bg-charcoal-900/0 backdrop-blur-0 pointer-events-none"
      }`}
      onClick={onClose}
    >
      {/* Bigger Card Sweeping In From Off-Screen Right & Tilting Straight */}
      <div
        style={{
          transform: isEntered
            ? "translate3d(0%, 0px, 0) rotate(0deg)"
            : "translate3d(112%, 22px, 0) rotate(3.8deg)",
          transition: isEntered
            ? "transform 500ms cubic-bezier(0.19, 1, 0.22, 1)"
            : "transform 360ms cubic-bezier(0.32, 0, 0.67, 0)",
        }}
        className="fixed top-5 bottom-5 right-6 left-6 lg:left-[21%] rounded-[26px] bg-paper-card/95 backdrop-blur-2xl border border-paper-lineStrong/90 shadow-macos-sheet p-6 sm:p-7 flex flex-col justify-between gap-4 overflow-hidden will-change-transform"
        onClick={(e) => e.stopPropagation()}
      >
        <div className="flex items-center justify-between gap-4 shrink-0">
          <h2 className="text-[21px] font-medium text-charcoal-900 tracking-tight">
            storage & cleaner
          </h2>

          <div className="flex items-center gap-2.5">
            <span className="text-[14px] font-medium text-charcoal-900 tabular-nums">
              {formatBytes(selectedBytes)}
            </span>
            <button
              type="button"
              disabled={isScanning}
              onClick={onRescan}
              title="Rescan storage"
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

        {/* macOS Segmented Filter Control + Quick Reset */}
        <div className="flex flex-wrap items-center justify-between gap-2 shrink-0">
          <div className="inline-flex flex-wrap gap-1 p-1 rounded-xl bg-paper-subtle">
            {(
              [
                ["all", "all"],
                ["cache", "caches"],
                ["apk", "apk"],
                ["media", "media"],
              ] as [CategoryFilter, string][]
            ).map(([key, label]) => (
              <button
                key={key}
                type="button"
                onClick={() => setFilter(key)}
                className={`h-7 px-3 rounded-[9px] text-[12px] transition-colors duration-150 ${
                  filter === key
                    ? "bg-paper-card text-charcoal-900 font-medium shadow-macos-pill"
                    : "text-charcoal-500 hover:text-charcoal-900"
                }`}
              >
                {label}
              </button>
            ))}
          </div>

          <div className="flex items-center gap-1.5 text-[12px]">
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
          </div>
        </div>

        {/* macOS Grouped Inset Checklist */}
        <div className="flex-1 min-h-0 overflow-y-auto pr-0.5">
          {filteredItems.length === 0 ? (
            <div className="h-full flex items-center justify-center text-[13px] text-charcoal-400">
              No items
            </div>
          ) : (
            <div className="rounded-2xl bg-paper-canvas/85 border border-paper-line divide-y divide-paper-line">
              {filteredItems.map((item) => {
                const checked = checkedIds.has(item.id);
                return (
                  <div
                    key={item.id}
                    role="checkbox"
                    aria-checked={checked}
                    tabIndex={0}
                    onClick={() => onToggleItem(item.id)}
                    onKeyDown={(e) => {
                      if (e.key === "Enter" || e.key === " ") {
                        e.preventDefault();
                        onToggleItem(item.id);
                      }
                    }}
                    className={`cursor-pointer px-4 py-3 flex items-center justify-between gap-4 transition-colors duration-150 select-none first:rounded-t-2xl last:rounded-b-2xl ${
                      checked ? "bg-paper-card" : "hover:bg-paper-subtle/50"
                    }`}
                  >
                    <div className="flex items-center gap-3 min-w-0">
                      <span
                        className={`w-[18px] h-[18px] rounded-[6px] border flex items-center justify-center shrink-0 transition-colors duration-150 ${
                          checked
                            ? "bg-charcoal-900 border-charcoal-900 text-paper-canvas"
                            : "bg-paper-card border-paper-lineStrong"
                        }`}
                      >
                        {checked && <Check size={12} strokeWidth={2.5} />}
                      </span>

                      <div className="w-8 h-8 rounded-xl bg-paper-subtle flex items-center justify-center shrink-0">
                        <FileKindIcon item={item} />
                      </div>

                      <div className="min-w-0">
                        <div className="flex items-center gap-2">
                          <span className="text-[13.5px] font-medium text-charcoal-900 truncate">
                            {item.title}
                          </span>
                          {!item.safeByDefault && (
                            <span className="px-1.5 py-0.5 rounded bg-tone-ochreBg text-tone-ochre text-[10px] font-medium shrink-0">
                              review
                            </span>
                          )}
                        </div>
                        <div className="text-[11.5px] text-charcoal-400 truncate">
                          {item.path}
                        </div>
                      </div>
                    </div>

                    <div className="text-[13.5px] font-medium text-charcoal-900 tabular-nums shrink-0">
                      {formatBytes(item.sizeBytes)}
                    </div>
                  </div>
                );
              })}
            </div>
          )}
        </div>
      </div>
    </div>
  );
}
