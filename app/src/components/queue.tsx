// The queue card: its songs, what to know about the run, and where the stems go.

import { Button, Card, Stack } from "@ngtongsheng/design-system";
import { open } from "@tauri-apps/plugin-dialog";
import { type AppState, setSaveTo } from "../api.ts";
import { EmptyArea } from "../design/empty-area.tsx";
import { Heading } from "../design/heading.tsx";
import { PathField } from "../design/path-field.tsx";
import { ScrollArea } from "../design/scroll-area.tsx";
import { NoticeLine } from "./notice-line.tsx";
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
  if (error) return <NoticeLine tone="failed" text={error} />;
  if (exported)
    return <NoticeLine tone={exported.error === undefined ? "done" : "failed"} text={exportText(exported)} />;
  if (state.settingsNotice) return <NoticeLine tone="waiting" text={state.settingsNotice} />;
  if (state.cpuFallback)
    return <NoticeLine tone="waiting" text={`The GPU was not used, and the CPU is slow: ${state.cpuFallback}`} />;
  return null;
}

export function Queue({ state, error, exported, run, onAddSongs, onPlay }: QueueProps) {
  const browse = async () => {
    const folder = await open({ directory: true, defaultPath: state.saveTo });
    if (folder) await setSaveTo(folder);
  };

  return (
    <div className="app-cell queue">
      <Card>
        <Stack gap={16} className="app-fill">
          <Stack direction="row" gap={16} align="center" className="queue-title">
            <Heading level="page">{queueTitle(state.songs, state.running)}</Heading>
            <Button label="Add songs" icon="plus" size="small" onClick={onAddSongs} />
          </Stack>
          <Stack gap={8} className="app-fill">
            {notice({ state, error, exported })}
            <ScrollArea gap="tight">
              {state.songs.length === 0 && <EmptyArea title={'No songs yet. Choose "Add songs" to start.'} />}
              {state.songs.map((song) => (
                <QueueSong key={song.id} song={song} run={run} onPlay={() => onPlay(song.id)} />
              ))}
            </ScrollArea>
            <PathField text={saveToText(state.saveTo)} onBrowse={() => run(browse())} />
          </Stack>
        </Stack>
      </Card>
    </div>
  );
}
