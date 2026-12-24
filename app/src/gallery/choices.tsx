// The split settings: switches, sliders, choices, stem toggles and their tooltips, at the widths they have on the boards.

import { useState } from "react";
import { Card } from "../design/card.tsx";
import { Field } from "../design/field.tsx";
import { LabelledSlider } from "../design/labelled-slider.tsx";
import type { LaneTone } from "../design/lane-tone.ts";
import { Segments } from "../design/segments.tsx";
import { Slider } from "../design/slider.tsx";
import { StemToggle } from "../design/stem-toggle.tsx";
import { Switch } from "../design/switch.tsx";
import { Tooltip } from "../design/tooltip.tsx";
import { State, States } from "./state.tsx";

const AGGRESSION = "Higher removes more of the stem, but may take some of the rest";
const WINDOW = "320: better, slower\n1024: faster, worse";
const WINDOWS = [320, 512, 1024] as const;

function LiveSwitch({ name, tooltip, start = false }: { name: string; tooltip?: string; start?: boolean }) {
  const [on, setOn] = useState(start);
  return <Switch name={name} tooltip={tooltip} on={on} onFlip={() => setOn(!on)} />;
}

function LiveSlider({ label, start, disabled }: { label: string; start: number; disabled?: boolean }) {
  const [value, setValue] = useState(start);
  return <Slider label={label} value={value} max={100} disabled={disabled} onChange={setValue} />;
}

function LiveSetting({ name, tooltip, min, start }: { name: string; tooltip?: string; min?: number; start: number }) {
  const [value, setValue] = useState(start);
  return <LabelledSlider name={name} tooltip={tooltip} min={min} max={100} value={value} onChange={setValue} />;
}

function LiveSegments<T extends string | number>({ label, options }: { label: string; options: readonly T[] }) {
  const [value, setValue] = useState(options[0]);
  return <Segments label={label} options={options} value={value} onPick={setValue} />;
}

function LiveStem({ name, tone, start = true }: { name: string; tone: LaneTone; start?: boolean }) {
  const [on, setOn] = useState(start);
  return <StemToggle name={name} tone={tone} on={on} onFlip={() => setOn(!on)} />;
}

export function SwitchStates() {
  return (
    <States ground="surface">
      <State name="on and off, in a group" width={344}>
        <Card tone="group">
          <LiveSwitch name="Keep original levels" start />
          <LiveSwitch name="30 s sample only" />
        </Card>
      </State>
      <State name="with a tooltip" width={344}>
        <Card tone="group">
          <LiveSwitch name="Test-time augmentation" tooltip="Better quality, twice as slow" />
          <LiveSwitch name="Post-process" tooltip="Removes leftovers in long passages of one stem" />
        </Card>
      </State>
    </States>
  );
}

export function SliderStates() {
  return (
    <States ground="surface">
      <State name="empty" width={320}>
        <LiveSlider label="Empty" start={0} />
      </State>
      <State name="part way" width={320}>
        <LiveSlider label="Part way" start={38} />
      </State>
      <State name="full" width={320}>
        <LiveSlider label="Full" start={100} />
      </State>
      <State name="disabled" width={320}>
        <LiveSlider label="Disabled" start={38} disabled />
      </State>
    </States>
  );
}

export function LabelledSliderStates() {
  return (
    <States ground="surface">
      <State name="on one row, on a coloured card" width={638}>
        <Card tone="blue">
          <LiveRow name="Memory limit" />
        </Card>
      </State>
      <State name="on one row, disabled" width={638}>
        <Card tone="blue">
          <LiveRow name="Memory limit, disabled" disabled />
        </Card>
      </State>
      <State name="with a tooltip, in a group" width={344}>
        <Card tone="group">
          <LiveSetting name="Aggression" tooltip={AGGRESSION} min={-100} start={5} />
        </Card>
      </State>
      <State name="lane volume" width={170}>
        <LiveSetting name="Volume" start={80} />
      </State>
    </States>
  );
}

function LiveRow({ name, disabled }: { name: string; disabled?: boolean }) {
  const [value, setValue] = useState(14);
  return (
    <LabelledSlider
      row
      name={name}
      min={4}
      max={16}
      value={value}
      valueText={`${value} GB`}
      disabled={disabled}
      onChange={setValue}
    />
  );
}

export function FieldStates() {
  return (
    <States ground="surface">
      <State name="name, tooltip and a choice" width={344}>
        <Card tone="group">
          <Field name="Window" tooltip={WINDOW}>
            <LiveSegments label="Window" options={WINDOWS} />
          </Field>
        </Card>
      </State>
      <State name="name and value" width={344}>
        <Field name="Overlap" value={25}>
          <LiveSlider label="Overlap" start={25} />
        </Field>
      </State>
    </States>
  );
}

export function SegmentsStates() {
  return (
    <States ground="surface">
      <State name="on a group of rows" width={344}>
        <Card tone="group">
          <Field name="Window">
            <LiveSegments label="Window" options={WINDOWS} />
          </Field>
        </Card>
      </State>
      <State name="two, on white" width={344}>
        <LiveSegments label="Save" options={["Separate stems", "One mixed file"]} />
      </State>
      <State name="four, the last picked" width={344}>
        <Segments
          label="Format"
          options={["wav", "flac", "mp3", "m4a"]}
          text={(format) => format.toUpperCase()}
          value="m4a"
          onPick={() => {}}
        />
      </State>
      <State name="one that cannot be picked" width={344}>
        <Segments
          label="Run on, no CUDA"
          options={["Auto", "CUDA", "CPU"]}
          value="Auto"
          unavailable={["CUDA"]}
          onPick={() => {}}
        />
      </State>
      <State name="the picked one cannot be picked" width={344}>
        <Segments
          label="Run on, CUDA gone"
          options={["Auto", "CUDA", "CPU"]}
          value="CUDA"
          unavailable={["CUDA"]}
          onPick={() => {}}
        />
      </State>
    </States>
  );
}

export function StemToggleStates() {
  return (
    <States ground="surface">
      <State name="both kept" width={344}>
        <div className="gallery-row">
          <LiveStem name="Vocals" tone="yellow" />
          <LiveStem name="Backing" tone="green" />
        </div>
      </State>
      <State name="both left out" width={344}>
        <div className="gallery-row">
          <LiveStem name="Vocals" tone="yellow" start={false} />
          <LiveStem name="Backing" tone="green" start={false} />
        </div>
      </State>
    </States>
  );
}

export function TooltipStates() {
  return (
    <States ground="surface">
      <State name="closed: hover or Tab">
        <span>
          Window
          <Tooltip text={WINDOW} label="About Window" />
        </span>
      </State>
      <State name="open, two lines" width={240}>
        <div className="gallery-tooltip-room">
          Window
          <Tooltip text={WINDOW} label="About Window, shown" open />
        </div>
      </State>
      <State name="open, wrapping" width={240}>
        <div className="gallery-tooltip-room">
          Aggression
          <Tooltip text={AGGRESSION} label="About Aggression" open />
        </div>
      </State>
    </States>
  );
}
