import { describe, expect, it } from "vitest";
import type { Recipe } from "../api";
import { splitEstimates, totalSamples } from "./recipe";

const recipe: Recipe = {
  seed: 1,
  terrains: [{ presetId: "open-field", weight: 1 }],
  terrainCount: 4,
  scansPerTerrain: 3,
  framesPerScan: 1,
  trajectory: "orbit",
  scanStep: 1,
  fixedFov: false,
  noiseProbability: 0,
  validationShare: 0.25,
};

describe("recipe totals", () => {
  it("multiplies terrains by scans", () => {
    expect(totalSamples(recipe)).toBe(12);
  });

  it("estimates the split", () => {
    expect(splitEstimates(recipe)).toEqual({ train: 9, validation: 3 });
  });

  it("never goes negative on broken numbers", () => {
    const broken: Recipe = { ...recipe, terrainCount: -2, scansPerTerrain: 5 };
    expect(totalSamples(broken)).toBe(0);
    expect(splitEstimates(broken)).toEqual({ train: 0, validation: 0 });
  });
});
