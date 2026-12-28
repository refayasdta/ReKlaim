import React, {
  createContext,
  useCallback,
  useContext,
  useEffect,
  useRef,
  useState,
} from "react";
import type { PageTransitionState } from "../components/PageTransitionOverlay";
import { ipc } from "../lib/ipc";
import type {
  AdbProvisionStatus,
  ConnectedDeviceItem,
  DeviceTelemetry,
  MdnsServiceItem,
  ProvisionProgressEvent,
} from "../types/device";

const ONBOARDING_STORAGE_KEY = "reklaim.onboarded.v1";

interface AppContextValue {
  hasCompletedWelcome: boolean;
  completeWelcome: () => void;

  isAboutOpen: boolean;
  openAboutPage: () => void;
  closeAboutPage: () => void;

  pageTransition: PageTransitionState;

  isConnectModalOpen: boolean;
  setIsConnectModalOpen: (open: boolean) => void;

  adbStatus: AdbProvisionStatus | null;
  isProvisioning: boolean;
  provisionProgress: ProvisionProgressEvent | null;
  provisionError: string | null;
  installAdb: () => Promise<void>;
  refreshAdbStatus: () => Promise<void>;

  mockMode: boolean;
  toggleMockMode: (enabled: boolean) => Promise<void>;
  authorizeMockDevice: (serial: string) => Promise<void>;

  devices: ConnectedDeviceItem[];
  isPollingDevices: boolean;
  refreshDevices: () => Promise<void>;

  mdnsServices: MdnsServiceItem[];
  refreshMdnsServices: () => Promise<void>;

  selectedSerial: string | null;
  telemetry: DeviceTelemetry | null;
  telemetryError: string | null;
  isLoadingTelemetry: boolean;
  selectAndInspectDevice: (serial: string) => Promise<void>;
  disconnectCurrentDevice: () => Promise<void>;
  refreshActiveTelemetry: () => Promise<void>;
}

const AppContext = createContext<AppContextValue | null>(null);

export function AppProvider({ children }: { children: React.ReactNode }) {
  const [hasCompletedWelcome, setHasCompletedWelcome] = useState<boolean>(() => {
    try {
      return window.localStorage.getItem(ONBOARDING_STORAGE_KEY) === "true";
    } catch {
      return false;
    }
  });

  const [isAboutOpen, setIsAboutOpen] = useState(false);
  const [isConnectModalOpen, setIsConnectModalOpen] = useState(false);

  const [pageTransition, setPageTransition] = useState<PageTransitionState>({
    active: false,
    key: 0,
  });
  const transitionTimersRef = useRef<number[]>([]);

  const [adbStatus, setAdbStatus] = useState<AdbProvisionStatus | null>(null);
  const [isProvisioning, setIsProvisioning] = useState(false);
  const [provisionProgress, setProvisionProgress] =
    useState<ProvisionProgressEvent | null>(null);
  const [provisionError, setProvisionError] = useState<string | null>(null);

  const [mockMode, setMockModeState] = useState(false);
  const [devices, setDevices] = useState<ConnectedDeviceItem[]>([]);
  const [isPollingDevices, setIsPollingDevices] = useState(false);
  const [mdnsServices, setMdnsServices] = useState<MdnsServiceItem[]>([]);

  const [selectedSerial, setSelectedSerial] = useState<string | null>(null);
  const [telemetry, setTelemetry] = useState<DeviceTelemetry | null>(null);
  const [telemetryError, setTelemetryError] = useState<string | null>(null);
  const [isLoadingTelemetry, setIsLoadingTelemetry] = useState(false);

  const selectedSerialRef = useRef<string | null>(null);
  selectedSerialRef.current = selectedSerial;

  const isAboutOpenRef = useRef(false);
  isAboutOpenRef.current = isAboutOpen;

  const runPageTransition = useCallback((onMidpointSwap: () => void) => {
    transitionTimersRef.current.forEach((id) => window.clearTimeout(id));
    transitionTimersRef.current = [];

    setPageTransition((prev) => ({ active: true, key: prev.key + 1 }));

    // Swap underlying page at 390ms while curtain is solid and stationary
    const tSwap = window.setTimeout(() => {
      onMidpointSwap();
    }, 390);

    // Clear active state once 960ms animation completes
    const tEnd = window.setTimeout(() => {
      setPageTransition((prev) => ({ ...prev, active: false }));
    }, 980);

    transitionTimersRef.current.push(tSwap, tEnd);
  }, []);

  const completeWelcome = useCallback(() => {
    runPageTransition(() => {
      try {
        window.localStorage.setItem(ONBOARDING_STORAGE_KEY, "true");
      } catch {
        // ignore storage errors
      }
      setHasCompletedWelcome(true);
    });
  }, [runPageTransition]);

  const openAboutPage = useCallback(() => {
    if (isAboutOpenRef.current) return;
    runPageTransition(() => {
      setIsConnectModalOpen(false);
      setIsAboutOpen(true);
    });
  }, [runPageTransition]);

  const closeAboutPage = useCallback(() => {
    if (!isAboutOpenRef.current) return;
    runPageTransition(() => {
      setIsAboutOpen(false);
    });
  }, [runPageTransition]);

  const refreshAdbStatus = useCallback(async () => {
    try {
      const status = await ipc.getAdbStatus();
      setAdbStatus(status);
    } catch (err) {
      setProvisionError(String(err));
    }
  }, []);

  const refreshDevices = useCallback(async () => {
    setIsPollingDevices(true);
    try {
      const list = await ipc.listDevices();
      setDevices(list);

      const current = selectedSerialRef.current;
      if (current && !list.some((d) => d.serial === current && d.state === "ready")) {
        setSelectedSerial(null);
        setTelemetry(null);
      }
    } catch {
      // ignore polling errors before ADB install
    } finally {
      setIsPollingDevices(false);
    }
  }, []);

  const refreshMdnsServices = useCallback(async () => {
    try {
      const list = await ipc.discoverWirelessServices();
      setMdnsServices(list);
    } catch {
      setMdnsServices([]);
    }
  }, []);

  const selectAndInspectDevice = useCallback(
    async (serial: string) => {
      const isInitialConnect = selectedSerialRef.current === null;
      setIsLoadingTelemetry(true);
      setTelemetryError(null);
      try {
        const data = await ipc.getDeviceTelemetry(serial);
        if (isInitialConnect) {
          setIsConnectModalOpen(false);
          runPageTransition(() => {
            setSelectedSerial(serial);
            setTelemetry(data);
          });
        } else {
          setSelectedSerial(serial);
          setTelemetry(data);
        }
      } catch (err) {
        setTelemetry(null);
        setTelemetryError(String(err));
      } finally {
        setIsLoadingTelemetry(false);
      }
    },
    [runPageTransition]
  );

  const refreshActiveTelemetry = useCallback(async () => {
    if (!selectedSerialRef.current) return;
    try {
      setIsLoadingTelemetry(true);
      const data = await ipc.getDeviceTelemetry(selectedSerialRef.current);
      setTelemetry(data);
    } catch {
      // ignore transient refresh failure
    } finally {
      setIsLoadingTelemetry(false);
    }
  }, []);

  const disconnectCurrentDevice = useCallback(async () => {
    if (telemetry?.transport === "wireless") {
      try {
        await ipc.disconnectWireless(telemetry.serial);
      } catch {
        // ignore disconnect failure if already dropped
      }
    }
    runPageTransition(() => {
      setSelectedSerial(null);
      setTelemetry(null);
      setTelemetryError(null);
      setIsAboutOpen(false);
    });
    await refreshDevices();
  }, [telemetry, refreshDevices, runPageTransition]);

  const installAdb = useCallback(async () => {
    setIsProvisioning(true);
    setProvisionError(null);
    setProvisionProgress({
      stage: "init",
      percent: 2,
      message: "Starting official Google ADB setup",
    });
    try {
      const status = await ipc.provisionAdb();
      setAdbStatus(status);
      await refreshDevices();
      await refreshMdnsServices();
    } catch (err) {
      setProvisionError(String(err));
    } finally {
      setIsProvisioning(false);
    }
  }, [refreshDevices, refreshMdnsServices]);

  const toggleMockMode = useCallback(
    async (enabled: boolean) => {
      const updated = await ipc.setMockMode(enabled);
      setMockModeState(updated);
      if (!updated && selectedSerialRef.current?.startsWith("mock-")) {
        setSelectedSerial(null);
        setTelemetry(null);
      }
      await refreshDevices();
      await refreshMdnsServices();
    },
    [refreshDevices, refreshMdnsServices]
  );

  const authorizeMockDevice = useCallback(
    async (serial: string) => {
      await ipc.authorizeMockDevice(serial);
      await refreshDevices();
    },
    [refreshDevices]
  );

  useEffect(() => {
    let unlisten: (() => void) | null = null;
    ipc.onProvisionProgress((evt) => {
      setProvisionProgress(evt);
    }).then((fn) => {
      unlisten = fn;
    });

    (async () => {
      const [, initialMock] = await Promise.all([
        refreshAdbStatus(),
        ipc.getMockMode(),
      ]);
      setMockModeState(initialMock);
      await refreshDevices();
      await refreshMdnsServices();
    })();

    return () => {
      if (unlisten) unlisten();
      transitionTimersRef.current.forEach((id) => window.clearTimeout(id));
    };
  }, [refreshAdbStatus, refreshDevices, refreshMdnsServices]);

  useEffect(() => {
    if (!adbStatus?.ready && !mockMode) return;
    const timer = window.setInterval(() => {
      refreshDevices();
    }, 4000);
    return () => window.clearInterval(timer);
  }, [adbStatus?.ready, mockMode, refreshDevices]);

  return (
    <AppContext.Provider
      value={{
        hasCompletedWelcome,
        completeWelcome,
        isAboutOpen,
        openAboutPage,
        closeAboutPage,
        pageTransition,
        isConnectModalOpen,
        setIsConnectModalOpen,
        adbStatus,
        isProvisioning,
        provisionProgress,
        provisionError,
        installAdb,
        refreshAdbStatus,
        mockMode,
        toggleMockMode,
        authorizeMockDevice,
        devices,
        isPollingDevices,
        refreshDevices,
        mdnsServices,
        refreshMdnsServices,
        selectedSerial,
        telemetry,
        telemetryError,
        isLoadingTelemetry,
        selectAndInspectDevice,
        disconnectCurrentDevice,
        refreshActiveTelemetry,
      }}
    >
      {children}
    </AppContext.Provider>
  );
}

export function useAppStore(): AppContextValue {
  const ctx = useContext(AppContext);
  if (!ctx) {
    throw new Error("useAppStore must be used inside AppProvider");
  }
  return ctx;
}
