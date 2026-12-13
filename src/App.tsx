import { useState } from "react";
import { AppProvider, useApp } from "./state/AppState";
import { Onboarding } from "./onboarding/Onboarding";
import { MainScreen } from "./screens/MainScreen";
import { SettingsScreen } from "./screens/SettingsScreen";
import { Logo } from "./components/Logo";

function Root() {
  const { ready, config } = useApp();
  const [route, setRoute] = useState<"main" | "settings">("main");

  if (!ready || !config) {
    return (
      <div
        style={{
          height: "100%",
          display: "grid",
          placeItems: "center",
          gap: 12,
          color: "var(--muted)",
        }}
      >
        <div style={{ display: "grid", placeItems: "center", gap: 10 }}>
          <Logo size={54} />
          <span className="faint">Starting Lopio…</span>
        </div>
      </div>
    );
  }

  if (!config.onboarded) return <Onboarding />;

  if (route === "settings") {
    return <SettingsScreen onBack={() => setRoute("main")} />;
  }
  return <MainScreen onOpenSettings={() => setRoute("settings")} />;
}

export default function App() {
  return (
    <AppProvider>
      <Root />
    </AppProvider>
  );
}
