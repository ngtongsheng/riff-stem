// A queued song as a row: what its state looks like.

import { removeSong, type Song } from "../api.ts";
import { Badge } from "../design/badge.tsx";
import { IconButton } from "../design/icon-button.tsx";
import { PlayButton } from "../design/play-button.tsx";
import { ProgressBar } from "../design/progress-bar.tsx";
import { SongRow } from "../design/song-row.tsx";

const WORDS: Record<Song["state"], string> = {
  ready: "Ready",
  downloading: "Downloading",
  splitting: "Splitting",
  done: "Done",
  failed: "Failed",
};

/** Undefined while the size is unknown, which keeps the bar moving. */
function share(song: Song) {
  if (song.state === "ready") return 0;
  if (song.state === "done") return 1;
  return song.state === "failed" ? undefined : (song.progress ?? undefined);
}

interface QueueSongProps {
  song: Song;
  run: (command: Promise<unknown>) => void;
}

export function QueueSong({ song, run }: QueueSongProps) {
  return (
    <SongRow
      name={song.name}
      play={
        // Opens the player, which is not built yet.
        <PlayButton playing={false} label={`Play ${song.name}`} disabled={song.state !== "done"} onClick={() => {}} />
      }
      badge={<Badge tone={song.state}>{WORDS[song.state]}</Badge>}
      reason={song.state === "failed" ? song.reason : undefined}
      progress={<ProgressBar label={song.name} tone={song.state} value={share(song)} />}
      remove={
        <IconButton icon="close" label={`Remove ${song.name}`} size={14} onClick={() => run(removeSong(song.id))} />
      }
    />
  );
}
