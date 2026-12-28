import { useEffect } from "react";
import { ArrowLeft } from "lucide-react";
import { AppTopBar } from "../../components/AppTopBar";
import { CreatedByAzariaHeading } from "../../components/CreatedByAzariaHeading";
import { ipc } from "../../lib/ipc";
import { useAppStore } from "../../store/AppContext";

const PORTFOLIO_URL = "https://refayasdta.github.io";
const LINKEDIN_URL = "https://www.linkedin.com/in/azariarefaya";

export function AboutPage() {
  const { closeAboutPage } = useAppStore();

  useEffect(() => {
    function onKeyDown(e: KeyboardEvent) {
      if (e.key === "Escape") {
        closeAboutPage();
      }
    }
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, [closeAboutPage]);

  return (
    <div className="h-screen w-screen bg-paper-canvas text-charcoal-900 flex flex-col overflow-hidden select-none">
      {/* Shared Fixed-Position Top Bar (Zero Logo Shift & Clickable Back Button) */}
      <AppTopBar
        onLogoClick={closeAboutPage}
        rightSlot={
          <button
            type="button"
            onClick={closeAboutPage}
            className="h-9 px-4 rounded-xl bg-paper-card hover:bg-paper-subtle border border-paper-line shadow-macos text-[13px] font-medium text-charcoal-900 inline-flex items-center gap-2 transition-colors duration-150 cursor-pointer"
          >
            <ArrowLeft size={15} strokeWidth={1.6} />
            <span>back</span>
          </button>
        }
      />

      {/* Centered Minimal Attribution (Uses pb-[72px] instead of negative margin so header is never covered) */}
      <main className="flex-1 flex flex-col items-center justify-center px-8 pb-[72px]">
        <div className="flex flex-col items-center gap-4">
          <CreatedByAzariaHeading
            className="w-[300px] sm:w-[390px] h-auto"
            color="#1D1D1F"
          />

          <div className="flex items-center gap-3.5 text-[14px] font-normal text-charcoal-500">
            <button
              type="button"
              onClick={() => ipc.openExternalUrl(PORTFOLIO_URL)}
              className="hover:text-charcoal-900 underline underline-offset-4 transition-colors duration-150 cursor-pointer"
            >
              refayasdta.github.io
            </button>
            <span className="text-charcoal-400 select-none">·</span>
            <button
              type="button"
              onClick={() => ipc.openExternalUrl(LINKEDIN_URL)}
              className="hover:text-charcoal-900 underline underline-offset-4 transition-colors duration-150 cursor-pointer"
            >
              linkedin
            </button>
          </div>
        </div>
      </main>
    </div>
  );
}
