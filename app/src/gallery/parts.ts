// The gallery section of every part, under the name `design/` exports it with. A test fails for a part left out.

import type { ComponentType } from "react";
import {
  CaptionStates,
  CardStates,
  ColumnsStates,
  DownloadBarStates,
  EmptyAreaStates,
  FigureStates,
  HeadingStates,
  ParagraphStates,
  ScrollAreaStates,
  SongRowStates,
} from "./boxes.tsx";
import { FieldStates, LabelledSliderStates, SettingRowStates, StemToggleStates, TooltipStates } from "./choices.tsx";
import { DropZoneStates, FileCardStates, PathFieldStates } from "./inputs.tsx";
import { ModelCardStates } from "./models.tsx";
import { DialogStates, PopupStates } from "./overlays.tsx";
import { LaneButtonStates, LaneStates, WaveformStates } from "./player.tsx";
import { MemoryBlocksStates, SizeTilesStates } from "./settings.tsx";

export const PARTS = {
  Card: CardStates,
  ScrollArea: ScrollAreaStates,
  Columns: ColumnsStates,
  Heading: HeadingStates,
  Figure: FigureStates,
  Caption: CaptionStates,
  DownloadBar: DownloadBarStates,
  SongRow: SongRowStates,
  EmptyArea: EmptyAreaStates,
  Paragraph: ParagraphStates,
  SettingRow: SettingRowStates,
  LabelledSlider: LabelledSliderStates,
  Field: FieldStates,
  StemToggle: StemToggleStates,
  Tooltip: TooltipStates,
  ModelCard: ModelCardStates,
  Dialog: DialogStates,
  Popup: PopupStates,
  DropZone: DropZoneStates,
  FileCard: FileCardStates,
  PathField: PathFieldStates,
  Lane: LaneStates,
  LaneButton: LaneButtonStates,
  Waveform: WaveformStates,
  MemoryBlocks: MemoryBlocksStates,
  SizeTiles: SizeTilesStates,
} satisfies Record<string, ComponentType>;
