// How the gallery lays states out: each under its name, side by side.

import { Stack } from "@ngtongsheng/design-system";
import type { ReactNode } from "react";

interface StateProps {
  name: string;
  /** In px, where the part takes its container's. */
  width?: number;
  children: ReactNode;
}

export function State({ name, width, children }: StateProps) {
  return (
    <Stack gap={8} align={width ? "stretch" : "start"} style={{ width }}>
      {children}
      <span className="gallery-state-name">{name}</span>
    </Stack>
  );
}

interface StatesProps {
  title?: string;
  /** Parts that sit on a card in the app are shown on white. */
  ground?: "surface";
  children: ReactNode;
}

export function States({ title, ground, children }: StatesProps) {
  return (
    <Stack as="section" gap={8}>
      {title && <h2 className="gallery-states-title">{title}</h2>}
      <Stack direction="row" gap={24} wrap align="start" className={ground && "gallery-ground-surface"}>
        {children}
      </Stack>
    </Stack>
  );
}
