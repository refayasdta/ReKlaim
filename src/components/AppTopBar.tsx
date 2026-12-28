import type { ReactNode } from "react";
import { ReklaimLogo } from "./ReklaimLogo";

interface AppTopBarProps {
  onLogoClick: () => void;
  rightSlot?: ReactNode;
}

/**
 * Shared fixed-geometry top bar (height 72px, px-8, relative z-30) used across
 * ConnectHomeScreen, DashboardView, and AboutPage so the top-left ReKlaim logo
 * never shifts position and always receives pointer events cleanly.
 */
export function AppTopBar({ onLogoClick, rightSlot }: AppTopBarProps) {
  return (
    <header className="relative z-30 h-[72px] w-full px-8 flex items-center justify-between shrink-0 select-none">
      <button
        type="button"
        onClick={onLogoClick}
        title="About ReKlaim"
        className="flex items-center focus:outline-none hover:opacity-75 transition-opacity duration-150 cursor-pointer"
      >
        <ReklaimLogo
          className="w-24 h-auto block"
          fillColor="#FBFCFE"
          inkColor="#1D1D1F"
        />
      </button>

      <div className="flex items-center">{rightSlot}</div>
    </header>
  );
}
