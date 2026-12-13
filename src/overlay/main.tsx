import React from "react";
import ReactDOM from "react-dom/client";

// Corner overlay entry point (step 6 fills in the real UI).
function OverlayPlaceholder() {
  return (
    <div
      style={{
        width: "100vw",
        height: "100vh",
        display: "flex",
        alignItems: "center",
        justifyContent: "center",
        color: "#e6ecff",
        fontSize: 12,
        opacity: 0.8,
      }}
    >
      Lopio
    </div>
  );
}

ReactDOM.createRoot(document.getElementById("overlay-root")!).render(
  <React.StrictMode>
    <OverlayPlaceholder />
  </React.StrictMode>,
);
