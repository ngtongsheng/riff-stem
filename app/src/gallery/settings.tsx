// What only the Settings screen has: the memory blocks and the size tiles.

import { Card } from "@ngtongsheng/design-system";
import { MemoryBlocks } from "../design/memory-blocks.tsx";
import { SizeTiles } from "../design/size-tiles.tsx";
import type { SizeTileSet } from "../design/tile-ranks.ts";
import { State, States } from "./state.tsx";

const MEMORY = [
  { name: "no use", totalGb: 16, inUseGb: 0, limitGb: null },
  { name: "3 of 16 in use, limit 14", totalGb: 16, inUseGb: 3, limitGb: 14 },
  { name: "full", totalGb: 16, inUseGb: 16, limitGb: null },
  { name: "limit below use", totalGb: 16, inUseGb: 10, limitGb: 6 },
  { name: "8 GB card", totalGb: 8, inUseGb: 1, limitGb: 7 },
  { name: "24 GB card", totalGb: 24, inUseGb: 3, limitGb: 20 },
  { name: "48 GB card, 2 GB a block", totalGb: 48, inUseGb: 5, limitGb: 40 },
] as const;

const DRAWN: SizeTileSet = [
  { name: "Models", text: "0.6 GB", size: 0.6 },
  { name: "GPU runtime", text: "1.6 GB", size: 1.6 },
  { name: "Converter", text: "0.9 GB", size: 0.9 },
];

const TILES: readonly { name: string; tiles: SizeTileSet }[] = [
  { name: "as drawn", tiles: DRAWN },
  {
    name: "one huge",
    tiles: [
      { name: "Models", text: "212.4 GB", size: 212.4 },
      { name: "GPU runtime", text: "1.6 GB", size: 1.6 },
      { name: "Converter", text: "0 GB", size: 0 },
    ],
  },
  {
    name: "all zero",
    tiles: [
      { name: "Models", text: "0 GB", size: 0 },
      { name: "GPU runtime", text: "0 GB", size: 0 },
      { name: "Converter", text: "0 GB", size: 0 },
    ],
  },
];

export function MemoryBlocksStates() {
  return (
    <States>
      {MEMORY.map(({ name, ...memory }) => (
        <State key={name} name={name} width={480}>
          <div className="gallery-memory">
            <Card hue="blue">
              <MemoryBlocks {...memory} />
            </Card>
          </div>
        </State>
      ))}
    </States>
  );
}

export function SizeTilesStates() {
  return (
    <States>
      {TILES.map(({ name, tiles }) => (
        <State key={name} name={name} width={360}>
          <div className="gallery-tiles">
            <Card hue="coral">
              <SizeTiles tiles={tiles} />
            </Card>
          </div>
        </State>
      ))}
    </States>
  );
}
