// What "Choose a model" lists, what a card offers and what a pick changes.

import type { AppState, CatalogModel, SplitSettings } from "../api.ts";

/** `choice` is what `split.model` and `lastModel` hold: a preset or an id. */
const isChoice = (model: CatalogModel, choice: string) => model.id === choice || model.preset === choice;

export const findModel = (models: readonly CatalogModel[], choice: string) =>
  models.find((model) => isChoice(model, choice));

export interface ModelSection {
  title: "Last used" | CatalogModel["group"];
  models: CatalogModel[];
}

/** The sections of the three columns. The model of the last run is listed only under "Last used". */
export function modelColumns(models: readonly CatalogModel[], lastModel: string): ModelSection[][] {
  // A model the catalog no longer has counts as none used yet.
  const last = findModel(models, lastModel) ?? findModel(models, "best");
  const section = (group: CatalogModel["group"]): ModelSection => ({
    title: group,
    models: models.filter((model) => model.group === group && model !== last),
  });
  const columns: ModelSection[][] = [
    [{ title: "Last used", models: last ? [last] : [] }, section("Presets")],
    [section("MDX-Net")],
    [section("VR")],
  ];
  return columns.map((sections) => sections.filter((each) => each.models.length > 0));
}

/** The button of a card that is not downloading. A selected model, or one a run uses, stays on disk. */
export function cardAction(
  model: CatalogModel,
  { split, running, lastModel }: Pick<AppState, "split" | "running" | "lastModel">,
): "download" | "trash" | undefined {
  if (!model.onDisk) return "download";
  // While a run is on, `lastModel` is its model.
  if (isChoice(model, split.model) || (running && isChoice(model, lastModel))) return undefined;
  return "trash";
}

/** The settings with `model` chosen. Another model starts from its own defaults, as the backend rejects the rest. */
export function pickModel(split: SplitSettings, model: CatalogModel): SplitSettings {
  if (isChoice(model, split.model)) return split;
  return {
    ...split,
    model: model.preset ?? model.id,
    stems: null,
    overlap: null,
    denoise: false,
    window: null,
    aggression: null,
    tta: false,
    postProcess: false,
  };
}
