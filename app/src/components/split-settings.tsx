// The right card: the model, what to keep, its settings, and the button that starts or stops the run.

import { type AppState, type CatalogModel, cancelAll, type SplitSettings, split } from "../api.ts";
import { Button } from "../design/button.tsx";
import { Card } from "../design/card.tsx";
import { Heading } from "../design/heading.tsx";
import type { LaneTone } from "../design/lane-tone.ts";
import { ModelCard } from "../design/model-card.tsx";
import { ScrollArea } from "../design/scroll-area.tsx";
import { StemToggle } from "../design/stem-toggle.tsx";
import { Switch } from "../design/switch.tsx";
import { MethodSettings } from "./method-settings.tsx";
import { splitLabel, toSplit } from "./queue-text.ts";
import { isKept, toggleStem } from "./stem-choice.ts";
import "./split-settings.css";

const TONES: readonly LaneTone[] = ["yellow", "green"];
const METHOD_NAMES = { "mdx-net": "MDX-Net", vr: "VR" } as const;

interface SplitSettingsCardProps {
  state: AppState;
  models: readonly CatalogModel[];
  onChange: (split: SplitSettings) => void;
  run: (command: Promise<unknown>) => void;
}

export function SplitSettingsCard({ state, models, onChange, run }: SplitSettingsCardProps) {
  const settings = state.split;
  const model = models.find((each) => each.id === settings.model || each.preset === settings.model);
  const names = model?.stems.map((stem) => stem.name) ?? [];
  const count = toSplit(state.songs);

  return (
    <Card tone="surface">
      <ScrollArea gap="wide">
        {model && (
          <>
            <div className="split-section">
              <Heading level="section">Model</Heading>
              {/* Opens "Choose a model", which is not built yet. */}
              <ModelCard name={model.name} sub={model.subLine} selected opens onPick={() => {}} />
            </div>
            <div className="split-section">
              <Heading level="section">Keep stems</Heading>
              <div className="split-stems">
                {model.stems.map((stem, index) => (
                  <StemToggle
                    key={stem.name}
                    name={stem.label}
                    tone={TONES[index % TONES.length]}
                    on={isKept(settings.stems, stem.name)}
                    onFlip={() => onChange({ ...settings, stems: toggleStem(names, settings.stems, stem.name) })}
                  />
                ))}
              </div>
            </div>
          </>
        )}
        <div className="split-section">
          <Heading level="section">Options</Heading>
          <Card tone="group">
            <Switch
              name="Keep original levels"
              on={settings.noNormalize}
              onFlip={() => onChange({ ...settings, noNormalize: !settings.noNormalize })}
            />
            <Switch
              name="30 s sample only"
              on={settings.sample}
              onFlip={() => onChange({ ...settings, sample: !settings.sample })}
            />
          </Card>
        </div>
        {model?.method && (
          <div className="split-section">
            <Heading level="section">{`${METHOD_NAMES[model.method]} settings`}</Heading>
            <MethodSettings method={model.method} defaults={model.defaults} split={settings} onChange={onChange} />
          </div>
        )}
      </ScrollArea>
      {state.running ? (
        <Button tone="quiet" onClick={() => run(cancelAll())}>
          Cancel all
        </Button>
      ) : (
        <Button tone="black" disabled={count === 0} onClick={() => run(split())}>
          {splitLabel(count)}
        </Button>
      )}
    </Card>
  );
}
