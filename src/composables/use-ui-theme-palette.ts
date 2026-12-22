import { computed, type ComputedRef } from "vue";
import { useShellStore } from "../stores/shell";

export interface UiThemePalette {
  readonly series: readonly [string, string, string, string, string, string, string, string];
  readonly text: string;
  readonly axis: string;
  readonly grid: string;
  readonly divider: string;
  readonly accent: string;
  readonly accentMetal: string;
  readonly accentShadow: string;
  readonly areaSoft: string;
  readonly areaAlternate: string;
  readonly surface: string;
  readonly border: string;
  readonly heat: readonly [string, string, string, string];
}

const FALLBACK_SERIES = [
  "#087c98",
  "#5967c9",
  "#147f69",
  "#2f6fbd",
  "#8c5ab3",
  "#427c8f",
  "#8a6514",
  "#5f7280"
] as const;

export function useUiThemePalette(): ComputedRef<UiThemePalette> {
  const shell = useShellStore();
  return computed(() => {
    void shell.theme;
    const style = typeof document === "undefined"
      ? null
      : document.defaultView?.getComputedStyle(document.documentElement);
    const read = (name: string, fallback: string): string =>
      style?.getPropertyValue(name).trim() || fallback;
    const series: UiThemePalette["series"] = [
      read("--chart-1", FALLBACK_SERIES[0]),
      read("--chart-2", FALLBACK_SERIES[1]),
      read("--chart-3", FALLBACK_SERIES[2]),
      read("--chart-4", FALLBACK_SERIES[3]),
      read("--chart-5", FALLBACK_SERIES[4]),
      read("--chart-6", FALLBACK_SERIES[5]),
      read("--chart-7", FALLBACK_SERIES[6]),
      read("--chart-8", FALLBACK_SERIES[7])
    ];
    const heat: UiThemePalette["heat"] = [
      read("--heat-low", "#79e3d2"),
      read("--heat-mid", "#20b8cf"),
      read("--heat-high", "#087c98"),
      read("--heat-critical", "#b7344f")
    ];
    return Object.freeze({
      series: Object.freeze(series),
      text: read("--chart-text", "#5c717c"),
      axis: read("--chart-axis", "rgba(50, 91, 105, 0.24)"),
      grid: read("--chart-grid", "rgba(50, 91, 105, 0.13)"),
      divider: read("--chart-divider", "rgba(255, 255, 255, 0.72)"),
      accent: read("--accent", "#087c98"),
      accentMetal: read("--accent-metal", "#5967c9"),
      accentShadow: read("--chart-accent-shadow", "rgba(8, 124, 152, 0.3)"),
      areaSoft: read("--chart-area-soft", "rgba(8, 124, 152, 0.045)"),
      areaAlternate: read("--chart-area-alternate", "rgba(89, 103, 201, 0.04)"),
      surface: read("--surface-solid", "#ffffff"),
      border: read("--border-strong", "rgba(15, 83, 101, 0.23)"),
      heat: Object.freeze(heat)
    });
  });
}
