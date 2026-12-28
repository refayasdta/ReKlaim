import { useEffect } from "react";
import { GrainBackground } from "./components/GrainBackground";
import { PageTransitionOverlay } from "./components/PageTransitionOverlay";
import { AboutPage } from "./features/about/AboutPage";
import { ConnectHomeScreen } from "./features/connect/ConnectHomeScreen";
import { DashboardView } from "./features/dashboard/DashboardView";
import { WelcomeScreen } from "./features/welcome/WelcomeScreen";
import { AppProvider, useAppStore } from "./store/AppContext";

const PRELOAD_ASSETS = [
  "/logo3d-front.png",
  "/logo3d-mid.png",
  "/logo3d-back.png",
  "/phones/poco-x6-pro.png",
  "/phones/galaxy-a54.png",
  "/phones/moto-g54.png",
  "/phones/redmi-note-12.png",
  "/phones/realme-12-pro.png",
  "/phones/pixel-generic.png",
];

function ReklaimRouter() {
  const { hasCompletedWelcome, isAboutOpen, telemetry, pageTransition } =
    useAppStore();

  useEffect(() => {
    PRELOAD_ASSETS.forEach((src) => {
      const img = new Image();
      img.src = src;
      img.decode?.().catch(() => {});
    });
  }, []);

  const showShaderBackground = !(!hasCompletedWelcome ? false : isAboutOpen);

  let page = <ConnectHomeScreen />;
  if (!hasCompletedWelcome) {
    page = <WelcomeScreen />;
  } else if (isAboutOpen) {
    page = <AboutPage />;
  } else if (telemetry) {
    page = <DashboardView />;
  }

  return (
    <div className="relative h-screen w-screen overflow-hidden">
      {/* Paper Design GrainGradient background everywhere EXCEPT About Me page */}
      <GrainBackground active={showShaderBackground} />
      <div className="relative z-10 h-full w-full">{page}</div>
      <PageTransitionOverlay state={pageTransition} />
    </div>
  );
}

export default function App() {
  return (
    <AppProvider>
      <ReklaimRouter />
    </AppProvider>
  );
}
