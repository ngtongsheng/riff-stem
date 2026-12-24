// Saving the stems of done songs. The window holds it, so that a save which outlives the player still says how it ended.

import { useState } from "react";
import { type ExportChoice, exportSong } from "../api.ts";
import { type ById, withId, withoutId } from "./by-id.ts";
import type { ExportEnd } from "./queue-text.ts";

export type Exports = ReturnType<typeof useExports>;

export function useExports() {
  // Progress by song id, null while unknown.
  const [saving, setSaving] = useState<ById<number, number | null>>(new Map());
  // The last end of each song's saves that has not been dismissed.
  const [ends, setEnds] = useState<ById<number, ExportEnd>>(new Map());

  const dismiss = (id: number) => setEnds((current) => withoutId(current, id));

  const save = async (
    { id, name }: { id: number; name: string },
    choice: ExportChoice,
    destination: string,
    gains: readonly number[],
  ) => {
    dismiss(id);
    setSaving((current) => withId(current, id, 0));
    let error: string | undefined;
    try {
      await exportSong(id, choice, destination, gains, (progress) =>
        // A late report does not bring the bar back.
        setSaving((current) => (current.has(id) ? withId(current, id, progress) : current)),
      );
    } catch (reason) {
      error = String(reason);
    }
    setSaving((current) => withoutId(current, id));
    setEnds((current) => withId(current, id, { name, destination, error }));
  };

  return { saving, ends, save, dismiss, dismissAll: () => setEnds(new Map()) };
}
