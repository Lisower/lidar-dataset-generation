import { describe, expect, it } from "vitest";
import type { Recipe } from "./recipe";
import { splitEstimates, totalSamples } from "./recipe";

const recipe: Recipe = {
  terrainCount: 4,
  scansPerTerrain: 3,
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

it("never splits the same terrain between subsets",()=>{
 expect(splitEstimates({...recipe,terrainCount:2,validationShare:0.1})).toEqual({train:3,validation:3});
});
