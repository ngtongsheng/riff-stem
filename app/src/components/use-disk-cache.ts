// The cache folder as the Settings screen sees it: what it takes on disk, and changing, opening and clearing it.

import { open } from "@tauri-apps/plugin-dialog";
import { useEffect, useState } from "react";
import { type CacheInfo, type ClearedCache, cacheInfo, clearCache, openCacheFolder, setCacheFolder } from "../api.ts";
import type { Run } from "./use-backend.ts";

export type DiskCache = ReturnType<typeof useDiskCache>;

export function useDiskCache(run: Run, reloadModels: () => Promise<void>) {
  const [info, setInfo] = useState<CacheInfo>();
  // What the last clear had to leave.
  const [kept, setKept] = useState<ClearedCache["kept"]>([]);
  // Whether the clear is being asked about, and whether it is going on.
  const [asking, setAsking] = useState(false);
  const [clearing, setClearing] = useState(false);

  useEffect(() => {
    run(cacheInfo().then(setInfo));
  }, [run]);

  // What the last clear left has been seen when the next thing is asked for.
  const ask = (command: Promise<unknown>) => {
    setKept([]);
    run(command);
  };

  const change = async () => {
    const picked = await open({ directory: true, defaultPath: info?.nextFolder ?? info?.folder });
    if (!picked) return;
    const nextFolder = await setCacheFolder(picked);
    setInfo((current) => current && { ...current, nextFolder });
  };

  const clear = async () => {
    setClearing(true);
    try {
      const cleared = await clearCache();
      setKept(cleared.kept);
      await Promise.all([cacheInfo().then(setInfo), reloadModels()]);
    } finally {
      setClearing(false);
      setAsking(false);
    }
  };

  return {
    info,
    kept,
    asking,
    clearing,
    change: () => ask(change()),
    openFolder: () => ask(openCacheFolder()),
    askToClear: () => setAsking(true),
    cancelClear: () => setAsking(false),
    clear: () => ask(clear()),
  };
}
