// The player's Export button and its popup: what to save, in which format and where, then the bar while it saves.

import { Button, Heading, Message, Popup, ProgressBar, Segments, Stack } from "@ngtongsheng/design-system";
import { open } from "@tauri-apps/plugin-dialog";
import { useEffect, useState } from "react";
import type { ExportChoice, Song } from "../api.ts";
import { PathField } from "../design/path-field.tsx";
import { lastFolders } from "./queue-text.ts";
import type { Exports } from "./use-exports.ts";
import "./player.css";

const KINDS = [
  { id: "separate", label: "Separate stems" },
  { id: "mix", label: "One mixed file" },
] as const;
const FORMATS = (["wav", "flac", "mp3", "m4a"] as const).map((id) => ({ id, label: id.toUpperCase() }));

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

export function ExportPopup({ song, exports, gains, last, disabled }: ExportPopupProps) {
  const progress = exports.saving.get(song.id);
  const saving = progress !== undefined;
  const end = exports.ends.get(song.id);
  // A save that was left running shows again.
  const [shown, setShown] = useState(saving);
  // State, not a ref: a popup that starts open has to wait for its button to be there.
  const [anchor, setAnchor] = useState<HTMLButtonElement | null>(null);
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
      <Button
        ref={setAnchor}
        label="Export"
        icon="download"
        // The popup's Save is the black button while it is open.
        tone={shown ? "quiet" : "black"}
        disabled={disabled}
        aria-expanded={shown}
        onClick={toggle}
      />
      {shown && anchor && (
        <Popup anchor={anchor} title="Export" size="wide" onClose={close}>
          <Stack gap={8}>
            <Heading level={3} size="body">
              Save
            </Heading>
            <Segments
              label="Save"
              options={KINDS}
              value={choice.kind}
              onPick={(kind) => setPicked({ ...choice, kind })}
            />
          </Stack>
          <Stack gap={8}>
            <Heading level={3} size="body">
              Format
            </Heading>
            <Segments
              label="Format"
              options={FORMATS}
              value={choice.format}
              onPick={(format) => setPicked({ ...choice, format })}
            />
          </Stack>
          <Stack gap={8}>
            <Heading level={3} size="body">
              To
            </Heading>
            <PathField text={lastFolders(destination, 3)} onBrowse={browse} />
          </Stack>
          {error && <Message tone="failed" lines={[error]} />}
          {saving ? (
            <Stack direction="row" gap={8} align="center" className="player-saving">
              <ProgressBar label="Saving" tone="saving" value={progress ?? undefined} />
            </Stack>
          ) : (
            <Button label="Save" wide disabled={silent} onClick={save} />
          )}
        </Popup>
      )}
    </>
  );
}
