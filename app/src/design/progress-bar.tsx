// How far a song or a save has got.

import type { StatusTone } from "./status-tone.ts";
import "./base.css";
import "./progress-bar.css";

interface ProgressBarProps {
  /** The accessible name. */
  label: string;
  /** `ready` has no fill of its own; `saving` is for an export. */
  tone: StatusTone | "saving";
  /** 0 to 1. Left out: the length is not known yet, and the bar keeps moving. */
  value?: number;
}

export function ProgressBar({ label, tone, value }: ProgressBarProps) {
  return <progress className={`ui-progress ui-progress-${tone}`} aria-label={label} max={1} value={value} />;
}
