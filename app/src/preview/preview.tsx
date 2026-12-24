// The window with a mocked backend, showing one design board: `preview.html?board=main-idle`. For screenshots only;
// it is not part of the build and reaches no backend.

import { mockIPC } from "@tauri-apps/api/mocks";
import { StrictMode } from "react";
import { createRoot } from "react-dom/client";
import App from "../App.tsx";
import { BOARDS } from "./boards.ts";
import catalog from "./catalog.json";

const name = new URLSearchParams(window.location.search).get("board") ?? "main-idle";
const board = BOARDS[name];
if (!board) throw new Error(`no board ${name}; try one of ${Object.keys(BOARDS).join(", ")}`);
const root = document.getElementById("root");
if (!root) throw new Error("preview.html has no #root element");

mockIPC(
  (command) => {
    if (command === "get_state") return board.state;
    if (command === "list_models") return catalog;
    return null;
  },
  { shouldMockEvents: true },
);

createRoot(root).render(
  <StrictMode>
    <App />
  </StrictMode>,
);

/** Waits for the icon, which comes with the catalog, and holds its note open. */
function openTooltip(label: string, tries = 20) {
  const tooltip = document.querySelector(`[aria-label="${label}"]`)?.parentElement;
  if (tooltip) tooltip.classList.add("ui-tooltip-open");
  else if (tries > 0) setTimeout(() => openTooltip(label, tries - 1), 100);
  else console.warn(`no tooltip: ${label}`);
}

if (board.tooltip) openTooltip(board.tooltip);
