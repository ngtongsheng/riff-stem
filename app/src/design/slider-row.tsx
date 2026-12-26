// A slider with its name before it and its value after it, on one row.

import { Slider, Stack } from "@ngtongsheng/design-system";
import type { ComponentProps } from "react";
import "./base.css";
import "./slider-row.css";

export function SliderRow(slider: ComponentProps<typeof Slider>) {
  return (
    <Stack direction="row" gap={8} align="center">
      <span className="ui-slider-row-name">{slider.label}</span>
      <Slider {...slider} />
      <span className="ui-slider-row-value">{slider.text ?? slider.value}</span>
    </Stack>
  );
}
