// What the Settings screen is made of: the memory blocks, the size tiles and its two cards at the board's size.

import { useState } from "react";
import { Button } from "../design/button.tsx";
import { Card } from "../design/card.tsx";
import { Heading } from "../design/heading.tsx";
import { LabelledSlider } from "../design/labelled-slider.tsx";
import { MemoryBlocks } from "../design/memory-blocks.tsx";
import { PathField } from "../design/path-field.tsx";
import { Segments } from "../design/segments.tsx";
import { SizeTiles } from "../design/size-tiles.tsx";
import type { SizeTileSet } from "../design/tile-ranks.ts";
import { State, States } from "./state.tsx";

const press = () => {};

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
            <Card tone="blue">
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
            <Card tone="coral">
              <SizeTiles tiles={tiles} />
            </Card>
          </div>
        </State>
      ))}
    </States>
  );
}

function GpuCard() {
  const [device, setDevice] = useState("Auto");
  const [precision, setPrecision] = useState("Auto");
  const [limit, setLimit] = useState(14);
  return (
    <Card tone="blue">
      <Heading level="figure" caption="CUDA 13.5 · driver 621.40">
        RTX 5060 Ti
      </Heading>
      <div className="gallery-pair">
        <div className="gallery-section">
          <Heading level="section">Run on</Heading>
          <Segments label="Run on" options={["Auto", "CUDA", "CPU"]} value={device} onPick={setDevice} />
        </div>
        <div className="gallery-section">
          <Heading level="section">Precision</Heading>
          <Segments label="Precision" options={["Auto", "fp16", "fp32"]} value={precision} onPick={setPrecision} />
        </div>
      </div>
      <MemoryBlocks totalGb={16} inUseGb={3} limitGb={limit} />
      <LabelledSlider
        row
        name="Memory limit"
        min={4}
        max={16}
        value={limit}
        valueText={`${limit} GB`}
        onChange={setLimit}
      />
    </Card>
  );
}

function DiskCard() {
  return (
    <Card tone="coral">
      <Heading level="figure" caption="on disk">
        3.1 GB
      </Heading>
      <SizeTiles tiles={DRAWN} />
      <Heading level="section">Models folder</Heading>
      <PathField tone="white" action="Change" text={"AppData\\Local\\Stem"} onBrowse={press} />
      <div className="gallery-pair">
        <Button tone="white">Open folder</Button>
        <Button tone="danger">Clear cache</Button>
      </div>
    </Card>
  );
}

export function SettingsCards() {
  return (
    <States title="Settings, at the board's size">
      <State name="blue" width={686}>
        <div className="gallery-settings">
          <GpuCard />
        </div>
      </State>
      <State name="coral" width={454}>
        <div className="gallery-settings">
          <DiskCard />
        </div>
      </State>
    </States>
  );
}
