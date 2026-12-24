// Files dropped on the window. Only Tauri's event has their paths; an HTML drop does not.

import { type DragDropEvent, getCurrentWebview } from "@tauri-apps/api/webview";
import { useEffect, useLayoutEffect, useRef, useState } from "react";
import { subscribe } from "./subscribe.ts";

const watchDrags = (onDrag: (event: DragDropEvent) => void) =>
  getCurrentWebview().onDragDropEvent(({ payload }) => onDrag(payload));

/** Calls `onDrop` with the dropped paths and returns whether files are held over the window. Null takes no drops. */
export function useFileDrop(onDrop: ((paths: string[]) => void) | null) {
  const [over, setOver] = useState(false);
  const latest = useRef(onDrop);
  useLayoutEffect(() => {
    latest.current = onDrop;
  });
  const listening = onDrop !== null;

  useEffect(() => {
    if (!listening) return;
    const onDrag = (payload: DragDropEvent) => {
      if (payload.type === "over") return;
      // A drag of anything but files has no paths.
      setOver(payload.type === "enter" && payload.paths.length > 0);
      if (payload.type === "drop" && payload.paths.length > 0) latest.current?.(payload.paths);
    };
    const end = subscribe(watchDrags, onDrag, (reason) => {
      // Without it songs can still be browsed for, so it is only logged.
      console.error(reason);
    });
    return () => {
      end();
      setOver(false);
    };
  }, [listening]);

  return over;
}
