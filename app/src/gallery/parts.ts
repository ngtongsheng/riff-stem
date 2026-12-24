// The gallery section of every part, under the name `design/` exports it with. A test fails for a part left out.

import type { ComponentType } from "react";
import { BadgeStates, CardStates, HeadingStates, ProgressBarStates } from "./boxes.tsx";
import {
  FieldStates,
  LabelledSliderStates,
  SegmentsStates,
  SliderStates,
  StemToggleStates,
  SwitchStates,
  TooltipStates,
} from "./choices.tsx";
import { ButtonStates, IconButtonStates, IconStates, PlayButtonStates, WindowButtonStates } from "./controls.tsx";
import { DropZoneStates, FileCardStates, NoticeStates, PathFieldStates, TextFieldStates } from "./inputs.tsx";
import { ModelCardStates } from "./models.tsx";
import { DialogStates, PopupStates } from "./overlays.tsx";
import { LaneButtonStates, LaneStates, WaveformStates } from "./player.tsx";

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
  Switch: SwitchStates,
  Slider: SliderStates,
  LabelledSlider: LabelledSliderStates,
  Field: FieldStates,
  Segments: SegmentsStates,
  StemToggle: StemToggleStates,
  Tooltip: TooltipStates,
  ModelCard: ModelCardStates,
  Dialog: DialogStates,
  Popup: PopupStates,
  DropZone: DropZoneStates,
  TextField: TextFieldStates,
  FileCard: FileCardStates,
  PathField: PathFieldStates,
  Notice: NoticeStates,
  Lane: LaneStates,
  LaneButton: LaneButtonStates,
  Waveform: WaveformStates,
} satisfies Record<string, ComponentType>;
