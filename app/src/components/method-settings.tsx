// The settings only some methods have. A value that is not set shows the model's default.

import { Segments, Switch } from "@ngtongsheng/design-system";
import type { CatalogModel, SplitSettings } from "../api.ts";
import { Card } from "../design/card.tsx";
import { Field } from "../design/field.tsx";
import { LabelledSlider } from "../design/labelled-slider.tsx";
import { SettingRow } from "../design/setting-row.tsx";

const WINDOWS = ([320, 512, 1024] as const).map((id) => ({ id, label: String(id) }));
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
          label="Overlap"
          hint="Higher: better quality, slower"
          // The backend takes a fraction; the slider counts in hundredths.
          value={Math.round((split.overlap ?? defaults.overlap ?? 0) * 100)}
          max={99}
          onChange={(value) => set({ overlap: value / 100 })}
        />
        <SettingRow label="Denoise" hint={SLOWER}>
          <Switch label="Denoise" on={split.denoise} onFlip={() => set({ denoise: !split.denoise })} />
        </SettingRow>
      </Card>
    );
  }

  const window = split.window ?? defaults.window;
  return (
    <Card tone="group">
      <Field label="Window" hint={"320: better, slower\n1024: faster, worse"}>
        <Segments
          label="Window"
          options={WINDOWS}
          value={window ?? WINDOWS[0].id}
          onPick={(value) => set({ window: value })}
        />
      </Field>
      <LabelledSlider
        label="Aggression"
        hint="Higher removes more of the stem, but may take some of the rest"
        value={split.aggression ?? defaults.aggression ?? 0}
        min={-100}
        max={100}
        onChange={(value) => set({ aggression: value })}
      />
      <SettingRow label="Test-time augmentation" hint={SLOWER}>
        <Switch label="Test-time augmentation" on={split.tta} onFlip={() => set({ tta: !split.tta })} />
      </SettingRow>
      <SettingRow label="Post-process" hint="Removes leftovers in long passages of one stem">
        <Switch label="Post-process" on={split.postProcess} onFlip={() => set({ postProcess: !split.postProcess })} />
      </SettingRow>
    </Card>
  );
}
