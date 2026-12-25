// One stem in the player: a band in its colour with its name, buttons, waveform and volume.

import { Stack } from "@ngtongsheng/design-system";
import type { ReactNode } from "react";
import type { LaneTone } from "./lane-tone.ts";
import "./base.css";
import "./lane.css";

interface LaneProps {
  name: string;
  tone: LaneTone;
  /** Mute and solo. */
  buttons: ReactNode;
  volume: ReactNode;
  /** The waveform. */
  children: ReactNode;
}

export function Lane({ name, tone, buttons, volume, children }: LaneProps) {
  return (
    <Stack as="section" direction="row" gap={16} align="center" className={`ui-lane ui-lane-${tone}`} aria-label={name}>
      <h2 className="ui-lane-name" title={name}>
        {name}
      </h2>
      <Stack direction="row" gap={8} className="ui-lane-buttons">
        {buttons}
      </Stack>
      {children}
      <div className="ui-lane-volume">{volume}</div>
    </Stack>
  );
}
