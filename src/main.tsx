import React from "react";
import ReactDOM from "react-dom/client";
import "@fontsource-variable/archivo";
import "@fontsource-variable/jetbrains-mono";
import "@fontsource-variable/space-grotesk";
import App from "./App";
import { launchRequest, prepareRuntime } from "./api";
import { ExtractWindow } from "./components/ExtractWindow";
import "./index.css";

void prepareRuntime().then(async () => {
  const launch = await launchRequest();
  ReactDOM.createRoot(document.getElementById("root") as HTMLElement).render(
    <React.StrictMode>
      {launch.kind === "extract_archive" ? (
        <ExtractWindow path={launch.path} />
      ) : (
        <App archiveToOpen={launch.kind === "open_archive" ? launch.path : null} />
      )}
    </React.StrictMode>,
  );
});
