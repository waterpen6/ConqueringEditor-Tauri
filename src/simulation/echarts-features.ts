export type EChartFeature = "bar" | "line" | "pie" | "radar" | "scatter" | "treemap";

type FeatureLoader = () => Promise<unknown>;

const featureLoaders: Record<EChartFeature, FeatureLoader> = {
  bar: () => import("./echarts-features/cartesian"),
  line: () => import("./echarts-features/cartesian"),
  pie: () => import("./echarts-features/pie"),
  radar: () => import("./echarts-features/radar"),
  scatter: () => import("./echarts-features/scatter"),
  treemap: () => import("./echarts-features/treemap")
};

const loadedFeatures = new Map<string, Promise<unknown>>();

function loadOnce(key: string, loader: FeatureLoader): Promise<unknown> {
  const existing = loadedFeatures.get(key);
  if (existing) return existing;
  const loading = loader().catch((error) => {
    loadedFeatures.delete(key);
    throw error;
  });
  loadedFeatures.set(key, loading);
  return loading;
}

export async function ensureEChartFeatures(features: readonly EChartFeature[]): Promise<void> {
  await loadOnce("base", () => import("./echarts-features/base"));
  await Promise.all([...new Set(features)].map((feature) => loadOnce(feature, featureLoaders[feature])));
}
