import React from "react";
import ReactDOM from "react-dom/client";
import OverlayRoot from "./OverlayApp";
import "../styles.css";

ReactDOM.createRoot(document.getElementById("overlay-root")!).render(
  <React.StrictMode>
    <OverlayRoot />
  </React.StrictMode>,
);
