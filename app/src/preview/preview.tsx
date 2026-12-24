// The window with a mocked backend, showing one design board: `preview.html?board=main-idle`. For screenshots only;
// it is not part of the build and reaches no backend.

import type { Channel } from "@tauri-apps/api/core";
import { emit } from "@tauri-apps/api/event";
import { mockIPC, mockWindows } from "@tauri-apps/api/mocks";
import { StrictMode } from "react";
import { createRoot } from "react-dom/client";
import App from "../App.tsx";
import { BOARDS, CACHE, GPU } from "./boards.ts";
import catalog from "./catalog.json";
import { mockDecoding, toneBytes } from "./tones.ts";

/** The length of the board's song, 3:42. */
const SONG_SECONDS = 222;
const SEEDS: Record<string, number> = { vocals: 1.3, instrumental: 2.1 };
mockDecoding(SONG_SECONDS);

const name = new URLSearchParams(window.location.search).get("board") ?? "main-idle";
const board = BOARDS[name];
if (!board) throw new Error(`no board ${name}; try one of ${Object.keys(BOARDS).join(", ")}`);
const root = document.getElementById("root");
if (!root) throw new Error("preview.html has no #root element");

// The drop events belong to a webview, which needs a name.
mockWindows("main");
mockIPC(
  (command, args) => {
    if (command === "stem_audio") {
      if (board.unreadable) throw "cannot read Midnight Drive.vocals.flac: the file is not there";
      return toneBytes(SEEDS[String((args as { stem?: unknown }).stem)] ?? 1);
    }
    if (command === "get_state") return board.state;
    if (command === "gpu_info") return board.settings?.gpu ?? GPU;
    if (command === "cache_info") return board.settings?.cache ?? CACHE;
    // Nothing is in use, and the sizes stay as the board has them.
    if (command === "clear_cache") return { bytesFreed: 0, kept: [] };
    if (command === "export_song") {
      (args as { onProgress: Channel<number> }).onProgress.onmessage(0.6);
      return new Promise((end) => {
        if (board.player?.export === "left") setTimeout(end, 500);
      });
    }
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

const buttonOf = (text: string) => () =>
  [...document.querySelectorAll("button")].find((button) => button.textContent === text);
const press = (button: Element) => (button as HTMLButtonElement).click();

/** Moves a slider as the pointer would: React follows the value only when its own setter is bypassed. */
function slide(input: HTMLInputElement, value: number) {
  Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, "value")?.set?.call(input, String(value));
  input.dispatchEvent(new Event("input", { bubbles: true }));
}

const { player } = board;
if (player) {
  whenThere(
    () => document.querySelector(`[aria-label="Play ${board.state.songs[0].name}"]`),
    (button) => {
      press(button);
      if (player.position === undefined) return;
      // The seek bar is enabled once the stems are decoded.
      whenThere(
        () => document.querySelector('[aria-label="Position"]:enabled'),
        (seek) => {
          slide(seek as HTMLInputElement, player.position ?? 0);
          const volumes = document.querySelectorAll<HTMLInputElement>('[aria-label="Volume"]');
          for (const [at, slider] of volumes.entries()) slide(slider, player.volumes?.[at] ?? 100);
          if (!player.export) return;
          whenThere(buttonOf("Export"), press);
          if (player.export === "open") return;
          whenThere(buttonOf("Save"), (save) => {
            press(save);
            // The save ends on the main screen.
            if (player.export === "left") whenThere(() => document.querySelector('[aria-label="Back"]'), press);
          });
        },
      );
    },
  );
}

// The main screen's model button is the only card until the window is open.
if (board.chooseModel) {
  whenThere(() => document.querySelector(".ui-model-card-pick"), press);
}

const { settings } = board;
if (settings) {
  whenThere(buttonOf("Settings"), (button) => {
    press(button);
    if (settings.clear) whenThere(buttonOf("Clear cache"), press);
  });
}

const paths = board.addSongs;
if (paths) {
  whenThere(buttonOf("Add songs"), (button) => {
    press(button);
    // The overlay starts listening after it is drawn.
    setTimeout(() => emit("tauri://drag-drop", { paths, position: { x: 0, y: 0 } }), 100);
  });
}
