// The backend as the screen sees it: its state, the model catalog, and the last thing it refused.

import { useCallback, useEffect, useState } from "react";
import {
  type AppState,
  addSongs,
  type CatalogModel,
  listModels,
  type SplitSettings,
  setSplitSettings,
  watchState,
} from "../api.ts";

export function useBackend() {
  const [state, setState] = useState<AppState>();
  const [models, setModels] = useState<CatalogModel[]>([]);
  const [error, setError] = useState<string>();

  const report = (reason: unknown) => setError(String(reason));

  const reloadModels = useCallback(
    () => listModels().then(setModels, (reason: unknown) => setError(String(reason))),
    [],
  );

  /** Runs a command and keeps what it says when it refuses. */
  const run = (command: Promise<unknown>) => {
    setError(undefined);
    command.catch(report);
  };

  useEffect(() => {
    let gone = false;
    const fail = (reason: unknown) => setError(String(reason));
    const watching = watchState((next) => {
      if (!gone) setState(next);
    });
    watching.catch(fail);
    reloadModels();
    return () => {
      gone = true;
      // A failed watch is reported above.
      watching.then(
        (unlisten) => unlisten(),
        () => {},
      );
    };
  }, [reloadModels]);

  /** Adds songs. What is not one is shown like any refusal. */
  const add = (paths: string[], links: string[]) => {
    setError(undefined);
    addSongs(paths, links).then((refused) => {
      if (refused.length > 0) setError(refused.join(" · "));
    }, report);
  };

  // Shown before the backend answers, or a dragged slider would jump back to the old value.
  const changeSplit = (split: SplitSettings) => {
    const before = state?.split;
    setState((current) => current && { ...current, split });
    setError(undefined);
    setSplitSettings(split).catch((reason: unknown) => {
      if (before) setState((current) => current && { ...current, split: before });
      report(reason);
    });
  };

  return { state, models, reloadModels, error, run, add, changeSplit };
}
