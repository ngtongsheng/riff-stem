// A card's large figure, with a fact on its baseline.

import { Stack } from "@ngtongsheng/design-system";
import { Caption } from "./caption.tsx";
import "./base.css";
import "./figure.css";

interface FigureProps {
  text: string;
  hint?: string;
}

export function Figure({ text, hint }: FigureProps) {
  return (
    <Stack direction="row" gap={8} align="baseline" className="ui-figure">
      <h2 className="ui-figure-text">{text}</h2>
      {hint && <Caption tone="strong">{hint}</Caption>}
    </Stack>
  );
}
