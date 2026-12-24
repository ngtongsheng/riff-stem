// One stem in the player: a band in its colour with its name, buttons, waveform and volume.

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
    <section className={`ui-lane ui-lane-${tone}`} aria-label={name}>
      <h2 className="ui-lane-name" title={name}>
        {name}
      </h2>
      {buttons}
      {children}
      <div className="ui-lane-volume">{volume}</div>
    </section>
  );
}
