// The "Choose a model" window: pick one, and fetch or delete model files.

import { Fragment, useEffect } from "react";
import type { AppState, CatalogModel, SplitSettings } from "../api.ts";
import { Columns } from "../design/columns.tsx";
import { Dialog } from "../design/dialog.tsx";
import { Heading } from "../design/heading.tsx";
import { ModelCard } from "../design/model-card.tsx";
import { Notice } from "../design/notice.tsx";
import { cardAction, findModel, modelColumns, pickModel } from "./model-choice.ts";
import type { useModelFiles } from "./use-model-files.ts";

interface ChooseModelProps {
  state: AppState;
  models: readonly CatalogModel[];
  files: ReturnType<typeof useModelFiles>;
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
    <Dialog title="Choose a model" tone="yellow" size="wide" onClose={close}>
      {problem && <Notice tone="error">{failed ? `${failed.name}: ${problem.reason}` : problem.reason}</Notice>}
      <Columns>
        {modelColumns(models, state.lastModel).map((sections) => (
          <Fragment key={sections[0]?.title}>
            {sections.map((section) => (
              <Fragment key={section.title}>
                <Heading level="section">{section.title}</Heading>
                {section.models.map(card)}
              </Fragment>
            ))}
          </Fragment>
        ))}
      </Columns>
    </Dialog>
  );
}
