// Fetching and deleting model files. The window holds it, so a download still shows when the dialog is opened again.

import { useEffect, useState } from "react";
import { downloadModel, type ModelDownload, removeModel, watchDownloads } from "../api.ts";
import { type ById, withId, withoutId } from "./by-id.ts";
import { subscribe } from "./subscribe.ts";

/** `id` is set when `reason` does not name the model itself. */
interface ModelProblem {
  id?: string;
  reason: string;
}

export type ModelFiles = ReturnType<typeof useModelFiles>;

export function useModelFiles(reloadModels: () => Promise<void>) {
  // Progress by model id, null when unknown.
  const [downloads, setDownloads] = useState<ById<string, number | null>>(new Map());
  const [problem, setProblem] = useState<ModelProblem>();

  useEffect(() => {
    const onDownload = (download: ModelDownload) => {
      const { id } = download;
      if (download.state === "downloading") {
        setDownloads((current) => withId(current, id, download.progress));
        return;
      }
      if (download.state === "failed") setProblem({ id, reason: download.reason });
      // The bar stays until the list knows, or the download button would flash back.
      reloadModels().finally(() => setDownloads((current) => withoutId(current, id)));
    };
    return subscribe(watchDownloads, onDownload, (reason) => setProblem({ reason: String(reason) }));
  }, [reloadModels]);

  const download = (id: string) => {
    setProblem(undefined);
    setDownloads((current) => withId(current, id, null));
    downloadModel(id).catch((reason: unknown) => {
      setDownloads((current) => withoutId(current, id));
      setProblem({ id, reason: String(reason) });
    });
  };

  const remove = (id: string) => {
    setProblem(undefined);
    removeModel(id).then(reloadModels, (reason: unknown) => setProblem({ reason: String(reason) }));
  };

  return { downloads, problem, download, remove, dismiss: () => setProblem(undefined) };
}
