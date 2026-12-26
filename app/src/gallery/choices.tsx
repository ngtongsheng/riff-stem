// The split settings: sliders, choices, stem toggles and their tooltips, at the widths they have on the boards.

import { Block, Card, Segments, Slider, Stack } from "@ngtongsheng/design-system";
import { useState } from "react";
import { Field } from "../design/field.tsx";
import type { LaneTone } from "../design/lane-tone.ts";
import { SliderRow } from "../design/slider-row.tsx";
import { StemToggle } from "../design/stem-toggle.tsx";
import { Tooltip } from "../design/tooltip.tsx";
import { State, States } from "./state.tsx";

const AGGRESSION = "Higher removes more of the stem, but may take some of the rest";
const WINDOW = "320: better, slower\n1024: faster, worse";
const WINDOWS = ([320, 512, 1024] as const).map((id) => ({ id, label: String(id) }));

function LiveSetting({ label, hint, min, start }: { label: string; hint?: string; min?: number; start: number }) {
  const [value, setValue] = useState(start);
  return (
    <Field label={label} hint={hint} text={value}>
      <Slider label={label} min={min} max={100} value={value} onChange={setValue} />
    </Field>
  );
}

function LiveWindow() {
  const [value, setValue] = useState(WINDOWS[0].id as number);
  return <Segments label="Window" options={WINDOWS} value={value} onPick={setValue} />;
}

function LiveStem({ name, tone, start = true }: { name: string; tone: LaneTone; start?: boolean }) {
  const [on, setOn] = useState(start);
  return <StemToggle name={name} tone={tone} on={on} onFlip={() => setOn(!on)} />;
}

export function SliderRowStates() {
  return (
    <States ground="surface">
      <State name="on a coloured card" width={638}>
        <Card hue="blue">
          <LiveRow label="Memory limit" />
        </Card>
      </State>
      <State name="disabled" width={638}>
        <Card hue="blue">
          <LiveRow label="Memory limit, disabled" disabled />
        </Card>
      </State>
    </States>
  );
}

function LiveRow({ label, disabled }: { label: string; disabled?: boolean }) {
  const [value, setValue] = useState(14);
  return (
    <SliderRow
      label={label}
      min={4}
      max={16}
      value={value}
      text={`${value} GB`}
      disabled={disabled}
      onChange={setValue}
    />
  );
}

export function FieldStates() {
  return (
    <States ground="surface">
      <State name="name, tooltip and a choice" width={344}>
        <Block>
          <Field label="Window" hint={WINDOW}>
            <LiveWindow />
          </Field>
        </Block>
      </State>
      <State name="name and value" width={344}>
        <LiveSetting label="Overlap" start={25} />
      </State>
      <State name="tooltip, value and slider" width={344}>
        <Block>
          <LiveSetting label="Aggression" hint={AGGRESSION} min={-100} start={5} />
        </Block>
      </State>
    </States>
  );
}

export function StemToggleStates() {
  return (
    <States ground="surface">
      <State name="both kept" width={344}>
        <Stack direction="row" gap={8}>
          <LiveStem name="Vocals" tone="yellow" />
          <LiveStem name="Backing" tone="green" />
        </Stack>
      </State>
      <State name="both left out" width={344}>
        <Stack direction="row" gap={8}>
          <LiveStem name="Vocals" tone="yellow" start={false} />
          <LiveStem name="Backing" tone="green" start={false} />
        </Stack>
      </State>
    </States>
  );
}

export function TooltipStates() {
  return (
    <States ground="surface">
      <State name="closed: hover or Tab">
        <Stack direction="row" gap={8} align="center">
          Window
          <Tooltip text={WINDOW} label="About Window" />
        </Stack>
      </State>
      <State name="open, two lines" width={240}>
        <Stack direction="row" gap={8} align="center" className="gallery-tooltip-room">
          Window
          <Tooltip text={WINDOW} label="About Window, shown" open />
        </Stack>
      </State>
      <State name="open, wrapping" width={240}>
        <Stack direction="row" gap={8} align="center" className="gallery-tooltip-room">
          Aggression
          <Tooltip text={AGGRESSION} label="About Aggression" open />
        </Stack>
      </State>
    </States>
  );
}
