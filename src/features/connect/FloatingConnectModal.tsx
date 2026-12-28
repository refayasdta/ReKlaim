import { useState } from "react";
import {
  Cable,
  Download,
  RefreshCw,
  Smartphone,
  Wifi,
  X,
} from "lucide-react";
import { ipc } from "../../lib/ipc";
import { transportLabel } from "../../lib/format";
import { useAppStore } from "../../store/AppContext";

type ConnectMethod = "wired" | "wireless";

export function FloatingConnectModal() {
  const {
    isConnectModalOpen,
    setIsConnectModalOpen,
    adbStatus,
    isProvisioning,
    provisionProgress,
    provisionError,
    installAdb,
    mockMode,
    toggleMockMode,
    authorizeMockDevice,
    devices,
    isPollingDevices,
    refreshDevices,
    mdnsServices,
    isLoadingTelemetry,
    telemetryError,
    selectAndInspectDevice,
  } = useAppStore();

  const [method, setMethod] = useState<ConnectMethod>("wired");

  const [pairAddress, setPairAddress] = useState("");
  const [pairingCode, setPairingCode] = useState("");
  const [connectAddress, setConnectAddress] = useState("");
  const [isBusyWireless, setIsBusyWireless] = useState(false);
  const [wirelessFeedback, setWirelessFeedback] = useState<{
    ok: boolean;
    text: string;
  } | null>(null);

  if (!isConnectModalOpen) return null;

  const canQuery = Boolean(adbStatus?.ready || mockMode);

  async function handlePair(e: React.FormEvent) {
    e.preventDefault();
    setIsBusyWireless(true);
    setWirelessFeedback(null);
    try {
      const res = await ipc.pairWireless(pairAddress, pairingCode);
      setWirelessFeedback({ ok: res.success, text: res.message });
      if (res.success) {
        setPairingCode("");
      }
    } catch (err) {
      setWirelessFeedback({ ok: false, text: String(err) });
    } finally {
      setIsBusyWireless(false);
    }
  }

  async function handleWirelessConnect(e: React.FormEvent) {
    e.preventDefault();
    setIsBusyWireless(true);
    setWirelessFeedback(null);
    try {
      const res = await ipc.connectWireless(connectAddress);
      setWirelessFeedback({ ok: res.success, text: res.message });
      if (res.success) {
        await refreshDevices();
        await selectAndInspectDevice(res.address);
      }
    } catch (err) {
      setWirelessFeedback({ ok: false, text: String(err) });
    } finally {
      setIsBusyWireless(false);
    }
  }

  return (
    <div
      className="fixed inset-0 z-50 bg-charcoal-900/18 backdrop-blur-[3px] flex items-center justify-center p-6"
      onClick={() => setIsConnectModalOpen(false)}
    >
      {/* macOS Frosted Vibrancy Floating Sheet */}
      <div
        className="w-full max-w-[440px] rounded-[26px] bg-paper-card/95 backdrop-blur-2xl border border-paper-lineStrong/90 shadow-macos-sheet p-6 space-y-4"
        onClick={(e) => e.stopPropagation()}
      >
        <div className="flex items-center justify-between">
          <h2 className="text-[19px] font-medium text-charcoal-900 tracking-tight">
            connect a device
          </h2>
          <button
            type="button"
            onClick={() => setIsConnectModalOpen(false)}
            aria-label="Close"
            className="w-7 h-7 rounded-full bg-paper-subtle hover:bg-paper-strong text-charcoal-500 hover:text-charcoal-900 flex items-center justify-center transition-colors duration-150"
          >
            <X size={14} strokeWidth={1.8} />
          </button>
        </div>

        {!adbStatus?.ready && (
          <div className="rounded-2xl bg-paper-canvas border border-paper-line px-3.5 py-2.5 space-y-2">
            <div className="flex items-center justify-between gap-3">
              <div className="flex items-center gap-2 text-[13px] font-medium text-charcoal-900">
                <Download size={14} strokeWidth={1.6} className="text-charcoal-500" />
                <span>Official ADB bridge</span>
              </div>
              <button
                type="button"
                disabled={isProvisioning}
                onClick={installAdb}
                className="h-7 px-3 rounded-lg bg-charcoal-900 hover:bg-charcoal-800 text-paper-canvas text-[12px] font-medium transition-colors duration-150 disabled:opacity-50"
              >
                {isProvisioning ? "installing..." : "install"}
              </button>
            </div>

            {isProvisioning && provisionProgress && (
              <div className="h-1.5 w-full rounded-full bg-paper-strong overflow-hidden">
                <div
                  className="h-full bg-charcoal-900"
                  style={{ width: `${Math.max(6, provisionProgress.percent)}%` }}
                />
              </div>
            )}

            {provisionError && (
              <div className="text-[12px] text-tone-clay">{provisionError}</div>
            )}
          </div>
        )}

        {/* macOS Sliding-Pill Segmented Control */}
        <div className="grid grid-cols-2 gap-1 p-1 rounded-xl bg-paper-subtle">
          <button
            type="button"
            onClick={() => setMethod("wired")}
            className={`h-8 rounded-[9px] text-[13px] font-medium flex items-center justify-center gap-1.5 transition-colors duration-150 ${
              method === "wired"
                ? "bg-paper-card text-charcoal-900 shadow-macos-pill"
                : "text-charcoal-500 hover:text-charcoal-900"
            }`}
          >
            <Cable size={14} strokeWidth={1.6} />
            <span>wired</span>
          </button>

          <button
            type="button"
            onClick={() => setMethod("wireless")}
            className={`h-8 rounded-[9px] text-[13px] font-medium flex items-center justify-center gap-1.5 transition-colors duration-150 ${
              method === "wireless"
                ? "bg-paper-card text-charcoal-900 shadow-macos-pill"
                : "text-charcoal-500 hover:text-charcoal-900"
            }`}
          >
            <Wifi size={14} strokeWidth={1.6} />
            <span>wireless</span>
          </button>
        </div>

        {method === "wired" ? (
          <div>
            {devices.length === 0 ? (
              <div className="rounded-2xl bg-paper-canvas border border-paper-line px-4 py-5 flex items-center justify-between">
                <span className="text-[13px] text-charcoal-500">
                  Plug in phone via USB
                </span>
                <button
                  type="button"
                  disabled={!canQuery}
                  onClick={refreshDevices}
                  title="Refresh"
                  className="w-7 h-7 rounded-lg bg-paper-card hover:bg-paper-subtle border border-paper-line text-charcoal-700 flex items-center justify-center transition-colors duration-150 disabled:opacity-40"
                >
                  <RefreshCw
                    size={13}
                    strokeWidth={1.6}
                    className={isPollingDevices ? "animate-spin" : ""}
                  />
                </button>
              </div>
            ) : (
              <div className="rounded-2xl bg-paper-canvas border border-paper-line divide-y divide-paper-line max-h-[240px] overflow-y-auto">
                {devices.map((dev) => {
                  const isReady = dev.state === "ready";
                  const isUnauth = dev.state === "unauthorized";
                  return (
                    <div
                      key={dev.serial}
                      className="px-3.5 py-2.5 flex items-center justify-between gap-3"
                    >
                      <div className="flex items-center gap-2.5 min-w-0">
                        <Smartphone
                          size={15}
                          strokeWidth={1.6}
                          className={
                            isReady
                              ? "text-charcoal-900 shrink-0"
                              : "text-tone-ochre shrink-0"
                          }
                        />
                        <div className="min-w-0">
                          <div className="text-[13px] font-medium text-charcoal-900 truncate">
                            {dev.modelHint ?? dev.serial}
                          </div>
                          <div className="text-[11px] text-charcoal-400 tabular-nums truncate">
                            {isUnauth
                              ? "Tap Allow on phone"
                              : `${transportLabel(dev.transport)} · ${dev.serial}`}
                          </div>
                        </div>
                      </div>

                      {isUnauth && dev.isMock && (
                        <button
                          type="button"
                          onClick={() => authorizeMockDevice(dev.serial)}
                          className="h-7 px-3 rounded-lg bg-paper-card hover:bg-paper-subtle border border-paper-line text-[12px] font-medium text-charcoal-900 transition-colors duration-150 shrink-0"
                        >
                          allow
                        </button>
                      )}

                      {isReady && (
                        <button
                          type="button"
                          disabled={isLoadingTelemetry}
                          onClick={() => selectAndInspectDevice(dev.serial)}
                          className="h-7 px-3.5 rounded-lg bg-charcoal-900 hover:bg-charcoal-800 text-paper-canvas text-[12px] font-medium transition-colors duration-150 disabled:opacity-50 shrink-0"
                        >
                          connect
                        </button>
                      )}
                    </div>
                  );
                })}
              </div>
            )}
          </div>
        ) : (
          <div className="space-y-2.5">
            {mdnsServices.length > 0 && (
              <div className="flex flex-wrap gap-1.5">
                {mdnsServices.map((svc) => (
                  <button
                    key={`${svc.serviceType}-${svc.address}`}
                    type="button"
                    onClick={() => {
                      if (svc.kind === "pairing") setPairAddress(svc.address);
                      else setConnectAddress(svc.address);
                    }}
                    className="px-2.5 py-1 rounded-lg bg-paper-canvas hover:bg-paper-subtle border border-paper-line text-[12px] text-charcoal-700 tabular-nums transition-colors duration-150"
                  >
                    {svc.kind === "pairing" ? "pair" : "connect"} · {svc.address}
                  </button>
                ))}
              </div>
            )}

            <form onSubmit={handlePair} className="flex items-center gap-2">
              <input
                type="text"
                value={pairAddress}
                onChange={(e) => setPairAddress(e.target.value)}
                placeholder="Pair IP:Port"
                className="flex-1 min-w-0 h-9 px-3 rounded-xl bg-paper-canvas border border-paper-line text-[13px] text-charcoal-900 placeholder:text-charcoal-400 focus:outline-none focus:border-charcoal-500 tabular-nums"
              />
              <input
                type="text"
                maxLength={6}
                value={pairingCode}
                onChange={(e) => setPairingCode(e.target.value)}
                placeholder="Code"
                className="w-20 h-9 px-2.5 rounded-xl bg-paper-canvas border border-paper-line text-[13px] text-charcoal-900 placeholder:text-charcoal-400 focus:outline-none focus:border-charcoal-500 tabular-nums"
              />
              <button
                type="submit"
                disabled={!canQuery || isBusyWireless || !pairAddress.trim()}
                className="h-9 px-3.5 rounded-xl bg-paper-subtle hover:bg-paper-strong text-[12px] font-medium text-charcoal-900 transition-colors duration-150 disabled:opacity-40 shrink-0"
              >
                pair
              </button>
            </form>

            <form
              onSubmit={handleWirelessConnect}
              className="flex items-center gap-2"
            >
              <input
                type="text"
                value={connectAddress}
                onChange={(e) => setConnectAddress(e.target.value)}
                placeholder="Connect IP:Port"
                className="flex-1 min-w-0 h-9 px-3 rounded-xl bg-paper-canvas border border-paper-line text-[13px] text-charcoal-900 placeholder:text-charcoal-400 focus:outline-none focus:border-charcoal-500 tabular-nums"
              />
              <button
                type="submit"
                disabled={!canQuery || isBusyWireless || !connectAddress.trim()}
                className="h-9 px-4 rounded-xl bg-charcoal-900 hover:bg-charcoal-800 text-paper-canvas text-[12px] font-medium transition-colors duration-150 disabled:opacity-40 shrink-0"
              >
                connect
              </button>
            </form>

            {wirelessFeedback && (
              <div
                className={`rounded-xl px-3 py-2 text-[12px] ${
                  wirelessFeedback.ok
                    ? "bg-tone-sageBg text-tone-sage"
                    : "bg-tone-clayBg text-tone-clay"
                }`}
              >
                {wirelessFeedback.text}
              </div>
            )}
          </div>
        )}

        {telemetryError && (
          <div className="rounded-xl bg-tone-clayBg px-3 py-2 text-[12px] text-tone-clay">
            {telemetryError}
          </div>
        )}

        <div className="pt-2.5 border-t border-paper-line flex items-center justify-between text-[12px]">
          <span className="text-charcoal-400">demo phones</span>
          <button
            type="button"
            role="switch"
            aria-checked={mockMode}
            onClick={() => toggleMockMode(!mockMode)}
            className={`w-9 h-5 rounded-full p-0.5 transition-colors duration-150 flex items-center ${
              mockMode
                ? "bg-charcoal-900 justify-end"
                : "bg-paper-strong justify-start"
            }`}
          >
            <span className="w-4 h-4 rounded-full bg-paper-card shadow-macos-pill" />
          </button>
        </div>
      </div>
    </div>
  );
}
