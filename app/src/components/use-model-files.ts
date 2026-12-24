// Fetching and deleting model files. The window holds it, so a download still shows when the dialog is opened again.

import { useEffect, useState } from "react";
import { downloadModel, removeModel, watchDownloads } from "../api.ts";

/** `id` is set when `reason` does not name the model itself. */
interface ModelProblem {
  id?: string;
  reason: string;
}

export function useModelFiles(reloadModels: () => Promise<void>) {
  // Progress by model id, null when unknown.
  const [downloads, setDownloads] = useState<ReadonlyMap<string, number | null>>(new Map());
  const [problem, setProblem] = useState<ModelProblem>();

  useEffect(() => {
    let gone = false;
    const watching = watchDownloads((download) => {
      if (gone) return;
      const { id } = download;
      if (download.state === "downloading") {
        setDownloads((current) => new Map(current).set(id, download.progress));
        return;
      }
      if (download.state === "failed") setProblem({ id, reason: download.reason });
      // The bar stays until the list knows, or the download button would flash back.
      reloadModels().finally(() => setDownloads((current) => without(current, id)));
    });
    watching.catch((reason: unknown) => setProblem({ reason: String(reason) }));
    return () => {
      gone = true;
      // A failed watch is reported above.
      watching.then(
        (unlisten) => unlisten(),
        () => {},
      );
    };
  }, [reloadModels]);

  const download = (id: string) => {
    setProblem(undefined);
    setDownloads((current) => new Map(current).set(id, null));
    downloadModel(id).catch((reason: unknown) => {
      setDownloads((current) => without(current, id));
      setProblem({ id, reason: String(reason) });
    });
  };

  const remove = (id: string) => {
    setProblem(undefined);
    removeModel(id).then(reloadModels, (reason: unknown) => setProblem({ reason: String(reason) }));
  };

  return { downloads, problem, download, remove, dismiss: () => setProblem(undefined) };
}

function without(downloads: ReadonlyMap<string, number | null>, id: string) {
  const rest = new Map(downloads);
  rest.delete(id);
  return rest;
}
