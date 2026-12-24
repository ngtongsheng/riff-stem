// Files dropped on the window. Only Tauri's event has their paths; an HTML drop does not.

import { getCurrentWebview } from "@tauri-apps/api/webview";
import { useEffect, useLayoutEffect, useRef, useState } from "react";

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
    let gone = false;
    const watching = getCurrentWebview().onDragDropEvent(({ payload }) => {
      if (gone || payload.type === "over") return;
      // A drag of anything but files has no paths.
      setOver(payload.type === "enter" && payload.paths.length > 0);
      if (payload.type === "drop" && payload.paths.length > 0) latest.current?.(payload.paths);
    });
    return () => {
      gone = true;
      setOver(false);
      watching.then((unlisten) => unlisten());
    };
  }, [listening]);

  return over;
}
