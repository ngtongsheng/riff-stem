// The queue card: its songs, what to know about the run, and where the stems go.

import { open } from "@tauri-apps/plugin-dialog";
import { type AppState, setSaveTo } from "../api.ts";
import { Button } from "../design/button.tsx";
import { Card } from "../design/card.tsx";
import { EmptyArea } from "../design/empty-area.tsx";
import { Heading } from "../design/heading.tsx";
import { Notice } from "../design/notice.tsx";
import { PathField } from "../design/path-field.tsx";
import { ScrollArea } from "../design/scroll-area.tsx";
import { QueueSong } from "./queue-song.tsx";
import { type ExportEnd, exportText, queueTitle, saveToText } from "./queue-text.ts";
import type { Run } from "./use-backend.ts";
import "./queue.css";

interface QueueProps {
  state: AppState;
  /** The last thing the backend refused. */
  error?: string;
  /** A save that ended while its song's player was not open. */
  exported?: ExportEnd;
  run: Run;
  onAddSongs: () => void;
  /** Opens a done song in the player. */
  onPlay: (id: number) => void;
}

/** One line at a time, the most urgent first. */
function notice({ state, error, exported }: Pick<QueueProps, "state" | "error" | "exported">) {
  if (error) return <Notice tone="error">{error}</Notice>;
  if (exported) return <Notice tone={exported.error === undefined ? "done" : "error"}>{exportText(exported)}</Notice>;
  if (state.settingsNotice) return <Notice tone="warning">{state.settingsNotice}</Notice>;
  if (state.cpuFallback)
    return <Notice tone="warning">{`The GPU was not used, and the CPU is slow: ${state.cpuFallback}`}</Notice>;
  return null;
}

export function Queue({ state, error, exported, run, onAddSongs, onPlay }: QueueProps) {
  const browse = async () => {
    const folder = await open({ directory: true, defaultPath: state.saveTo });
    if (folder) await setSaveTo(folder);
  };

  return (
    <Card tone="surface" className="queue">
      <div className="queue-body">
        <div className="queue-title">
          <Heading level="page">{queueTitle(state.songs, state.running)}</Heading>
          <Button tone="black" icon="plus" onClick={onAddSongs}>
            Add songs
          </Button>
        </div>
        {notice({ state, error, exported })}
        <ScrollArea gap="tight">
          {state.songs.length === 0 && <EmptyArea title={'No songs yet. Choose "Add songs" to start.'} />}
          {state.songs.map((song) => (
            <QueueSong key={song.id} song={song} run={run} onPlay={() => onPlay(song.id)} />
          ))}
        </ScrollArea>
        <PathField text={saveToText(state.saveTo)} onBrowse={() => run(browse())} />
      </div>
    </Card>
  );
}
