const SLICES = [
  { z: -14, src: "/logo3d-back.png" },
  { z: -9, src: "/logo3d-back.png" },
  { z: -4, src: "/logo3d-mid.png" },
  { z: 1, src: "/logo3d-mid.png" },
  { z: 6, src: "/logo3d-front.png" },
];

/**
 * Pre-decoded GPU texture 3D extruded ReKlaim logo.
 * Because these 5 planes are pre-decoded raster textures rather than live SVGs,
 * Chromium/WebView2 scales and rotates them 100% in GPU VRAM with zero CPU path re-tessellation.
 */
export function ReklaimLogo3D({ className = "w-44" }: { className?: string }) {
  return (
    <div
      className={`relative select-none pointer-events-none ${className}`}
      style={{
        transformStyle: "preserve-3d",
        backfaceVisibility: "hidden",
      }}
    >
      {SLICES.map((slice, idx) => {
        const isFront = idx === SLICES.length - 1;
        return (
          <img
            key={slice.z}
            src={slice.src}
            alt=""
            decoding="sync"
            draggable={false}
            className={
              isFront
                ? "relative w-full h-auto block"
                : "absolute inset-0 w-full h-auto block"
            }
            style={{
              transform: `translate3d(0, 0, ${slice.z}px)`,
              backfaceVisibility: "hidden",
            }}
          />
        );
      })}
    </div>
  );
}
