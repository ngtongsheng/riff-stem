// A slider with its name and value: above it for a method setting or a lane's volume, or on one row with it.

import { Slider, Stack } from "@ngtongsheng/design-system";
import type { ComponentProps } from "react";
import { Field } from "./field.tsx";
import "./base.css";
import "./labelled-slider.css";

type LabelledSliderProps = ComponentProps<typeof Slider> &
  (
    | { row?: false; hint?: string }
    /** Name, track and value side by side. */
    | { row: true; hint?: never }
  );

export function LabelledSlider({ label, hint, row, ...slider }: LabelledSliderProps) {
  const text = slider.text ?? slider.value;
  if (row) {
    return (
      <Stack direction="row" gap={8} align="center">
        <span className="ui-slider-row-name">{label}</span>
        <Slider {...slider} label={label} />
        <span className="ui-slider-row-value">{text}</span>
      </Stack>
    );
  }
  return (
    <Field label={label} hint={hint} text={text}>
      <Slider {...slider} label={label} />
    </Field>
  );
}
