// The settings only some methods have. A value that is not set shows the model's default.

import type { CatalogModel, SplitSettings } from "../api.ts";
import { Card } from "../design/card.tsx";
import { Field } from "../design/field.tsx";
import { LabelledSlider } from "../design/labelled-slider.tsx";
import { Segments } from "../design/segments.tsx";
import { Switch } from "../design/switch.tsx";

const WINDOWS = [320, 512, 1024] as const;
const SLOWER = "Better quality, twice as slow";

interface MethodSettingsProps {
  method: NonNullable<CatalogModel["method"]>;
  defaults: CatalogModel["defaults"];
  split: SplitSettings;
  onChange: (split: SplitSettings) => void;
}

export function MethodSettings({ method, defaults, split, onChange }: MethodSettingsProps) {
  const set = (change: Partial<SplitSettings>) => onChange({ ...split, ...change });

  if (method === "mdx-net") {
    return (
      <Card tone="group">
        <LabelledSlider
          name="Overlap"
          tooltip="Higher: better quality, slower"
          // The backend takes a fraction; the slider counts in hundredths.
          value={Math.round((split.overlap ?? defaults.overlap ?? 0) * 100)}
          max={99}
          onChange={(value) => set({ overlap: value / 100 })}
        />
        <Switch name="Denoise" tooltip={SLOWER} on={split.denoise} onFlip={() => set({ denoise: !split.denoise })} />
      </Card>
    );
  }

  const window = split.window ?? defaults.window;
  return (
    <Card tone="group">
      <Field name="Window" tooltip={"320: better, slower\n1024: faster, worse"}>
        <Segments
          label="Window"
          options={WINDOWS}
          value={window ?? WINDOWS[0]}
          onPick={(value) => set({ window: value })}
        />
      </Field>
      <LabelledSlider
        name="Aggression"
        tooltip="Higher removes more of the stem, but may take some of the rest"
        value={split.aggression ?? defaults.aggression ?? 0}
        min={-100}
        max={100}
        onChange={(value) => set({ aggression: value })}
      />
      <Switch name="Test-time augmentation" tooltip={SLOWER} on={split.tta} onFlip={() => set({ tta: !split.tta })} />
      <Switch
        name="Post-process"
        tooltip="Removes leftovers in long passages of one stem"
        on={split.postProcess}
        onFlip={() => set({ postProcess: !split.postProcess })}
      />
    </Card>
  );
}
