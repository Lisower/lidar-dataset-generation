/** Параметры разделения снимков, независимые от рецепта сборки сцены. */
export interface ScanPlan {
  terrainCount: number;
  scansPerTerrain: number;
  validationShare: number;
}

/** Сколько снимков получится по рецепту (территории × снимки с территории). */
export function totalSamples(recipe: ScanPlan): number {
  const terrains = Number.isFinite(recipe.terrainCount) ? Math.max(0, recipe.terrainCount) : 0;
  const scans = Number.isFinite(recipe.scansPerTerrain)
    ? Math.max(0, recipe.scansPerTerrain)
    : 0;
  return Math.floor(terrains) * Math.floor(scans);
}

/** Приблизительное число снимков в каждой части выборки. */
export function splitEstimates(recipe: ScanPlan): { train: number; validation: number } {
  const total = totalSamples(recipe);
  const share = Number.isFinite(recipe.validationShare)
    ? Math.min(1, Math.max(0, recipe.validationShare))
    : 0;
  const validation = Math.round(total * share);
  return { train: total - validation, validation };
}
