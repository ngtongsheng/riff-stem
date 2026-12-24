// Mute or solo for one lane.

import "./base.css";
import "./lane-button.css";

interface LaneButtonProps {
  letter: "M" | "S";
  /** The accessible name, such as "Mute Vocals". */
  label: string;
  on: boolean;
  onFlip: () => void;
}

export function LaneButton({ letter, label, on, onFlip }: LaneButtonProps) {
  return (
    <button type="button" className="ui-lane-button" aria-label={label} aria-pressed={on} onClick={onFlip}>
      {letter}
    </button>
  );
}
