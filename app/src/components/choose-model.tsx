// The "Choose a model" window: pick one, and fetch or delete model files.

import { Button, Dialog, Grid, Stack } from "@ngtongsheng/design-system";
import { useEffect } from "react";
import type { AppState, CatalogModel, SplitSettings } from "../api.ts";
import { Heading } from "../design/heading.tsx";
import { ModelCard } from "../design/model-card.tsx";
import { cardAction, findModel, modelSections, pickModel } from "./model-choice.ts";
import { NoticeLine } from "./notice-line.tsx";
import type { ModelFiles } from "./use-model-files.ts";

interface ChooseModelProps {
  state: AppState;
  models: readonly CatalogModel[];
  files: ModelFiles;
  reloadModels: () => Promise<void>;
  onChange: (split: SplitSettings) => void;
  onClose: () => void;
}

export function ChooseModel({ state, models, files, reloadModels, onChange, onClose }: ChooseModelProps) {
  // A run fetches its model with no download event, so the list is read again when it has.
  const fetching = state.songs.some((song) => song.state === "downloading");
  useEffect(() => {
    if (!fetching) reloadModels();
  }, [fetching, reloadModels]);

  const close = () => {
    files.dismiss();
    onClose();
  };

  const pick = (model: CatalogModel) => {
    const next = pickModel(state.split, model);
    if (next !== state.split) onChange(next);
    close();
  };

  const card = (model: CatalogModel) => {
    const progress = files.downloads.get(model.id);
    const downloading = progress !== undefined;
    const icon = downloading ? undefined : cardAction(model, state);
    return (
      <ModelCard
        key={model.id}
        name={model.name}
        sub={model.subLine}
        selected={findModel(models, state.split.model) === model}
        download={downloading ? { value: progress ?? undefined } : undefined}
        action={
          icon && {
            icon,
            label: `${icon === "download" ? "Download" : "Remove"} ${model.name}`,
            onClick: () => (icon === "download" ? files.download(model.id) : files.remove(model.id)),
          }
        }
        onPick={() => pick(model)}
      />
    );
  };

  const { problem } = files;
  const failed = problem?.id ? findModel(models, problem.id) : undefined;

  return (
    <Dialog
      title="Choose a model"
      hue="yellow"
      size="wide"
      onClose={close}
      // In the head, so that it stays in sight above the list.
      hint={
        problem && <NoticeLine tone="failed" text={failed ? `${failed.name}: ${problem.reason}` : problem.reason} />
      }
      answers={<Button label="Close" tone="white" onClick={close} />}
    >
      {modelSections(models, state.lastModel).map((section) => (
        <Stack key={section.title} gap={8}>
          <Heading level="section">{section.title}</Heading>
          {/* Two cards abreast in the wide dialog. */}
          <Grid min={240} gap={8}>
            {section.models.map(card)}
          </Grid>
        </Stack>
      ))}
    </Dialog>
  );
}
