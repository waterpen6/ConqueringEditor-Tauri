import { onBeforeUnmount, onMounted, ref, toValue, watch, type MaybeRefOrGetter } from "vue";
import {
  readCampaignSeriesAliases,
  writeCampaignSeriesAlias,
  type CampaignSeriesAliases
} from "../features/campaign-series/model";
import type { CampaignCardSeries } from "../types/contracts";

const CHANGE_EVENT = "conquering-editor:campaign-series-aliases-changed";

export function useCampaignSeriesAliases(
  projectRoot: MaybeRefOrGetter<string | undefined>
) {
  const aliases = ref<CampaignSeriesAliases>({});

  watch(
    () => toValue(projectRoot),
    (root) => {
      aliases.value = readCampaignSeriesAliases(root);
    },
    { immediate: true }
  );

  onMounted(() => window.addEventListener(CHANGE_EVENT, refresh));
  onBeforeUnmount(() => window.removeEventListener(CHANGE_EVENT, refresh));

  function refresh(): void {
    aliases.value = readCampaignSeriesAliases(toValue(projectRoot));
  }

  function setAlias(series: CampaignCardSeries, displayName: string): void {
    aliases.value = writeCampaignSeriesAlias(
      toValue(projectRoot),
      series,
      displayName,
      aliases.value
    );
    window.dispatchEvent(new Event(CHANGE_EVENT));
  }

  return { aliases, setAlias };
}
