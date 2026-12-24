// One choice out of a few, side by side. Native radios, so the arrows move the choice.

import { useId } from "react";
import "./base.css";
import "./segments.css";

interface SegmentsProps<T extends string | number> {
  /** The accessible name. */
  label: string;
  options: readonly T[];
  /** What an option reads as, when that is not the option itself. */
  text?: (option: T) => string;
  value: T;
  onPick: (option: T) => void;
}

export function Segments<T extends string | number>({ label, options, text, value, onPick }: SegmentsProps<T>) {
  const group = useId();
  return (
    <fieldset className="ui-segments" aria-label={label}>
      {options.map((option) => (
        <label key={option} className="ui-segment">
          <input type="radio" name={group} checked={option === value} onChange={() => onPick(option)} />
          <span>{text ? text(option) : option}</span>
        </label>
      ))}
    </fieldset>
  );
}
