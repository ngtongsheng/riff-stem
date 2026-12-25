// An on / off choice as a row: its label at the left, the track at the right. A press anywhere on the row flips it.

import { useId } from "react";
import { Tooltip } from "./tooltip.tsx";
import "./base.css";
import "./switch.css";

interface SwitchProps {
  label: string;
  on: boolean;
  hint?: string;
  onFlip: () => void;
}

export function Switch({ label, on, hint, onFlip }: SwitchProps) {
  const labelId = useId();
  return (
    <div className="ui-switch">
      <span>
        <span id={labelId}>{label}</span>
        {hint && <Tooltip text={hint} label={`About ${label}`} />}
      </span>
      <button
        type="button"
        role="switch"
        className="ui-switch-track"
        aria-checked={on}
        aria-labelledby={labelId}
        onClick={onFlip}
      >
        <span className="ui-switch-knob" />
      </button>
    </div>
  );
}
