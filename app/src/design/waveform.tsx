// A stem's loudness over the song as bars, dark up to the playing position. The seek bar is what says and moves the
// position, so this is a picture only.

import { classNames } from "./class-names.ts";
import "./base.css";
import "./waveform.css";

export const WAVEFORM_BARS = 72;

interface WaveformProps {
  /** `WAVEFORM_BARS` peaks, 0 to 1. A missing one is silence. */
  peaks: readonly number[];
  /** How far the song has played, 0 to 1. */
  played: number;
  /** The lane is muted, or another is soloed. */
  faded?: boolean;
}

export function Waveform({ peaks, played, faded }: WaveformProps) {
  const playedBars = Math.floor(played * WAVEFORM_BARS);
  const bars = Array.from({ length: WAVEFORM_BARS }, (_, at) => ({ at, peak: peaks[at] ?? 0 }));
  return (
    <div className={classNames("ui-waveform", faded && "ui-waveform-faded")} aria-hidden="true">
      {bars.map(({ at, peak }) => (
        <span
          key={at}
          className={at < playedBars ? "ui-waveform-played" : undefined}
          style={{ height: `${10 + peak * 110}px` }}
        />
      ))}
    </div>
  );
}
