import React from "react";
import ReactDOM from "react-dom/client";
import { setBackend } from "../lib/ipc";
import { createMockBackend, type MockParams } from "./backend";
import { AppProvider } from "../state/AppState";
import { Onboarding } from "../onboarding/Onboarding";
import { MainScreen } from "../screens/MainScreen";
import { SettingsScreen, type Tab } from "../screens/SettingsScreen";
import OverlayRoot from "../overlay/OverlayApp";
import "../styles.css";

const q = new URLSearchParams(window.location.search);
const params: MockParams = {
  screen: (q.get("screen") as MockParams["screen"]) ?? "main",
  step: Number(q.get("step") ?? 0),
  tab: q.get("tab") ?? "general",
  scene: (q.get("scene") as MockParams["scene"]) ?? "idle",
};

const backend = createMockBackend(params);
setBackend(backend);

function MockRoot() {
  if (params.screen === "onboarding") {
    // Steps are internal state; jump by rendering the flow and clicking is
    // fragile, so the screenshot script drives the buttons instead.
    return <Onboarding />;
  }
  if (params.screen === "settings") {
    return <SettingsScreen onBack={() => undefined} initialTab={params.tab as Tab} />;
  }
  if (params.screen === "overlay") {
    // Rendered at the real overlay window size (see scripts/screenshot.mjs).
    return <OverlayRoot />;
  }
  return <MainScreen onOpenSettings={() => undefined} />;
}

ReactDOM.createRoot(document.getElementById("mock-root")!).render(
  <React.StrictMode>
    <AppProvider>
      <MockRoot />
    </AppProvider>
  </React.StrictMode>,
);
