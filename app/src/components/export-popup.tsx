// The player's Export button and its popup: what to save, in which format and where, then the bar while it saves.

import { open } from "@tauri-apps/plugin-dialog";
import { useState } from "react";
import { type ExportChoice, exportSong } from "../api.ts";
import { Button } from "../design/button.tsx";
import { Heading } from "../design/heading.tsx";
import { Notice } from "../design/notice.tsx";
import { PathField } from "../design/path-field.tsx";
import { Popup } from "../design/popup.tsx";
import { ProgressBar } from "../design/progress-bar.tsx";
import { Segments } from "../design/segments.tsx";
import { lastFolders } from "./queue-text.ts";
import "./export-popup.css";

const KINDS: readonly { kind: ExportChoice["kind"]; label: string }[] = [
  { kind: "separate", label: "Separate stems" },
  { kind: "mix", label: "One mixed file" },
];
const FORMATS: readonly { format: ExportChoice["format"]; label: string }[] = [
  { format: "wav", label: "WAV" },
  { format: "flac", label: "FLAC" },
  { format: "mp3", label: "MP3" },
  { format: "m4a", label: "M4A" },
];

interface ExportPopupProps {
  id: number;
  /** The song's own folder, where the files go unless another is picked (D7). */
  folder: string;
  /** What each lane plays at, which is what a mix is saved with. */
  gains: readonly number[];
  /** What was saved with last. */
  last: ExportChoice;
  disabled: boolean;
}

/** Stands in a positioned box, above which the popup opens. */
export function ExportPopup({ id, folder, gains, last, disabled }: ExportPopupProps) {
  const [shown, setShown] = useState(false);
  const [picked, setPicked] = useState<ExportChoice>();
  const [browsed, setBrowsed] = useState<string>();
  const [saving, setSaving] = useState<{ progress: number | null }>();
  const [error, setError] = useState<string>();

  const choice = picked ?? last;
  const destination = browsed ?? folder;
  const silent = choice.kind === "mix" && gains.every((gain) => gain === 0);

  // A save keeps the popup, which is where it says how it ended.
  const close = () => {
    if (!saving) setShown(false);
  };

  const toggle = () => {
    if (shown) return close();
    setPicked(undefined);
    setBrowsed(undefined);
    setError(undefined);
    setShown(true);
  };

  const browse = async () => {
    try {
      const chosen = await open({ directory: true, defaultPath: destination });
      if (chosen) setBrowsed(chosen);
    } catch (reason) {
      setError(String(reason));
    }
  };

  const save = async () => {
    setError(undefined);
    setSaving({ progress: 0 });
    try {
      await exportSong(id, choice, destination, gains, (progress) =>
        // A late report does not bring the bar back.
        setSaving((current) => current && { progress }),
      );
      setShown(false);
    } catch (reason) {
      setError(String(reason));
    }
    setSaving(undefined);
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
            options={KINDS.map(({ label }) => label)}
            value={KINDS.find(({ kind }) => kind === choice.kind)?.label ?? ""}
            onPick={(label) => {
              const kind = KINDS.find((option) => option.label === label)?.kind;
              if (kind) setPicked({ ...choice, kind });
            }}
          />
          <Heading level="section">Format</Heading>
          <Segments
            label="Format"
            options={FORMATS.map(({ label }) => label)}
            value={FORMATS.find(({ format }) => format === choice.format)?.label ?? ""}
            onPick={(label) => {
              const format = FORMATS.find((option) => option.label === label)?.format;
              if (format) setPicked({ ...choice, format });
            }}
          />
          <Heading level="section">To</Heading>
          <PathField text={lastFolders(destination, 3)} onBrowse={browse} />
          {error && <Notice tone="error">{error}</Notice>}
          {saving ? (
            <div className="export-saving">
              <ProgressBar label="Saving" tone="saving" value={saving.progress ?? undefined} />
            </div>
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
