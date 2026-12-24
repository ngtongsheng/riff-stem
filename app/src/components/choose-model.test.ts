import { describe, expect, it } from "vitest";
import type { AppState, CatalogModel, SplitSettings } from "../api.ts";
import catalog from "../preview/catalog.json";
import { cardAction, findModel, modelColumns, pickModel } from "./model-choice.ts";

const MODELS = catalog as CatalogModel[];

function model(choice: string): CatalogModel {
  const found = findModel(MODELS, choice);
  if (!found) throw new Error(`no model ${choice} in the preview catalog`);
  return found;
}

const SPLIT: SplitSettings = {
  model: "fast",
  stems: null,
  noNormalize: true,
  sample: false,
  overlap: null,
  denoise: false,
  window: null,
  aggression: null,
  tta: false,
  postProcess: false,
  device: "auto",
  precision: "auto",
  maxMemoryGb: null,
};

const titles = (lastModel: string) =>
  modelColumns(MODELS, lastModel).map((column) => column.map((section) => section.title));
const listed = (lastModel: string) =>
  modelColumns(MODELS, lastModel).flatMap((column) => column.flatMap((section) => section.models));

describe("the columns", () => {
  it("are last used and presets, MDX-Net and VR, with every model once", () => {
    expect(titles("fast")).toEqual([["Last used", "Presets"], ["MDX-Net"], ["VR"]]);
    expect(
      listed("fast")
        .map((each) => each.id)
        .sort(),
    ).toEqual(MODELS.map((each) => each.id).sort());
  });

  it("show the last used model only under Last used, named by preset or id", () => {
    for (const lastModel of ["best", "mdx-kuielab-a-vocals", "UVR-DeNoise-Lite"]) {
      const [first] = modelColumns(MODELS, lastModel);
      expect(first[0].models, lastModel).toEqual([model(lastModel)]);
      expect(listed(lastModel).filter((each) => each === model(lastModel))).toHaveLength(1);
    }
  });

  it("take Best as last used when the model is not in the catalog", () => {
    expect(modelColumns(MODELS, "gone")[0][0].models).toEqual([model("best")]);
  });
});

describe("a card's button", () => {
  const state: Pick<AppState, "split" | "running" | "lastModel"> = { split: SPLIT, running: false, lastModel: "best" };
  const onDisk = (choice: string) => ({ ...model(choice), onDisk: true });

  it("downloads a model that is not on disk, selected or not", () => {
    for (const choice of ["fast", "UVR-MDX-NET-Voc_FT"]) {
      expect(cardAction({ ...model(choice), onDisk: false }, state), choice).toBe("download");
    }
  });

  it("removes a model on disk that nothing needs", () => {
    expect(cardAction(onDisk("best"), state)).toBe("trash");
    expect(cardAction(onDisk("fast"), state)).toBeUndefined();
  });

  it("keeps the model of a run", () => {
    expect(cardAction(onDisk("best"), { ...state, running: true })).toBeUndefined();
  });
});

describe("picking a model", () => {
  const changed: SplitSettings = {
    ...SPLIT,
    stems: ["vocals"],
    sample: true,
    device: "cpu",
    overlap: 0.5,
    denoise: true,
    window: 320,
    aggression: 9,
    tta: true,
    postProcess: true,
    precision: "fp16",
    maxMemoryGb: 8,
  };

  it("resets stems and method settings, and nothing else", () => {
    expect(pickModel(changed, model("best"))).toEqual({
      ...SPLIT,
      model: "best",
      sample: true,
      device: "cpu",
      precision: "fp16",
      maxMemoryGb: 8,
    });
    expect(pickModel(changed, model("UVR-DeNoise-Lite")).model).toBe("UVR-DeNoise-Lite");
  });

  it("changes nothing for the model already chosen", () => {
    expect(pickModel(changed, model("fast"))).toBe(changed);
    expect(pickModel({ ...changed, model: "mdx-kuielab-a-vocals" }, model("fast")).stems).toEqual(["vocals"]);
  });
});
