// One song in the queue: play, name, status, then its progress or why it failed, and remove.

import { Stack } from "@ngtongsheng/design-system";
import type { ReactNode } from "react";
import "./base.css";
import "./song-row.css";

interface SongRowProps {
  name: string;
  play: ReactNode;
  badge: ReactNode;
  /** The progress bar. `reason` takes its place. */
  progress?: ReactNode;
  reason?: string;
  remove: ReactNode;
}

export function SongRow({ name, play, badge, progress, reason, remove }: SongRowProps) {
  return (
    <Stack direction="row" gap={8} align="center" className="ui-song-row">
      {play}
      <span className="ui-song-row-name" title={name}>
        {name}
      </span>
      {badge}
      <span className="ui-song-row-end">
        {reason === undefined ? (
          progress
        ) : (
          <span className="ui-song-row-reason" title={reason}>
            {reason}
          </span>
        )}
      </span>
      {remove}
    </Stack>
  );
}
