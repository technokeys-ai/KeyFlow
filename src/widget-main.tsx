import React from "react";
import ReactDOM from "react-dom/client";
import "./index.css";
import { SpeedWidgetApp } from "./widget/SpeedWidgetApp";

ReactDOM.createRoot(document.getElementById("widget-root")!).render(
  <React.StrictMode>
    <SpeedWidgetApp />
  </React.StrictMode>
);
