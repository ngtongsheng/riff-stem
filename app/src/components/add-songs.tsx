// The "Add songs" window: browse, drop or paste a link, then add the whole list to the queue.

import { Button, Dialog, Stack, TextField } from "@ngtongsheng/design-system";
import { open } from "@tauri-apps/plugin-dialog";
import { useState } from "react";
import { DropZone } from "../design/drop-zone.tsx";
import { FileCard } from "../design/file-card.tsx";
import {
  AUDIO_EXTENSIONS,
  addLabel,
  type Chosen,
  chosenName,
  chosenPath,
  toLink,
  withChosen,
} from "./add-songs-list.ts";
import type { Run } from "./use-backend.ts";
import { useFileDrop } from "./use-file-drop.ts";

interface AddSongsProps {
  onAdd: (paths: string[], links: string[]) => void;
  onClose: () => void;
  run: Run;
}

export function AddSongs({ onAdd, onClose, run }: AddSongsProps) {
  const [chosen, setChosen] = useState<Chosen[]>([]);
  const [text, setText] = useState("");
  const [refused, setRefused] = useState(false);

  const addPaths = (paths: string[]) => setChosen((list) => withChosen(list, paths.map(chosenPath)));
  const over = useFileDrop(addPaths);

  const browse = async () => {
    const files = await open({ multiple: true, filters: [{ name: "Audio", extensions: AUDIO_EXTENSIONS }] });
    if (files) addPaths(files);
  };

  // A link still in the field counts, so it need not be entered first.
  const typed = toLink(text);
  const songs = typed ? withChosen(chosen, [typed]) : chosen;
  const notLink = !typed && text.trim() !== "";

  const enter = () => {
    if (!typed) return setRefused(notLink);
    setChosen(songs);
    setText("");
  };

  const add = () => {
    const values = (kind: Chosen["kind"]) => songs.filter((song) => song.kind === kind).map((song) => song.value);
    onAdd(values("path"), values("link"));
    onClose();
  };

  return (
    <Dialog
      title="Add songs"
      onClose={onClose}
      answers={
        <>
          <Button label="Cancel" tone="quiet" onClick={onClose} />
          <Button label={addLabel(songs.length)} disabled={songs.length === 0} onClick={add} />
        </>
      }
    >
      <DropZone
        title="Drop songs or folder, or click to browse"
        hint="MP3 · M4A · FLAC · WAV · OGG · Opus"
        roomy={chosen.length === 0}
        over={over}
        onBrowse={() => run(browse())}
      />
      <TextField
        label="Song link"
        placeholder="Paste a link"
        value={text}
        error={refused ? "Not a web link" : undefined}
        onChange={(event) => {
          setText(event.target.value);
          setRefused(false);
        }}
        onKeyDown={(event) => {
          if (event.key === "Enter") enter();
        }}
        onBlur={() => setRefused(notLink)}
      />
      {chosen.length > 0 && (
        <Stack gap={8}>
          {chosen.map((song) => (
            <FileCard
              key={song.value}
              name={chosenName(song)}
              onRemove={() => setChosen((list) => list.filter((other) => other !== song))}
            />
          ))}
        </Stack>
      )}
    </Dialog>
  );
}
