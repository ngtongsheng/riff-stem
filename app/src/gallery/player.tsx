// The player's lanes and what stands on them, at the board's size.

import { Stack } from "@ngtongsheng/design-system";
import { useState } from "react";
import { LabelledSlider } from "../design/labelled-slider.tsx";
import { Lane } from "../design/lane.tsx";
import { LaneButton } from "../design/lane-button.tsx";
import type { LaneTone } from "../design/lane-tone.ts";
import { WAVEFORM_BARS, Waveform } from "../design/waveform.tsx";
import { drawnPeak } from "../preview/tones.ts";
import { State, States } from "./state.tsx";

const peaks = (seed: number) => Array.from({ length: WAVEFORM_BARS }, (_, at) => drawnPeak(at, seed));

function LiveButton({ letter, name, start = false }: { letter: "M" | "S"; name: string; start?: boolean }) {
  const [on, setOn] = useState(start);
  const label = `${letter === "M" ? "Mute" : "Solo"} ${name}`;
  return <LaneButton letter={letter} label={label} on={on} onFlip={() => setOn(!on)} />;
}

function LiveLane({ name, tone, seed, level }: { name: string; tone: LaneTone; seed: number; level: number }) {
  const [volume, setVolume] = useState(level);
  return (
    <Lane
      name={name}
      tone={tone}
      buttons={
        <>
          <LiveButton letter="M" name={name} />
          <LiveButton letter="S" name={name} />
        </>
      }
      volume={<LabelledSlider label="Volume" max={100} value={volume} onChange={setVolume} />}
    >
      <Waveform peaks={peaks(seed)} played={0.38} />
    </Lane>
  );
}

export function LaneStates() {
  return (
    <Stack gap={8} className="gallery-lanes">
      <LiveLane name="Vocals" tone="yellow" seed={1.3} level={80} />
      <LiveLane name="Backing" tone="green" seed={2.1} level={100} />
    </Stack>
  );
}

export function LaneButtonStates() {
  return (
    <div className="gallery-yellow">
      <States>
        <State name="mute, off">
          <LiveButton letter="M" name="Vocals" />
        </State>
        <State name="solo, off">
          <LiveButton letter="S" name="Vocals" />
        </State>
        <State name="mute, on">
          <LiveButton letter="M" name="Backing" start />
        </State>
        <State name="solo, on">
          <LiveButton letter="S" name="Backing" start />
        </State>
      </States>
    </div>
  );
}

export function WaveformStates() {
  return (
    <div className="gallery-yellow">
      <States>
        <State name="not played" width={534}>
          <Waveform peaks={peaks(1.3)} played={0} />
        </State>
        <State name="part way" width={534}>
          <Waveform peaks={peaks(1.3)} played={0.38} />
        </State>
        <State name="played" width={534}>
          <Waveform peaks={peaks(1.3)} played={1} />
        </State>
        <State name="faded" width={534}>
          <Waveform peaks={peaks(2.1)} played={0.38} faded />
        </State>
        <State name="no peaks yet" width={534}>
          <Waveform peaks={[]} played={0} />
        </State>
      </States>
    </div>
  );
}
