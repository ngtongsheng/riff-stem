// The gallery section of every part, under the name `design/` exports it with. A test fails for a part left out.

import type { ComponentType } from "react";
import { CaptionStates, CardScrollStates, DownloadBarStates, EmptyAreaStates, SongRowStates } from "./boxes.tsx";
import { FieldStates, SettingRowStates, SliderRowStates, StemToggleStates, TooltipStates } from "./choices.tsx";
import { FileCardStates, PathFieldStates } from "./inputs.tsx";
import { ModelCardStates } from "./models.tsx";
import { LaneButtonStates, LaneStates, WaveformStates } from "./player.tsx";
import { MemoryBlocksStates, SizeTilesStates } from "./settings.tsx";

export const PARTS = {
  CardScroll: CardScrollStates,
  Caption: CaptionStates,
  DownloadBar: DownloadBarStates,
  SongRow: SongRowStates,
  EmptyArea: EmptyAreaStates,
  SettingRow: SettingRowStates,
  SliderRow: SliderRowStates,
  Field: FieldStates,
  StemToggle: StemToggleStates,
  Tooltip: TooltipStates,
  ModelCard: ModelCardStates,
  FileCard: FileCardStates,
  PathField: PathFieldStates,
  Lane: LaneStates,
  LaneButton: LaneButtonStates,
  Waveform: WaveformStates,
  MemoryBlocks: MemoryBlocksStates,
  SizeTiles: SizeTilesStates,
} satisfies Record<string, ComponentType>;
