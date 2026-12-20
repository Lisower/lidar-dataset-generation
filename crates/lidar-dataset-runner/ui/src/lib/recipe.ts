export type Recipe = { terrainCount:number; scansPerTerrain:number; validationShare:number };

/** Сколько снимков получится по рецепту (территории × снимки с территории). */
export function totalSamples(recipe: Recipe): number {
  const terrains = Number.isFinite(recipe.terrainCount) ? Math.max(0, recipe.terrainCount) : 0;
  const scans = Number.isFinite(recipe.scansPerTerrain)
    ? Math.max(0, recipe.scansPerTerrain)
    : 0;
  return Math.floor(terrains) * Math.floor(scans);
}

/** Приблизительное число снимков в каждой части выборки. */
export function splitEstimates(recipe: Recipe): { train: number; validation: number } {
  const total = totalSamples(recipe);
  const share = Number.isFinite(recipe.validationShare)
    ? Math.min(1, Math.max(0, recipe.validationShare))
    : 0;
  const n = Math.floor(recipe.terrainCount);
  const validation = total && n > 1 && share > 0
    ? Math.max(1, Math.min(n - 1, Math.round(n * share))) * Math.floor(recipe.scansPerTerrain)
    : 0;
  return { train: total - validation, validation };
}
