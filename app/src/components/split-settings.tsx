// The right card: the model, what to keep, its settings, and the button that starts or stops the run.

import { Block, Button, Card, Heading, Stack, Switch } from "@ngtongsheng/design-system";
import { type AppState, type CatalogModel, cancelAll, type SplitSettings, split } from "../api.ts";
import { CardScroll } from "../design/card-scroll.tsx";
import { laneTone } from "../design/lane-tone.ts";
import { ModelCard } from "../design/model-card.tsx";
import { SettingRow } from "../design/setting-row.tsx";
import { StemToggle } from "../design/stem-toggle.tsx";
import { MethodSettings } from "./method-settings.tsx";
import { findModel } from "./model-choice.ts";
import { splitLabel, toSplit } from "./queue-text.ts";
import { isKept, toggleStem } from "./stem-choice.ts";
import type { Run } from "./use-backend.ts";

const METHOD_NAMES = { "mdx-net": "MDX-Net", vr: "VR" } as const;

interface SplitSettingsCardProps {
  state: AppState;
  models: readonly CatalogModel[];
  onChange: (split: SplitSettings) => void;
  onChooseModel: () => void;
  run: Run;
}

export function SplitSettingsCard({ state, models, onChange, onChooseModel, run }: SplitSettingsCardProps) {
  const settings = state.split;
  const model = findModel(models, settings.model);
  const names = model?.stems.map((stem) => stem.name) ?? [];
  const count = toSplit(state.songs);

  return (
    <Card gap={16}>
      <CardScroll>
        <Stack gap={16}>
          {model && (
            <>
              <Stack gap={8}>
                <Heading level={3} size="body">
                  Model
                </Heading>
                <ModelCard name={model.name} sub={model.subLine} selected opens onPick={onChooseModel} />
              </Stack>
              <Stack gap={8}>
                <Heading level={3} size="body">
                  Keep stems
                </Heading>
                <Stack direction="row" gap={8}>
                  {model.stems.map((stem, index) => (
                    <StemToggle
                      key={stem.name}
                      name={stem.label}
                      tone={laneTone(index)}
                      on={isKept(settings.stems, stem.name)}
                      onFlip={() => onChange({ ...settings, stems: toggleStem(names, settings.stems, stem.name) })}
                    />
                  ))}
                </Stack>
              </Stack>
            </>
          )}
          <Stack gap={8}>
            <Heading level={3} size="body">
              Options
            </Heading>
            <Block>
              <SettingRow label="Keep original levels">
                <Switch
                  label="Keep original levels"
                  on={settings.noNormalize}
                  onFlip={() => onChange({ ...settings, noNormalize: !settings.noNormalize })}
                />
              </SettingRow>
              <SettingRow label="30 s sample only">
                <Switch
                  label="30 s sample only"
                  on={settings.sample}
                  onFlip={() => onChange({ ...settings, sample: !settings.sample })}
                />
              </SettingRow>
            </Block>
          </Stack>
          {model?.method && (
            <Stack gap={8}>
              <Heading level={3} size="body">{`${METHOD_NAMES[model.method]} settings`}</Heading>
              <MethodSettings method={model.method} defaults={model.defaults} split={settings} onChange={onChange} />
            </Stack>
          )}
        </Stack>
      </CardScroll>
      {state.running ? (
        <Button label="Cancel all" tone="quiet" wide onClick={() => run(cancelAll())} />
      ) : (
        <Button label={splitLabel(count)} wide disabled={count === 0} onClick={() => run(split())} />
      )}
    </Card>
  );
}
