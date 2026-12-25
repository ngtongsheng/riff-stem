// The graphics card: its facts, what songs run on, and how much of its memory Stem may take.

import { Card, Segments, Stack } from "@ngtongsheng/design-system";
import { useEffect, useState } from "react";
import { type GpuInfo, gpuInfo, type SplitSettings } from "../api.ts";
import { Figure } from "../design/figure.tsx";
import { Heading } from "../design/heading.tsx";
import { LabelledSlider } from "../design/labelled-slider.tsx";
import { MemoryBlocks } from "../design/memory-blocks.tsx";
import { Paragraph } from "../design/paragraph.tsx";
import { limitRange, savedLimit, shownLimit } from "./settings-text.ts";
import type { Run } from "./use-backend.ts";

const DEVICES = [
  { id: "auto", label: "Auto" },
  { id: "cuda", label: "CUDA" },
  { id: "cpu", label: "CPU" },
] as const;
const PRECISIONS = [
  { id: "auto", label: "Auto" },
  { id: "fp16", label: "fp16" },
  { id: "fp32", label: "fp32" },
] as const;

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
    <div className="app-cell settings-gpu">
      <Card hue="blue">
        {gpu && (
          <Stack gap={16} className="app-fill settings-content">
            {gpu.state === "usable" ? (
              <Figure text={gpu.name} hint={`CUDA ${gpu.cuda} · driver ${gpu.driver}`} />
            ) : (
              <>
                <Figure text="No usable GPU" />
                <Paragraph>{gpu.reason}</Paragraph>
              </>
            )}
            <Stack direction="row" gap={16}>
              <Stack gap={8} className="settings-choice">
                <Heading level="section">Run on</Heading>
                <Segments
                  label="Run on"
                  options={DEVICES}
                  value={split.device}
                  unavailable={gpu.state === "usable" ? undefined : ["cuda"]}
                  onPick={(device) => onChange({ ...split, device })}
                />
              </Stack>
              <Stack gap={8} className="settings-choice">
                <Heading level="section">Precision</Heading>
                <Segments
                  label="Precision"
                  options={PRECISIONS}
                  value={split.precision}
                  onPick={(precision) => onChange({ ...split, precision })}
                />
              </Stack>
            </Stack>
            {gpu.state === "usable" && (
              <MemoryLimit totalMib={gpu.totalMib} usedMib={gpu.usedMib} split={split} onChange={onChange} />
            )}
          </Stack>
        )}
      </Card>
    </div>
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
        label="Memory limit"
        min={min}
        max={max}
        value={limit}
        text={`${limit} GB`}
        onChange={(picked) => onChange({ ...split, maxMemoryGb: savedLimit(picked, max) })}
      />
    </>
  );
}
