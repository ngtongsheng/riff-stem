// The gallery section of every part, under the name `design/` exports it with. A test fails for a part left out.

import type { ComponentType } from "react";
import {
  BadgeStates,
  CaptionStates,
  CardStates,
  ColumnsStates,
  EmptyAreaStates,
  FigureStates,
  HeadingStates,
  ParagraphStates,
  ProgressBarStates,
  ScrollAreaStates,
  SongRowStates,
} from "./boxes.tsx";
import {
  FieldStates,
  LabelledSliderStates,
  SegmentsStates,
  SliderStates,
  StemToggleStates,
  SwitchStates,
  TooltipStates,
} from "./choices.tsx";
import { ButtonStates, IconButtonStates, IconStates, PlayButtonStates, WordmarkStates } from "./controls.tsx";
import { DropZoneStates, FileCardStates, NoticeStates, PathFieldStates, TextFieldStates } from "./inputs.tsx";
import { ModelCardStates } from "./models.tsx";
import { DialogStates, PopupStates } from "./overlays.tsx";
import { LaneButtonStates, LaneStates, WaveformStates } from "./player.tsx";
import { MemoryBlocksStates, SizeTilesStates } from "./settings.tsx";

export const PARTS = {
  Icon: IconStates,
  Wordmark: WordmarkStates,
  Button: ButtonStates,
  IconButton: IconButtonStates,
  Card: CardStates,
  ScrollArea: ScrollAreaStates,
  Columns: ColumnsStates,
  Heading: HeadingStates,
  Figure: FigureStates,
  Caption: CaptionStates,
  Badge: BadgeStates,
  ProgressBar: ProgressBarStates,
  PlayButton: PlayButtonStates,
  SongRow: SongRowStates,
  EmptyArea: EmptyAreaStates,
  Paragraph: ParagraphStates,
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
  MemoryBlocks: MemoryBlocksStates,
  SizeTiles: SizeTilesStates,
} satisfies Record<string, ComponentType>;
