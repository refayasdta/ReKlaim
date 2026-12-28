import { ReklaimLogo } from "../../components/ReklaimLogo";
import { useAppStore } from "../../store/AppContext";

export function WelcomeScreen() {
  const { completeWelcome } = useAppStore();

  return (
    <div className="h-screen w-screen bg-paper-canvas flex flex-col items-center justify-center px-6 select-none">
      <div className="flex flex-col items-center gap-16 -mt-6">
        <ReklaimLogo className="w-40 h-auto" fillColor="#FBFCFE" inkColor="#1D1D1F" />

        <button
          type="button"
          onClick={completeWelcome}
          className="w-60 h-14 rounded-2xl bg-charcoal-900 hover:bg-charcoal-800 active:scale-[0.985] text-paper-canvas shadow-macos-knob font-sans text-[16px] font-medium tracking-tight transition-[background-color,transform] duration-150"
        >
          let's start
        </button>
      </div>
    </div>
  );
}
