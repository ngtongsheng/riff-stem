// The window with a mocked backend, showing one design board: `preview.html?board=main-idle`. For screenshots only;
// it is not part of the build and reaches no backend.

import { emit } from "@tauri-apps/api/event";
import { mockIPC, mockWindows } from "@tauri-apps/api/mocks";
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

// The drop events belong to a webview, which needs a name.
mockWindows("main");
mockIPC(
  (command) => {
    if (command === "get_state") return board.state;
    if (command === "list_models") {
      const only = board.chooseModel?.only;
      return only ? catalog.filter((model) => only.includes(model.id)) : catalog;
    }
    return null;
  },
  { shouldMockEvents: true },
);

createRoot(root).render(
  <StrictMode>
    <App />
  </StrictMode>,
);

/** Waits for an element that the first renders have not drawn yet. */
function whenThere(find: () => Element | null | undefined, then: (element: Element) => void, tries = 20) {
  const element = find();
  if (element) then(element);
  else if (tries > 0) setTimeout(() => whenThere(find, then, tries - 1), 100);
  else console.warn(`the board ${name} is incomplete`);
}

// The icon comes with the catalog; its note is held open.
if (board.tooltip) {
  whenThere(
    () => document.querySelector(`[aria-label="${board.tooltip}"]`)?.parentElement,
    (tooltip) => tooltip.classList.add("ui-tooltip-open"),
  );
}

// The main screen's model button is the only card until the window is open.
if (board.chooseModel) {
  whenThere(
    () => document.querySelector(".ui-model-card-pick"),
    (button) => (button as HTMLButtonElement).click(),
  );
}

const paths = board.addSongs;
if (paths) {
  whenThere(
    () => [...document.querySelectorAll("button")].find((button) => button.textContent === "Add songs"),
    (button) => {
      (button as HTMLButtonElement).click();
      // The overlay starts listening after it is drawn.
      setTimeout(() => emit("tauri://drag-drop", { paths, position: { x: 0, y: 0 } }), 100);
    },
  );
}
