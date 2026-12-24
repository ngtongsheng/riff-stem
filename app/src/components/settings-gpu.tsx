// The graphics card: its facts, what songs run on, and how much of its memory Stem may take.

import { useEffect, useState } from "react";
import { type GpuInfo, gpuInfo, type SplitSettings } from "../api.ts";
import { Card } from "../design/card.tsx";
import { Heading } from "../design/heading.tsx";
import { LabelledSlider } from "../design/labelled-slider.tsx";
import { MemoryBlocks } from "../design/memory-blocks.tsx";
import { Paragraph } from "../design/paragraph.tsx";
import { Segments } from "../design/segments.tsx";
import { limitRange, savedLimit, shownLimit } from "./settings-text.ts";
import type { Run } from "./use-backend.ts";

const DEVICES = ["auto", "cuda", "cpu"] as const;
const DEVICE_TEXTS = { auto: "Auto", cuda: "CUDA", coreml: "CoreML", cpu: "CPU" } as const;
const PRECISIONS = ["auto", "fp16", "fp32"] as const;
const PRECISION_TEXTS = { auto: "Auto", fp16: "fp16", fp32: "fp32" } as const;

interface GpuCardProps {
  split: SplitSettings;
  onChange: (split: SplitSettings) => void;
  run: Run;
}

export function GpuCard({ split, onChange, run }: GpuCardProps) {
  const [gpu, setGpu] = useState<GpuInfo>();
  useEffect(() => {
    run(gpuInfo().then(setGpu));
  }, [run]);

  return (
    <Card tone="blue" className="settings-gpu">
      {gpu && (
        <>
          {gpu.state === "usable" ? (
            <Heading level="figure" caption={`CUDA ${gpu.cuda} · driver ${gpu.driver}`}>
              {gpu.name}
            </Heading>
          ) : (
            <>
              <Heading level="figure">No usable GPU</Heading>
              <Paragraph>{gpu.reason}</Paragraph>
            </>
          )}
          <div className="settings-pair">
            <div className="settings-choice">
              <Heading level="section">Run on</Heading>
              <Segments
                label="Run on"
                options={DEVICES}
                text={(device) => DEVICE_TEXTS[device]}
                value={split.device}
                unavailable={gpu.state === "usable" ? undefined : ["cuda"]}
                onPick={(device) => onChange({ ...split, device })}
              />
            </div>
            <div className="settings-choice">
              <Heading level="section">Precision</Heading>
              <Segments
                label="Precision"
                options={PRECISIONS}
                text={(precision) => PRECISION_TEXTS[precision]}
                value={split.precision}
                onPick={(precision) => onChange({ ...split, precision })}
              />
            </div>
          </div>
          {gpu.state === "usable" && (
            <MemoryLimit totalMib={gpu.totalMib} usedMib={gpu.usedMib} split={split} onChange={onChange} />
          )}
        </>
      )}
    </Card>
  );
}

type MemoryLimitProps = Omit<GpuCardProps, "run"> & { totalMib: number; usedMib: number };

function MemoryLimit({ totalMib, usedMib, split, onChange }: MemoryLimitProps) {
  const { min, max } = limitRange(totalMib);
  const limit = shownLimit(split.maxMemoryGb, max);
  return (
    <>
      <MemoryBlocks totalGb={totalMib / 1024} inUseGb={usedMib / 1024} limitGb={savedLimit(limit, max)} />
      <LabelledSlider
        row
        name="Memory limit"
        min={min}
        max={max}
        value={limit}
        valueText={`${limit} GB`}
        onChange={(picked) => onChange({ ...split, maxMemoryGb: savedLimit(picked, max) })}
      />
    </>
  );
}
