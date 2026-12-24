// A track with a round handle, on the native range input.

import type { CSSProperties } from "react";
import "./base.css";
import "./slider.css";

interface SliderProps {
  /** The accessible name. */
  label: string;
  value: number;
  min?: number;
  max: number;
  step?: number;
  /** What a screen reader says instead of the number, such as "1:24". */
  valueText?: string;
  disabled?: boolean;
  onChange: (value: number) => void;
}

export function Slider({ label, value, min = 0, max, step, valueText, disabled, onChange }: SliderProps) {
  const share = max > min ? (value - min) / (max - min) : 0;
  return (
    <input
      type="range"
      className="ui-slider"
      style={{ "--slider-share": `${share * 100}%` } as CSSProperties}
      aria-label={label}
      aria-valuetext={valueText}
      min={min}
      max={max}
      step={step}
      value={value}
      disabled={disabled}
      onChange={(event) => onChange(event.currentTarget.valueAsNumber)}
    />
  );
}
