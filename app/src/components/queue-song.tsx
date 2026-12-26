// A queued song as a row: what its state looks like.

import { Badge, type BadgeTone, Button, ProgressBar } from "@ngtongsheng/design-system";
import { removeSong, type Song } from "../api.ts";
import { DownloadBar } from "../design/download-bar.tsx";
import { SongRow } from "../design/song-row.tsx";
import type { Run } from "./use-backend.ts";

const BADGES: Record<Song["state"], { word: string; tone: BadgeTone }> = {
  ready: { word: "Ready", tone: "ready" },
  downloading: { word: "Downloading", tone: "waiting" },
  splitting: { word: "Splitting", tone: "working" },
  done: { word: "Done", tone: "done" },
  failed: { word: "Failed", tone: "failed" },
};

/** Undefined while the size is unknown, which keeps the bar moving. */
function share(song: Song) {
  if (song.state === "ready") return 0;
  if (song.state === "done") return 1;
  return song.state === "failed" ? undefined : (song.progress ?? undefined);
}

interface QueueSongProps {
  song: Song;
  run: Run;
  onPlay: () => void;
}

function bar(song: Song) {
  if (song.state === "downloading") return <DownloadBar label={song.name} value={share(song)} />;
  const tone = song.state === "done" || song.state === "failed" ? song.state : "working";
  return <ProgressBar label={song.name} tone={tone} value={share(song)} />;
}

export function QueueSong({ song, run, onPlay }: QueueSongProps) {
  const badge = BADGES[song.state];
  return (
    <SongRow
      name={song.name}
      play={
        <Button
          iconOnly
          size="small"
          tone="quiet"
          icon="play"
          label={`Play ${song.name}`}
          disabled={song.state !== "done"}
          onClick={onPlay}
        />
      }
      badge={
        <Badge fixed tone={badge.tone}>
          {badge.word}
        </Badge>
      }
      barSaysIt={song.state === "splitting" || song.state === "done"}
      reason={song.state === "failed" ? song.reason : undefined}
      progress={bar(song)}
      remove={
        <Button
          iconOnly
          size="small"
          tone="quiet"
          icon="close"
          label={`Remove ${song.name}`}
          onClick={() => run(removeSong(song.id))}
        />
      }
    />
  );
}
