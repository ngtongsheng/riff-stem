// A slider with its name and value: above it for a method setting or a lane's volume, or on one row with it.

import type { ComponentProps } from "react";
import { Field } from "./field.tsx";
import { Slider } from "./slider.tsx";
import { Tooltip } from "./tooltip.tsx";
import "./base.css";
import "./labelled-slider.css";

interface LabelledSliderProps extends Omit<ComponentProps<typeof Slider>, "label"> {
  name: string;
  tooltip?: string;
  /** Name, track and value side by side. */
  row?: boolean;
}

export function LabelledSlider({ name, tooltip, row, ...slider }: LabelledSliderProps) {
  const value = slider.valueText ?? slider.value;
  if (row) {
    return (
      <div className="ui-slider-row">
        <span className="ui-slider-row-name">
          {name}
          {tooltip && <Tooltip text={tooltip} label={`About ${name}`} />}
        </span>
        <Slider {...slider} label={name} />
        <span className="ui-slider-row-value">{value}</span>
      </div>
    );
  }
  return (
    <Field name={name} tooltip={tooltip} value={value}>
      <Slider {...slider} label={name} />
    </Field>
  );
}
