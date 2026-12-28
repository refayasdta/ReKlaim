import { ReklaimLogo3D } from "./ReklaimLogo3D";

export interface PageTransitionState {
  active: boolean;
  key: number;
}

/**
 * Kept pre-mounted with visibility:hidden & animation:none when idle so the GPU
 * textures stay resident in VRAM (eliminating frame-1 upload stutter while using 0% idle CPU/GPU).
 * Uses pointer-events-none so it never blocks navigation clicks.
 */
export function PageTransitionOverlay({
  state,
}: {
  state: PageTransitionState;
}) {
  return (
    <div
      aria-hidden="true"
      className={`fixed inset-0 z-[100] pointer-events-none overflow-hidden flex items-center justify-center ${
        state.active ? "visible" : "invisible opacity-0"
      }`}
      style={{ perspective: "900px", contain: "strict" }}
    >
      {state.active && (
        <div
          key={state.key}
          className="absolute inset-0 flex items-center justify-center reklaim-curtain-anim will-change-[transform,opacity]"
          style={{
            backgroundColor: "#1D1D1F",
            perspective: "900px",
          }}
        >
          <div
            className="reklaim-logo3d-anim will-change-[transform,opacity]"
            style={{ transformStyle: "preserve-3d" }}
          >
            <ReklaimLogo3D className="w-44 sm:w-52" />
          </div>
        </div>
      )}

      {/* Hidden warm-cache copy keeps textures resident in GPU memory between transitions */}
      <div className="w-1 h-1 opacity-0 overflow-hidden pointer-events-none absolute -top-10 -left-10">
        <img src="/logo3d-front.png" alt="" decoding="sync" />
        <img src="/logo3d-mid.png" alt="" decoding="sync" />
        <img src="/logo3d-back.png" alt="" decoding="sync" />
      </div>
    </div>
  );
}
