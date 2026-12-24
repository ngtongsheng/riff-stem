// A slider under its name and value: a method setting, or a lane's volume.

import type { ComponentProps } from "react";
import { Field } from "./field.tsx";
import { Slider } from "./slider.tsx";

interface LabelledSliderProps extends Omit<ComponentProps<typeof Slider>, "label"> {
  name: string;
  tooltip?: string;
}

export function LabelledSlider({ name, tooltip, ...slider }: LabelledSliderProps) {
  return (
    <Field name={name} tooltip={tooltip} value={slider.valueText ?? slider.value}>
      <Slider {...slider} label={name} />
    </Field>
  );
}
