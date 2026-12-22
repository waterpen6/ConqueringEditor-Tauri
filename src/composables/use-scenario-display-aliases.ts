import { onBeforeUnmount, onMounted, ref, toValue, watch, type MaybeRefOrGetter } from "vue";
import {
  readScenarioDisplayAliases,
  writeScenarioDisplayAlias
} from "../features/scenario-display/model";

const CHANGE_EVENT = "conquering-editor:scenario-display-aliases-changed";

export function useScenarioDisplayAliases(projectRoot: MaybeRefOrGetter<string | undefined>) {
  const aliases = ref<Record<string, string>>({});

  watch(
    () => toValue(projectRoot),
    (root) => {
      aliases.value = readScenarioDisplayAliases(root);
    },
    { immediate: true }
  );

  onMounted(() => window.addEventListener(CHANGE_EVENT, refresh));
  onBeforeUnmount(() => window.removeEventListener(CHANGE_EVENT, refresh));

  function refresh(): void {
    aliases.value = readScenarioDisplayAliases(toValue(projectRoot));
  }

  function setAlias(fileName: string, displayName: string): void {
    aliases.value = writeScenarioDisplayAlias(
      toValue(projectRoot),
      fileName,
      displayName,
      aliases.value
    );
    window.dispatchEvent(new Event(CHANGE_EVENT));
  }

  return { aliases, setAlias };
}
