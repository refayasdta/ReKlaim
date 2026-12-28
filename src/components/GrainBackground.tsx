import { useEffect, useState } from "react";
import { GrainGradient } from "@paper-design/shaders-react";

// Uses ReKlaim's cool off-white, silver, and soft slate-graphite palette (no neon colors, no pure black/white)
const SHADER_COLORS = ["#C9CED8", "#FBFCFE", "#B4BAC8", "#E2E5EC"];

export function GrainBackground({ active }: { active: boolean }) {
  const [windowVisible, setWindowVisible] = useState(true);

  useEffect(() => {
    function onVisChange() {
      setWindowVisible(document.visibilityState === "visible");
    }
    document.addEventListener("visibilitychange", onVisChange);
    return () => document.removeEventListener("visibilitychange", onVisChange);
  }, []);

  const shouldAnimate = active && windowVisible;

  return (
    <div
      aria-hidden="true"
      className={`fixed inset-0 z-0 pointer-events-none overflow-hidden transition-opacity duration-300 ${
        active ? "opacity-100" : "opacity-0 invisible"
      }`}
      style={{ backgroundColor: "#F4F5F7" }}
    >
      <GrainGradient
        style={{ width: "100%", height: "100%" }}
        colors={SHADER_COLORS}
        colorBack="#F4F5F7"
        speed={shouldAnimate ? 1 : 0}
        scale={1}
        shape="corners"
        softness={0.5}
        intensity={0.5}
        noise={0.25}
        rotation={0}
        offsetX={0}
        offsetY={0}
        maxPixelCount={921600}
      />
    </div>
  );
}
