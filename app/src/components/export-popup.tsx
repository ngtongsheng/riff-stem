// The player's Export button and its popup: what to save, in which format and where, then the bar while it saves.

import { open } from "@tauri-apps/plugin-dialog";
import { useEffect, useState } from "react";
import type { ExportChoice, Song } from "../api.ts";
import { Button } from "../design/button.tsx";
import { Heading } from "../design/heading.tsx";
import { Notice } from "../design/notice.tsx";
import { PathField } from "../design/path-field.tsx";
import { Popup } from "../design/popup.tsx";
import { ProgressBar } from "../design/progress-bar.tsx";
import { Segments } from "../design/segments.tsx";
import { lastFolders } from "./queue-text.ts";
import type { Exports } from "./use-exports.ts";

const KIND_TEXTS = { separate: "Separate stems", mix: "One mixed file" } as const;
const KINDS = ["separate", "mix"] as const;
const FORMATS = ["wav", "flac", "mp3", "m4a"] as const;

interface ExportPopupProps {
  /** Its own folder is where the files go unless another is picked (D7). */
  song: Extract<Song, { state: "done" }>;
  exports: Exports;
  /** What each lane plays at, which is what a mix is saved with. */
  gains: readonly number[];
  /** What was saved with last. */
  last: ExportChoice;
  disabled: boolean;
}

/** Stands in a positioned box, above which the popup opens. */
export function ExportPopup({ song, exports, gains, last, disabled }: ExportPopupProps) {
  const progress = exports.saving.get(song.id);
  const saving = progress !== undefined;
  const end = exports.ends.get(song.id);
  // A save that was left running shows again.
  const [shown, setShown] = useState(saving);
  const [picked, setPicked] = useState<ExportChoice>();
  const [browsed, setBrowsed] = useState<string>();
  const [browseError, setBrowseError] = useState<string>();

  const choice = picked ?? last;
  const destination = browsed ?? song.folder;
  const silent = choice.kind === "mix" && gains.every((gain) => gain === 0);
  const error = browseError ?? end?.error;

  // The popup is where a failure shows, so only a success closes it.
  useEffect(() => {
    if (end && end.error === undefined) setShown(false);
  }, [end]);

  const close = () => {
    if (!saving) setShown(false);
  };

  const toggle = () => {
    if (shown) return close();
    setPicked(undefined);
    setBrowsed(undefined);
    setBrowseError(undefined);
    exports.dismiss(song.id);
    setShown(true);
  };

  const browse = async () => {
    try {
      const chosen = await open({ directory: true, defaultPath: destination });
      if (chosen) setBrowsed(chosen);
    } catch (reason) {
      setBrowseError(String(reason));
    }
  };

  const save = () => {
    setBrowseError(undefined);
    exports.save(song, choice, destination, gains);
  };

  return (
    <>
      <Button tone="black" icon="download" disabled={disabled} aria-expanded={shown} onClick={toggle}>
        Export
      </Button>
      {shown && (
        <Popup label="Export" onClose={close}>
          <Heading level="section">Save</Heading>
          <Segments
            label="Save"
            options={KINDS}
            text={(kind) => KIND_TEXTS[kind]}
            value={choice.kind}
            onPick={(kind) => setPicked({ ...choice, kind })}
          />
          <Heading level="section">Format</Heading>
          <Segments
            label="Format"
            options={FORMATS}
            text={(format) => format.toUpperCase()}
            value={choice.format}
            onPick={(format) => setPicked({ ...choice, format })}
          />
          <Heading level="section">To</Heading>
          <PathField text={lastFolders(destination, 3)} onBrowse={browse} />
          {error && <Notice tone="error">{error}</Notice>}
          {saving ? (
            <ProgressBar label="Saving" tone="saving" value={progress ?? undefined} />
          ) : (
            <Button tone="black" disabled={silent} onClick={save}>
              Save
            </Button>
          )}
        </Popup>
      )}
    </>
  );
}
