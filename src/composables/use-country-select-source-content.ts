import { onScopeDispose, shallowRef, toValue, watch, type MaybeRefOrGetter } from "vue";
import { isTauriRuntime, runWorkspaceCommand } from "../services/tauri-client";
import { currentPreviewRevision, previewSessionIdentity } from "../services/preview-revisions";
import type { CountrySelectSourceContent } from "../features/main-hud/country-select";

const requests = new Map<string, Promise<CountrySelectSourceContent[]>>();

export function useCountrySelectSourceContent(index: MaybeRefOrGetter<number | undefined>, revision: MaybeRefOrGetter<number | undefined>) {
  const contents = shallowRef<readonly CountrySelectSourceContent[]>([]);
  const error = shallowRef("");
  const loading = shallowRef(false);
  let generation = 0;
  onScopeDispose(() => { generation += 1; });
  watch([() => toValue(index), () => previewSessionIdentity(), () => toValue(revision) !== undefined], async () => {
    const current = ++generation;
    contents.value = [];
    error.value = "";
    loading.value = false;
    const conquestIndex = toValue(index);
    const version = currentPreviewRevision(toValue(revision));
    if (!conquestIndex || version === undefined || !isTauriRuntime()) return;
    loading.value = true;
    const key = `${previewSessionIdentity()}:${conquestIndex}`;
    let pending = requests.get(key);
    if (!pending) {
      pending = runWorkspaceCommand<number, CountrySelectSourceContent[]>("query_country_select_source_content", version, conquestIndex)
        .then((result) => result.value);
      requests.set(key, pending);
      if (requests.size > 128) requests.delete(requests.keys().next().value!);
    }
    try {
      const value = await pending;
      if (generation === current) contents.value = value;
    } catch (cause) {
      requests.delete(key);
      if (generation === current) error.value = cause && typeof cause === "object" && "message" in cause
        ? String(cause.message) : "原有国家介绍读取失败。";
    } finally {
      if (generation === current) loading.value = false;
    }
  }, { immediate: true });
  return { contents, error, loading };
}
