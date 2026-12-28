import { AppTopBar } from "../../components/AppTopBar";
import { useAppStore } from "../../store/AppContext";
import { FloatingConnectModal } from "./FloatingConnectModal";

export function ConnectHomeScreen() {
  const { openAboutPage, setIsConnectModalOpen } = useAppStore();

  return (
    <div className="h-screen w-screen bg-paper-canvas text-charcoal-900 flex flex-col select-none overflow-hidden">
      {/* Shared Fixed-Position Top Bar (Zero Logo Shift Across Pages) */}
      <AppTopBar onLogoClick={openAboutPage} />

      {/* Centered "+ connect a device" Action (pb-[72px] centers optically without covering header) */}
      <main className="flex-1 flex items-center justify-center px-6 pb-[72px]">
        <button
          type="button"
          onClick={() => setIsConnectModalOpen(true)}
          className="min-w-[248px] px-9 h-14 rounded-2xl bg-charcoal-900 hover:bg-charcoal-800 active:scale-[0.985] text-paper-canvas shadow-macos-knob font-sans text-[16px] font-medium tracking-tight transition-[background-color,transform] duration-150"
        >
          + connect a device
        </button>
      </main>

      <FloatingConnectModal />
    </div>
  );
}
