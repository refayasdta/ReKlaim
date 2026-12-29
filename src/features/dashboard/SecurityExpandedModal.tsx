import { useEffect, useMemo, useState } from "react";
import {
  AlertTriangle,
  Check,
  Copy,
  Fingerprint,
  Globe,
  KeyRound,
  RefreshCw,
  Search,
  ShieldAlert,
  ShieldCheck,
  Trash2,
  X,
} from "lucide-react";
import { formatBytes } from "../../lib/format";
import { ipc } from "../../lib/ipc";
import type {
  ApkHashResult,
  HashReputationResult,
  SecurityFinding,
  SecurityOverview,
} from "../../types/device";

export type SecurityModalTab = "all" | "high" | "review" | "sideloaded";
type ReputationProvider = "malwarebazaar" | "virustotal";

interface SecurityExpandedModalProps {
  open: boolean;
  initialTab?: SecurityModalTab;
  serial: string;
  onClose: () => void;
  overview: SecurityOverview | null;
  isScanning: boolean;
  onRescan: () => void;
  queuedRemovalPackages: Set<string>;
  onToggleQueueRemoval: (packageName: string) => void;
}

function SeverityIconBox({ severity }: { severity: string }) {
  if (severity === "high") {
    return (
      <div className="w-8 h-8 rounded-xl bg-tone-clayBg text-tone-clay flex items-center justify-center shrink-0">
        <ShieldAlert size={15} strokeWidth={1.7} />
      </div>
    );
  }
  if (severity === "review") {
    return (
      <div className="w-8 h-8 rounded-xl bg-tone-ochreBg text-tone-ochre flex items-center justify-center shrink-0">
        <AlertTriangle size={15} strokeWidth={1.7} />
      </div>
    );
  }
  return (
    <div className="w-8 h-8 rounded-xl bg-paper-subtle text-charcoal-700 flex items-center justify-center shrink-0">
      <ShieldCheck size={15} strokeWidth={1.7} />
    </div>
  );
}

function RiskScoreBadge({ score, severity }: { score: number; severity: string }) {
  if (severity === "high") {
    return (
      <span className="px-2 py-0.5 rounded-md bg-tone-clayBg text-tone-clay text-[11px] font-medium tabular-nums shrink-0">
        risk {score}/100
      </span>
    );
  }
  if (severity === "review") {
    return (
      <span className="px-2 py-0.5 rounded-md bg-tone-ochreBg text-tone-ochre text-[11px] font-medium tabular-nums shrink-0">
        risk {score}/100
      </span>
    );
  }
  return (
    <span className="px-2 py-0.5 rounded-md bg-paper-subtle text-charcoal-500 text-[11px] font-medium tabular-nums shrink-0">
      risk {score}/100
    </span>
  );
}

function ReputationBadge({ rep }: { rep: HashReputationResult }) {
  if (rep.verdict === "malicious") {
    return (
      <span className="px-2 py-0.5 rounded bg-tone-clayBg text-tone-clay text-[10.5px] font-medium shrink-0">
        malicious
      </span>
    );
  }
  if (rep.verdict === "suspicious") {
    return (
      <span className="px-2 py-0.5 rounded bg-tone-ochreBg text-tone-ochre text-[10.5px] font-medium shrink-0">
        suspicious
      </span>
    );
  }
  if (rep.verdict === "clean") {
    return (
      <span className="px-2 py-0.5 rounded bg-tone-sageBg text-tone-sage text-[10.5px] font-medium shrink-0">
        clean
      </span>
    );
  }
  return (
    <span className="px-2 py-0.5 rounded bg-paper-subtle text-charcoal-500 text-[10.5px] font-medium shrink-0">
      not listed
    </span>
  );
}

export function SecurityExpandedModal({
  open,
  initialTab = "all",
  serial,
  onClose,
  overview,
  isScanning,
  onRescan,
  queuedRemovalPackages,
  onToggleQueueRemoval,
}: SecurityExpandedModalProps) {
  const [tab, setTab] = useState<SecurityModalTab>(initialTab);
  const [query, setQuery] = useState("");
  const [provider, setProvider] = useState<ReputationProvider>("malwarebazaar");
  const [showKeyInput, setShowKeyInput] = useState(false);
  const [apiKey, setApiKey] = useState("");

  const [hashesByPkg, setHashesByPkg] = useState<Record<string, ApkHashResult>>(
    {}
  );
  const [hashingPkgs, setHashingPkgs] = useState<Set<string>>(new Set());
  const [hashErrors, setHashErrors] = useState<Record<string, string>>({});

  const [reputationByHash, setReputationByHash] = useState<
    Record<string, HashReputationResult>
  >({});
  const [checkingHashes, setCheckingHashes] = useState<Set<string>>(new Set());
  const [lookupErrors, setLookupErrors] = useState<Record<string, string>>({});
  const [copiedPkg, setCopiedPkg] = useState<string | null>(null);

  const [shouldRender, setShouldRender] = useState(open);
  const [isEntered, setIsEntered] = useState(false);

  useEffect(() => {
    if (open) {
      setTab(initialTab);
    }
  }, [open, initialTab]);

  // Reset per-device APK hashes when switching devices
  useEffect(() => {
    setHashesByPkg({});
    setHashErrors({});
    setLookupErrors({});
  }, [serial]);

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
      if (e.key === "Escape") onClose();
    }
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, [open, onClose]);

  const findings = useMemo(() => overview?.findings ?? [], [overview]);
  const normalizedQuery = query.trim().toLowerCase();

  const filteredFindings = useMemo(() => {
    return findings.filter((f) => {
      if (tab === "high" && f.severity !== "high") return false;
      if (tab === "review" && f.severity !== "review") return false;
      if (tab === "sideloaded" && !f.isSideloaded) return false;

      if (!normalizedQuery) return true;
      return (
        f.packageName.toLowerCase().includes(normalizedQuery) ||
        f.label.toLowerCase().includes(normalizedQuery) ||
        f.installer.toLowerCase().includes(normalizedQuery) ||
        f.riskNote.toLowerCase().includes(normalizedQuery) ||
        f.riskTags.some((t) => t.toLowerCase().includes(normalizedQuery))
      );
    });
  }, [findings, tab, normalizedQuery]);

  async function handleHashSingle(finding: SecurityFinding) {
    const pkg = finding.packageName;
    if (hashingPkgs.has(pkg)) return;

    setHashingPkgs((prev) => new Set(prev).add(pkg));
    setHashErrors((prev) => {
      const next = { ...prev };
      delete next[pkg];
      return next;
    });

    try {
      const res = await ipc.hashDeviceApk(serial, pkg, finding.apkPath);
      setHashesByPkg((prev) => ({ ...prev, [pkg]: res }));
    } catch (err) {
      setHashErrors((prev) => ({ ...prev, [pkg]: String(err) }));
    } finally {
      setHashingPkgs((prev) => {
        const next = new Set(prev);
        next.delete(pkg);
        return next;
      });
    }
  }

  async function handleHashVisible() {
    const targets = filteredFindings.filter(
      (f) => !hashesByPkg[f.packageName] && !hashingPkgs.has(f.packageName)
    );
    for (const f of targets) {
      await handleHashSingle(f);
    }
  }

  async function handleLookupHash(sha256: string) {
    const key = `${provider}:${sha256}`;
    if (checkingHashes.has(key)) return;

    if (provider === "virustotal" && !apiKey.trim()) {
      setShowKeyInput(true);
      setLookupErrors((prev) => ({
        ...prev,
        [sha256]: "Paste your VirusTotal API key in the toolbar above first",
      }));
      return;
    }

    setCheckingHashes((prev) => new Set(prev).add(key));
    setLookupErrors((prev) => {
      const next = { ...prev };
      delete next[sha256];
      return next;
    });

    try {
      const rep = await ipc.lookupApkHashReputation({
        sha256,
        provider,
        apiKey: apiKey.trim() || null,
      });
      setReputationByHash((prev) => ({ ...prev, [sha256]: rep }));
    } catch (err) {
      setLookupErrors((prev) => ({ ...prev, [sha256]: String(err) }));
    } finally {
      setCheckingHashes((prev) => {
        const next = new Set(prev);
        next.delete(key);
        return next;
      });
    }
  }

  function handleCopySha(pkg: string, sha256: string) {
    void navigator.clipboard?.writeText(sha256);
    setCopiedPkg(pkg);
    window.setTimeout(() => {
      setCopiedPkg((cur) => (cur === pkg ? null : cur));
    }, 1400);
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
        className="fixed top-5 bottom-5 right-6 left-6 lg:left-[21%] rounded-[26px] bg-paper-card border border-paper-lineStrong shadow-macos-sheet p-6 sm:p-7 flex flex-col justify-between gap-3.5 overflow-hidden will-change-transform"
        onClick={(e) => e.stopPropagation()}
      >
        {/* Header */}
        <div className="flex items-center justify-between gap-4 shrink-0">
          <div className="flex items-baseline gap-3 min-w-0">
            <h2 className="text-[21px] font-medium text-charcoal-900 tracking-tight">
              security auditor
            </h2>
            {overview && (
              <span className="text-[12px] text-charcoal-400 tabular-nums truncate">
                {overview.totalUserApps} user apps · {overview.verifiedStoreCount}{" "}
                store-verified · {overview.sideloadedCount} sideloaded
              </span>
            )}
          </div>

          <div className="flex items-center gap-2.5 shrink-0">
            <span className="text-[13.5px] font-medium text-charcoal-900 tabular-nums">
              {overview?.highRiskCount ?? 0} high risk ·{" "}
              {overview?.reviewCount ?? 0} review
            </span>
            <button
              type="button"
              disabled={isScanning}
              onClick={onRescan}
              title="Rescan offline permissions & installers"
              className="w-8 h-8 rounded-xl bg-paper-subtle hover:bg-paper-strong disabled:opacity-50 text-charcoal-700 flex items-center justify-center transition-colors duration-150"
            >
              <RefreshCw
                size={14}
                strokeWidth={1.6}
                className={isScanning ? "animate-spin" : ""}
              />
            </button>
          </div>
        </div>

        {/* Segmented Severity Filter + Search + Opt-In Hash Controls */}
        <div className="flex flex-wrap items-center justify-between gap-2 shrink-0">
          <div className="inline-flex flex-wrap gap-1 p-1 rounded-xl bg-paper-subtle">
            {(
              [
                ["all", `all (${findings.length})`],
                ["high", `high risk (${overview?.highRiskCount ?? 0})`],
                ["review", `review (${overview?.reviewCount ?? 0})`],
                ["sideloaded", "sideloaded"],
              ] as [SecurityModalTab, string][]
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

          <div className="flex flex-wrap items-center gap-1.5 text-[12px]">
            {/* Search Box */}
            <div className="h-7 w-44 sm:w-48 rounded-lg bg-paper-canvas border border-paper-line focus-within:border-paper-lineStrong px-2.5 flex items-center gap-1.5">
              <Search
                size={12.5}
                strokeWidth={1.7}
                className="text-charcoal-400 shrink-0"
              />
              <input
                type="text"
                value={query}
                onChange={(e) => setQuery(e.target.value)}
                placeholder="search app or perm..."
                className="w-full bg-transparent outline-none text-[12px] text-charcoal-900 placeholder:text-charcoal-400"
              />
              {query && (
                <button
                  type="button"
                  onClick={() => setQuery("")}
                  className="text-charcoal-400 hover:text-charcoal-800 flex items-center justify-center shrink-0"
                >
                  <X size={12} strokeWidth={1.8} />
                </button>
              )}
            </div>

            {/* Hash Provider Selector (Hash-Only Opt-In Lookup) */}
            <div className="inline-flex gap-0.5 p-0.5 rounded-lg bg-paper-subtle">
              {(
                [
                  ["malwarebazaar", "MalwareBazaar"],
                  ["virustotal", "VirusTotal"],
                ] as [ReputationProvider, string][]
              ).map(([pKey, pLabel]) => (
                <button
                  key={pKey}
                  type="button"
                  onClick={() => {
                    setProvider(pKey);
                    if (pKey === "virustotal" && !apiKey.trim()) {
                      setShowKeyInput(true);
                    }
                  }}
                  className={`h-6 px-2 rounded-md text-[11.5px] transition-colors duration-150 ${
                    provider === pKey
                      ? "bg-paper-card text-charcoal-900 font-medium shadow-macos-pill"
                      : "text-charcoal-500 hover:text-charcoal-900"
                  }`}
                >
                  {pLabel}
                </button>
              ))}
            </div>

            <button
              type="button"
              title="Optional VirusTotal or MalwareBazaar API key"
              onClick={() => setShowKeyInput((v) => !v)}
              className={`h-7 px-2 rounded-lg border text-[11.5px] inline-flex items-center gap-1 transition-colors duration-150 ${
                showKeyInput || apiKey.trim()
                  ? "bg-paper-card border-paper-lineStrong text-charcoal-900"
                  : "bg-paper-subtle border-transparent text-charcoal-600 hover:text-charcoal-900"
              }`}
            >
              <KeyRound size={11.5} strokeWidth={1.7} />
              <span>key</span>
            </button>

            <button
              type="button"
              disabled={filteredFindings.length === 0 || hashingPkgs.size > 0}
              onClick={() => void handleHashVisible()}
              className="h-7 px-2.5 rounded-lg bg-paper-subtle hover:bg-paper-strong disabled:opacity-40 text-charcoal-800 inline-flex items-center gap-1 transition-colors duration-150"
            >
              <Fingerprint size={12} strokeWidth={1.7} />
              <span>hash visible</span>
            </button>
          </div>
        </div>

        {/* Optional API Key Bar (Kept in local session memory; only SHA-256 hashes ever leave the device) */}
        {showKeyInput && (
          <div className="rounded-xl bg-paper-canvas border border-paper-line px-3.5 py-2 flex items-center justify-between gap-3 shrink-0">
            <div className="flex items-center gap-2 flex-1 min-w-0">
              <KeyRound
                size={13}
                strokeWidth={1.7}
                className="text-charcoal-500 shrink-0"
              />
              <input
                type="password"
                value={apiKey}
                onChange={(e) => setApiKey(e.target.value)}
                placeholder={
                  provider === "virustotal"
                    ? "VirusTotal v3 API key (only 64-char SHA-256 hashes are sent, never APK files)..."
                    : "Optional abuse.ch MalwareBazaar Auth-Key (only SHA-256 hashes are sent)..."
                }
                className="w-full bg-transparent outline-none text-[12px] text-charcoal-900 placeholder:text-charcoal-400"
              />
            </div>
            <button
              type="button"
              onClick={() => setShowKeyInput(false)}
              className="text-[11.5px] text-charcoal-500 hover:text-charcoal-900 shrink-0"
            >
              done
            </button>
          </div>
        )}

        {/* Main Findings List */}
        <div className="flex-1 min-h-0 overflow-y-auto pr-0.5">
          {filteredFindings.length === 0 ? (
            <div className="h-full flex flex-col items-center justify-center gap-1.5 text-[13px] text-charcoal-400">
              <ShieldCheck
                size={22}
                strokeWidth={1.6}
                className="text-tone-sage"
              />
              <span>
                {normalizedQuery || tab !== "all"
                  ? "No findings match this filter"
                  : "All user apps verified from official stores with no risky privilege combos"}
              </span>
            </div>
          ) : (
            <div className="rounded-2xl bg-paper-canvas border border-paper-line divide-y divide-paper-line">
              {filteredFindings.map((finding) => {
                const pkg = finding.packageName;
                const hashRes = hashesByPkg[pkg];
                const isHashing = hashingPkgs.has(pkg);
                const hashErr = hashErrors[pkg];

                const rep = hashRes
                  ? reputationByHash[hashRes.sha256]
                  : undefined;
                const isCheckingRep = hashRes
                  ? checkingHashes.has(`${provider}:${hashRes.sha256}`)
                  : false;
                const repErr = hashRes
                  ? lookupErrors[hashRes.sha256]
                  : undefined;

                const isQueuedForRemoval = queuedRemovalPackages.has(pkg);

                return (
                  <div
                    key={pkg}
                    className="px-4 py-3.5 space-y-2.5 first:rounded-t-2xl last:rounded-b-2xl"
                  >
                    <div className="flex items-start justify-between gap-4">
                      <div className="flex items-start gap-3 min-w-0">
                        <SeverityIconBox severity={finding.severity} />

                        <div className="min-w-0 space-y-1">
                          <div className="flex flex-wrap items-center gap-1.5">
                            <span className="text-[13.5px] font-medium text-charcoal-900">
                              {finding.label}
                            </span>
                            <RiskScoreBadge
                              score={finding.riskScore}
                              severity={finding.severity}
                            />
                            {finding.riskTags.map((tag) => (
                              <span
                                key={tag}
                                className="px-1.5 py-0.5 rounded bg-paper-subtle text-charcoal-700 text-[10.5px] font-medium"
                              >
                                {tag}
                              </span>
                            ))}
                          </div>

                          <div className="text-[11.5px] text-charcoal-500">
                            <span className="font-medium text-charcoal-700">
                              {finding.packageName}
                            </span>{" "}
                            · {finding.installer}
                          </div>

                          <div className="text-[11.5px] text-charcoal-400">
                            {finding.riskNote}
                          </div>
                        </div>
                      </div>

                      {/* Opt-In Hash, Reputation Lookup & Removal Queue Actions */}
                      <div className="flex items-center gap-1.5 shrink-0">
                        {!hashRes ? (
                          <button
                            type="button"
                            disabled={isHashing}
                            onClick={() => void handleHashSingle(finding)}
                            className="h-7 px-2.5 rounded-lg bg-paper-card hover:bg-paper-subtle border border-paper-line disabled:opacity-45 text-[11.5px] font-medium text-charcoal-800 inline-flex items-center gap-1.5 transition-colors duration-150"
                          >
                            {isHashing ? (
                              <RefreshCw
                                size={11.5}
                                strokeWidth={1.7}
                                className="animate-spin"
                              />
                            ) : (
                              <Fingerprint size={11.5} strokeWidth={1.7} />
                            )}
                            <span>{isHashing ? "hashing..." : "hash apk"}</span>
                          </button>
                        ) : (
                          <button
                            type="button"
                            disabled={isCheckingRep}
                            onClick={() => void handleLookupHash(hashRes.sha256)}
                            className="h-7 px-2.5 rounded-lg bg-paper-card hover:bg-paper-subtle border border-paper-line disabled:opacity-45 text-[11.5px] font-medium text-charcoal-800 inline-flex items-center gap-1.5 transition-colors duration-150"
                          >
                            {isCheckingRep ? (
                              <RefreshCw
                                size={11.5}
                                strokeWidth={1.7}
                                className="animate-spin"
                              />
                            ) : (
                              <Globe size={11.5} strokeWidth={1.7} />
                            )}
                            <span>
                              {isCheckingRep ? "checking..." : "check hash"}
                            </span>
                          </button>
                        )}

                        <button
                          type="button"
                          onClick={() => onToggleQueueRemoval(pkg)}
                          className={`h-7 px-2.5 rounded-lg text-[11.5px] font-medium inline-flex items-center gap-1 transition-colors duration-150 ${
                            isQueuedForRemoval
                              ? "bg-tone-clay text-paper-card"
                              : "bg-paper-subtle hover:bg-paper-strong text-charcoal-800"
                          }`}
                        >
                          {isQueuedForRemoval ? (
                            <>
                              <Check size={11.5} strokeWidth={2.2} />
                              <span>queued</span>
                            </>
                          ) : (
                            <>
                              <Trash2 size={11.5} strokeWidth={1.7} />
                              <span>remove</span>
                            </>
                          )}
                        </button>
                      </div>
                    </div>

                    {/* On-Device SHA-256 Digest & Hash-Only Reputation Result Strip */}
                    {(hashRes || hashErr) && (
                      <div className="rounded-xl bg-paper-card border border-paper-line px-3 py-2 flex flex-wrap items-center justify-between gap-2 text-[11.5px]">
                        {hashErr ? (
                          <span className="text-tone-clay">{hashErr}</span>
                        ) : hashRes ? (
                          <>
                            <div className="flex items-center gap-2 min-w-0 tabular-nums">
                              <span className="text-charcoal-400 shrink-0">
                                sha256
                              </span>
                              <code className="text-[11px] text-charcoal-800 truncate max-w-[260px] sm:max-w-[360px]">
                                {hashRes.sha256}
                              </code>
                              <button
                                type="button"
                                title="Copy SHA-256 hash"
                                onClick={() =>
                                  handleCopySha(pkg, hashRes.sha256)
                                }
                                className="text-charcoal-400 hover:text-charcoal-900 inline-flex items-center gap-1 shrink-0"
                              >
                                {copiedPkg === pkg ? (
                                  <Check
                                    size={11.5}
                                    strokeWidth={2.2}
                                    className="text-tone-sage"
                                  />
                                ) : (
                                  <Copy size={11.5} strokeWidth={1.7} />
                                )}
                              </button>
                              {hashRes.sizeBytes != null && (
                                <span className="text-charcoal-400 shrink-0">
                                  · {formatBytes(hashRes.sizeBytes)}
                                </span>
                              )}
                            </div>

                            {repErr ? (
                              <span className="text-tone-clay text-[11px]">
                                {repErr}
                              </span>
                            ) : rep ? (
                              <div className="flex items-center gap-2 min-w-0">
                                <ReputationBadge rep={rep} />
                                <span className="text-charcoal-600 truncate">
                                  {rep.summary}
                                </span>
                              </div>
                            ) : (
                              <span className="text-charcoal-400 text-[11px]">
                                hashed locally on phone · click &lsquo;check
                                hash&rsquo; for hash-only lookup
                              </span>
                            )}
                          </>
                        ) : null}
                      </div>
                    )}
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
