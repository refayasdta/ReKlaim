import { useEffect, useMemo, useState } from "react";
import {
  Check,
  Database,
  Eye,
  FileText,
  FileVideo,
  Film,
  Image,
  Package,
  RefreshCw,
  X,
} from "lucide-react";
import { formatBytes } from "../../lib/format";
import { ipc } from "../../lib/ipc";
import type { GalleryMediaItem, StorageChecklistItem } from "../../types/device";

export type StorageModalTab = "all" | "cache" | "apk" | "media" | "gallery";
type GalleryKindFilter = "all" | "image" | "video";

interface StorageExpandedModalProps {
  open: boolean;
  initialTab?: StorageModalTab;
  serial: string;
  onClose: () => void;
  items: StorageChecklistItem[];
  checkedIds: Set<string>;
  onToggleItem: (id: string) => void;
  onSelectSafeOnly: () => void;
  onClearAll: () => void;
  galleryItems: GalleryMediaItem[];
  checkedGalleryPaths: Set<string>;
  onToggleGalleryPath: (path: string) => void;
  onSelectVisibleGallery: (paths: string[]) => void;
  onClearGallery: () => void;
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

function GalleryThumbnailCard({
  serial,
  item,
  selected,
  onToggle,
  onInspect,
}: {
  serial: string;
  item: GalleryMediaItem;
  selected: boolean;
  onToggle: () => void;
  onInspect: (previewSrc: string | null) => void;
}) {
  const [thumbSrc, setThumbSrc] = useState<string | null>(item.previewDataUrl);
  const [loaded, setLoaded] = useState<boolean>(Boolean(item.previewDataUrl));

  useEffect(() => {
    let cancelled = false;
    if (item.previewDataUrl) {
      setThumbSrc(item.previewDataUrl);
      setLoaded(true);
      return;
    }
    setLoaded(false);
    ipc
      .getGalleryThumbnail(serial, item.path, item.mediaKind, false)
      .then((res) => {
        if (!cancelled) {
          setThumbSrc(res);
          setLoaded(true);
        }
      })
      .catch(() => {
        if (!cancelled) setLoaded(true);
      });
    return () => {
      cancelled = true;
    };
  }, [serial, item.path, item.mediaKind, item.previewDataUrl]);

  const isVideo = item.mediaKind === "video";

  return (
    <div
      role="checkbox"
      aria-checked={selected}
      tabIndex={0}
      onClick={onToggle}
      onKeyDown={(e) => {
        if (e.key === "Enter" || e.key === " ") {
          e.preventDefault();
          onToggle();
        }
      }}
      className={`group relative rounded-2xl overflow-hidden border cursor-pointer select-none aspect-[4/3] bg-charcoal-900 transition-[border-color,transform] duration-150 ${
        selected
          ? "border-charcoal-900 ring-2 ring-charcoal-900 scale-[0.985]"
          : "border-paper-line hover:border-paper-lineStrong"
      }`}
    >
      {thumbSrc ? (
        <img
          src={thumbSrc}
          alt={item.fileName}
          draggable={false}
          className="w-full h-full object-cover"
        />
      ) : (
        <div className="w-full h-full flex flex-col items-center justify-center gap-1.5 bg-charcoal-800 text-paper-subtle">
          {isVideo ? (
            <Film size={22} strokeWidth={1.5} />
          ) : (
            <Image size={22} strokeWidth={1.5} />
          )}
          <span className="text-[11px] text-charcoal-400">
            {loaded ? item.mediaKind : "loading..."}
          </span>
        </div>
      )}

      {/* Top-Left Selection Checkmark */}
      <span
        className={`absolute top-2.5 left-2.5 w-6 h-6 rounded-lg border flex items-center justify-center transition-colors duration-150 ${
          selected
            ? "bg-charcoal-900 border-paper-card text-paper-card"
            : "bg-paper-card/85 border-paper-lineStrong text-transparent group-hover:border-charcoal-700"
        }`}
      >
        <Check size={13} strokeWidth={2.6} />
      </span>

      {/* Top-Right Lightbox Inspect Button */}
      <button
        type="button"
        title="Preview larger"
        onClick={(e) => {
          e.stopPropagation();
          onInspect(thumbSrc);
        }}
        className="absolute top-2.5 right-2.5 w-7 h-7 rounded-lg bg-paper-card/85 hover:bg-paper-card text-charcoal-900 border border-paper-line opacity-0 group-hover:opacity-100 flex items-center justify-center transition-opacity duration-150"
      >
        <Eye size={13} strokeWidth={1.7} />
      </button>

      {/* Bottom File & Size Strip */}
      <div className="absolute inset-x-0 bottom-0 px-2.5 py-2 bg-charcoal-900/75 backdrop-blur-sm flex items-center justify-between gap-2 text-paper-canvas">
        <div className="flex items-center gap-1.5 min-w-0">
          {isVideo && <Film size={12} strokeWidth={1.8} className="shrink-0" />}
          <span className="text-[11px] font-medium truncate">
            {item.fileName}
          </span>
        </div>
        <span className="text-[11px] font-medium tabular-nums shrink-0 text-paper-subtle">
          {formatBytes(item.sizeBytes)}
        </span>
      </div>
    </div>
  );
}

export function StorageExpandedModal({
  open,
  initialTab = "all",
  serial,
  onClose,
  items,
  checkedIds,
  onToggleItem,
  onSelectSafeOnly,
  onClearAll,
  galleryItems,
  checkedGalleryPaths,
  onToggleGalleryPath,
  onSelectVisibleGallery,
  onClearGallery,
  onRescan,
  isScanning,
}: StorageExpandedModalProps) {
  const [tab, setTab] = useState<StorageModalTab>(initialTab);
  const [galleryKind, setGalleryKind] = useState<GalleryKindFilter>("all");
  const [shouldRender, setShouldRender] = useState(open);
  const [isEntered, setIsEntered] = useState(false);

  const [inspectedItem, setInspectedItem] = useState<{
    item: GalleryMediaItem;
    src: string | null;
  } | null>(null);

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
      setInspectedItem(null);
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
      if (e.key === "Escape") {
        if (inspectedItem) setInspectedItem(null);
        else onClose();
      }
    }
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, [open, onClose, inspectedItem]);

  const filteredItems = useMemo(() => {
    return items.filter((item) => {
      if (tab === "cache") {
        return item.category === "cache" || item.category === "temp";
      }
      if (tab === "apk") return item.category === "apk";
      if (tab === "media") {
        return item.category === "media" || item.category === "large";
      }
      return true;
    });
  }, [items, tab]);

  const filteredGallery = useMemo(() => {
    return galleryItems.filter((g) => {
      if (galleryKind === "image") return g.mediaKind === "image";
      if (galleryKind === "video") return g.mediaKind === "video";
      return true;
    });
  }, [galleryItems, galleryKind]);

  const selectedBytes = useMemo(() => {
    const checklistBytes = items
      .filter((i) => checkedIds.has(i.id))
      .reduce((acc, cur) => acc + cur.sizeBytes, 0);
    const galBytes = galleryItems
      .filter((g) => checkedGalleryPaths.has(g.path))
      .reduce((acc, cur) => acc + cur.sizeBytes, 0);
    return checklistBytes + galBytes;
  }, [items, checkedIds, galleryItems, checkedGalleryPaths]);

  async function handleOpenInspector(
    item: GalleryMediaItem,
    initialSrc: string | null
  ) {
    setInspectedItem({ item, src: initialSrc });
    if (item.mediaKind === "image" && !item.previewDataUrl) {
      try {
        const hi = await ipc.getGalleryThumbnail(
          serial,
          item.path,
          item.mediaKind,
          true
        );
        if (hi) {
          setInspectedItem((prev) =>
            prev && prev.item.id === item.id ? { item, src: hi } : prev
          );
        }
      } catch {
        // keep thumbnail preview
      }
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
      {/* Off-Screen Sweeping Bigger Card */}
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
        {/* Minimal Title & Selected Total */}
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
              title="Rescan storage & gallery"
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

        {/* Segmented Control Including Device Gallery Tab */}
        <div className="flex flex-wrap items-center justify-between gap-2 shrink-0">
          <div className="inline-flex flex-wrap gap-1 p-1 rounded-xl bg-paper-subtle">
            {(
              [
                ["all", "all"],
                ["cache", "caches"],
                ["apk", "apk"],
                ["media", "files"],
                ["gallery", `gallery (${galleryItems.length})`],
              ] as [StorageModalTab, string][]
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

          {tab === "gallery" ? (
            <div className="flex items-center gap-1.5 text-[12px]">
              <div className="inline-flex gap-1 p-0.5 rounded-lg bg-paper-subtle mr-1">
                {(
                  [
                    ["all", "all"],
                    ["image", "photos"],
                    ["video", "videos"],
                  ] as [GalleryKindFilter, string][]
                ).map(([k, lbl]) => (
                  <button
                    key={k}
                    type="button"
                    onClick={() => setGalleryKind(k)}
                    className={`h-6 px-2.5 rounded-md text-[11.5px] transition-colors duration-150 ${
                      galleryKind === k
                        ? "bg-paper-card text-charcoal-900 font-medium shadow-macos-pill"
                        : "text-charcoal-500 hover:text-charcoal-900"
                    }`}
                  >
                    {lbl}
                  </button>
                ))}
              </div>
              <button
                type="button"
                onClick={() =>
                  onSelectVisibleGallery(filteredGallery.map((g) => g.path))
                }
                className="h-7 px-2.5 rounded-lg bg-paper-subtle hover:bg-paper-strong text-charcoal-800 transition-colors duration-150"
              >
                select visible
              </button>
              <button
                type="button"
                onClick={onClearGallery}
                className="h-7 px-2.5 rounded-lg bg-paper-subtle hover:bg-paper-strong text-charcoal-500 hover:text-charcoal-900 transition-colors duration-150"
              >
                clear
              </button>
            </div>
          ) : (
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
          )}
        </div>

        {/* Main Content: Either Visual Device Gallery Grid OR Checklist */}
        <div className="flex-1 min-h-0 overflow-y-auto pr-0.5">
          {tab === "gallery" ? (
            filteredGallery.length === 0 ? (
              <div className="h-full flex items-center justify-center text-[13px] text-charcoal-400">
                No photos or videos found in DCIM, Pictures, or Movies
              </div>
            ) : (
              <div className="grid grid-cols-2 sm:grid-cols-3 xl:grid-cols-4 gap-3 pb-1">
                {filteredGallery.map((gItem) => (
                  <GalleryThumbnailCard
                    key={gItem.id}
                    serial={serial}
                    item={gItem}
                    selected={checkedGalleryPaths.has(gItem.path)}
                    onToggle={() => onToggleGalleryPath(gItem.path)}
                    onInspect={(src) => handleOpenInspector(gItem, src)}
                  />
                ))}
              </div>
            )
          ) : filteredItems.length === 0 ? (
            <div className="h-full flex items-center justify-center text-[13px] text-charcoal-400">
              No items
            </div>
          ) : (
            <div className="rounded-2xl bg-paper-canvas border border-paper-line divide-y divide-paper-line">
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

        {/* Inline Lightbox Media Preview Overlay */}
        {inspectedItem && (
          <div
            className="absolute inset-0 z-30 bg-charcoal-900/75 backdrop-blur-md flex flex-col items-center justify-between p-6"
            onClick={() => setInspectedItem(null)}
          >
            <div
              className="w-full flex items-center justify-between text-paper-canvas"
              onClick={(e) => e.stopPropagation()}
            >
              <div className="min-w-0">
                <div className="text-[14px] font-medium truncate">
                  {inspectedItem.item.fileName}
                </div>
                <div className="text-[11.5px] text-paper-subtle truncate">
                  {inspectedItem.item.path} ·{" "}
                  {formatBytes(inspectedItem.item.sizeBytes)}
                </div>
              </div>
              <button
                type="button"
                onClick={() => setInspectedItem(null)}
                className="w-8 h-8 rounded-full bg-paper-card/20 hover:bg-paper-card/30 text-paper-canvas flex items-center justify-center"
              >
                <X size={15} strokeWidth={1.8} />
              </button>
            </div>

            <div
              className="flex-1 min-h-0 flex items-center justify-center py-4"
              onClick={(e) => e.stopPropagation()}
            >
              {inspectedItem.src ? (
                <img
                  src={inspectedItem.src}
                  alt={inspectedItem.item.fileName}
                  className="max-h-full max-w-full rounded-2xl object-contain shadow-macos-sheet"
                />
              ) : (
                <div className="px-6 py-8 rounded-2xl bg-charcoal-800 text-paper-subtle text-[13px]">
                  No frame preview cached for this video file
                </div>
              )}
            </div>

            <div
              className="flex items-center gap-3"
              onClick={(e) => e.stopPropagation()}
            >
              <button
                type="button"
                onClick={() => onToggleGalleryPath(inspectedItem.item.path)}
                className={`h-10 px-5 rounded-xl text-[13px] font-medium transition-colors duration-150 ${
                  checkedGalleryPaths.has(inspectedItem.item.path)
                    ? "bg-tone-clay text-paper-card"
                    : "bg-paper-card text-charcoal-900"
                }`}
              >
                {checkedGalleryPaths.has(inspectedItem.item.path)
                  ? "selected for deletion"
                  : "select to delete"}
              </button>
            </div>
          </div>
        )}
      </div>
    </div>
  );
}
