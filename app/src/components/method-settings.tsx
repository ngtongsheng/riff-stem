// The settings only some methods have. A value that is not set shows the model's default.

import { Block, Segments, SettingRow, Slider, Switch } from "@ngtongsheng/design-system";
import type { CatalogModel, SplitSettings } from "../api.ts";
import { Field } from "../design/field.tsx";
import { Tooltip } from "../design/tooltip.tsx";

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
    // The backend takes a fraction; the slider counts in hundredths.
    const overlap = Math.round((split.overlap ?? defaults.overlap ?? 0) * 100);
    return (
      <Block>
        <Field label="Overlap" hint="Higher: better quality, slower" text={overlap}>
          <Slider label="Overlap" value={overlap} max={99} onChange={(value) => set({ overlap: value / 100 })} />
        </Field>
        <SettingRow label="Denoise" info={<Tooltip text={SLOWER} label="About Denoise" />}>
          <Switch label="Denoise" on={split.denoise} onFlip={() => set({ denoise: !split.denoise })} />
        </SettingRow>
      </Block>
    );
  }

  const window = split.window ?? defaults.window;
  const aggression = split.aggression ?? defaults.aggression ?? 0;
  return (
    <Block>
      <Field label="Window" hint={"320: better, slower\n1024: faster, worse"}>
        <Segments
          label="Window"
          options={WINDOWS}
          value={window ?? WINDOWS[0].id}
          onPick={(value) => set({ window: value })}
        />
      </Field>
      <Field label="Aggression" hint="Higher removes more of the stem, but may take some of the rest" text={aggression}>
        <Slider
          label="Aggression"
          value={aggression}
          min={-100}
          max={100}
          onChange={(value) => set({ aggression: value })}
        />
      </Field>
      <SettingRow label="Test-time augmentation" info={<Tooltip text={SLOWER} label="About Test-time augmentation" />}>
        <Switch label="Test-time augmentation" on={split.tta} onFlip={() => set({ tta: !split.tta })} />
      </SettingRow>
      <SettingRow
        label="Post-process"
        info={<Tooltip text="Removes leftovers in long passages of one stem" label="About Post-process" />}
      >
        <Switch label="Post-process" on={split.postProcess} onFlip={() => set({ postProcess: !split.postProcess })} />
      </SettingRow>
    </Block>
  );
}
