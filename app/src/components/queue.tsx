// The queue card: its songs, what to know about the run, and where the stems go.

import { open } from "@tauri-apps/plugin-dialog";
import { type AppState, setSaveTo } from "../api.ts";
import { Button } from "../design/button.tsx";
import { Card } from "../design/card.tsx";
import { Heading } from "../design/heading.tsx";
import { Hint } from "../design/hint.tsx";
import { Notice } from "../design/notice.tsx";
import { PathField } from "../design/path-field.tsx";
import { ScrollArea } from "../design/scroll-area.tsx";
import { QueueSong } from "./queue-song.tsx";
import { queueTitle, saveToText } from "./queue-text.ts";
import "./queue.css";

interface QueueProps {
  state: AppState;
  /** The last thing the backend refused. */
  error?: string;
  run: (command: Promise<unknown>) => void;
}

/** One line at a time, the most urgent first. */
function notice({ state, error }: Pick<QueueProps, "state" | "error">) {
  if (error) return <Notice tone="error">{error}</Notice>;
  if (state.settingsNotice) return <Notice tone="warning">{state.settingsNotice}</Notice>;
  if (state.cpuFallback)
    return <Notice tone="warning">{`The GPU was not used, and the CPU is slow: ${state.cpuFallback}`}</Notice>;
  return null;
}

export function Queue({ state, error, run }: QueueProps) {
  const browse = async () => {
    const folder = await open({ directory: true, defaultPath: state.saveTo });
    if (folder) await setSaveTo(folder);
  };

  return (
    <Card tone="surface" className="queue">
      <div className="queue-body">
        <div className="queue-title">
          <Heading level="page">{queueTitle(state.songs, state.running)}</Heading>
          {/* Opens the "Add songs" overlay, which is not built yet. */}
          <Button tone="black" icon="plus">
            Add songs
          </Button>
        </div>
        {notice({ state, error })}
        <ScrollArea gap="tight">
          {state.songs.length === 0 && <Hint>No songs yet. Choose "Add songs" to start.</Hint>}
          {state.songs.map((song) => (
            <QueueSong key={song.id} song={song} run={run} />
          ))}
        </ScrollArea>
        <PathField text={saveToText(state.saveTo)} onBrowse={() => run(browse())} />
      </div>
    </Card>
  );
}
