// The gallery section of every part, under the name `design/` exports it with. A test fails for a part left out.

import type { ComponentType } from "react";
import { BadgeStates, CardStates, HeadingStates, ProgressBarStates } from "./boxes.tsx";
import { ButtonStates, IconButtonStates, IconStates, PlayButtonStates, WindowButtonStates } from "./controls.tsx";

export const PARTS = {
  Icon: IconStates,
  Button: ButtonStates,
  IconButton: IconButtonStates,
  WindowButton: WindowButtonStates,
  Card: CardStates,
  Heading: HeadingStates,
  Badge: BadgeStates,
  ProgressBar: ProgressBarStates,
  PlayButton: PlayButtonStates,
} satisfies Record<string, ComponentType>;
