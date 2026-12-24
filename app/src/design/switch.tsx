// An on / off choice as a row: its name at the left, the track at the right. A press anywhere on the row flips it.

import { useId } from "react";
import { Tooltip } from "./tooltip.tsx";
import "./base.css";
import "./switch.css";

interface SwitchProps {
  name: string;
  on: boolean;
  tooltip?: string;
  onFlip: () => void;
}

export function Switch({ name, on, tooltip, onFlip }: SwitchProps) {
  const nameId = useId();
  return (
    <div className="ui-switch">
      <span>
        <span id={nameId}>{name}</span>
        {tooltip && <Tooltip text={tooltip} label={`About ${name}`} />}
      </span>
      <button
        type="button"
        role="switch"
        className="ui-switch-track"
        aria-checked={on}
        aria-labelledby={nameId}
        onClick={onFlip}
      >
        <span className="ui-switch-knob" />
      </button>
    </div>
  );
}
