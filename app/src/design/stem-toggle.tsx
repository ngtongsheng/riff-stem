// Keeps or leaves out one stem, in its lane's colour; faded when left out.

import type { LaneTone } from "./lane-tone.ts";
import "./base.css";
import "./stem-toggle.css";

interface StemToggleProps {
  name: string;
  tone: LaneTone;
  on: boolean;
  onFlip: () => void;
}

export function StemToggle({ name, tone, on, onFlip }: StemToggleProps) {
  return (
    <button type="button" className="ui-stem-toggle" aria-pressed={on} onClick={onFlip}>
      <span className={`ui-stem-toggle-${tone}`}>{name}</span>
    </button>
  );
}
