import { computed, defineComponent, h, markRaw, onBeforeUnmount, ref, shallowRef, watch, type Component, type ComponentPublicInstance } from "vue";
import { useModuleScrollMemory } from "./use-module-scroll-memory";
import { editorModuleRegistry } from "../modules";
import { useShellStore } from "../stores/shell";
import { useResourcePolicyStore } from "../stores/resource-policy";
import { workspaceLeaveGuardRegistry } from "../workspace-leave-guards";

export type ModuleSurfaceKind = "workspace" | "inspector";



const MAX_COMPONENT_CACHE_ENTRIES = 32;
const MAX_PRELOADED_SURFACE_ENTRIES = 4;

interface PreloadedModuleSurface {
  readonly generation: symbol;
  readonly component: Component;
}

const preloadedSurfaces = new Map<string, PreloadedModuleSurface>();

export async function preloadModuleSurface(
  moduleId: string,
  kind: ModuleSurfaceKind,
  shouldRetain: () => boolean = () => true
): Promise<boolean> {
  const contribution = editorModuleRegistry.get(moduleId);
  const generation = editorModuleRegistry.getGeneration(moduleId);
  const loader = kind === "workspace" ? contribution?.workspace : contribution?.inspector;
  if (!generation || !loader) return false;
  const key = preloadedSurfaceKey(moduleId, kind);
  const cached = preloadedSurfaces.get(key);
  if (cached?.generation === generation) return true;
  const component = markRaw(await loader());
  if (
    !shouldRetain()
    || editorModuleRegistry.getGeneration(moduleId) !== generation
  ) return false;
  preloadedSurfaces.set(key, { generation, component });
  while (preloadedSurfaces.size > MAX_PRELOADED_SURFACE_ENTRIES) {
    const oldestKey = preloadedSurfaces.keys().next().value;
    if (oldestKey === undefined) break;
    preloadedSurfaces.delete(oldestKey);
  }
  return true;
}

export function clearPreloadedModuleSurfaces(): number {
  const releasedEntries = preloadedSurfaces.size;
  preloadedSurfaces.clear();
  return releasedEntries;
}

export function useModuleSurface(kind: ModuleSurfaceKind) {
  const shell = useShellStore();
  const resourcePolicy = useResourcePolicyStore();
  const loadedComponent = shallowRef<Component | null>(null);
  const componentKey = ref("");
  const loading = ref(false);
  const missing = ref(false);
  const loadError = ref("");
  const retryRevision = ref(0);
  let requestRevision = 0;
  let generationSequence = 0;
  const generationKeys = new Map<symbol, number>();
  const componentCache = new Map<string, Component>();
  const releasedKeys = new Set<string>();
  const cacheRevision = ref(0);
  const retainedComponentNames = computed(() => {
    void cacheRevision.value;
    void workspaceLeaveGuardRegistry.revision.value;
    const modules = new Set(workspaceLeaveGuardRegistry.listAllBlocking().map(entry => entry.contribution.moduleId));
    modules.add(shell.activeModuleId);
    const keys = [...componentCache.keys()];
    const workingSet = new Set(keys.slice(-MAX_COMPONENT_CACHE_ENTRIES));
    return keys.filter(key => modules.has(key.split(":")[1]!)
      || (workingSet.has(key) && !resourcePolicy.memoryPressureActive && !releasedKeys.has(key))).map(surfaceComponentName);
  });
  watch(() => resourcePolicy.releaseEpoch, () => {
    const protectedModules = new Set(workspaceLeaveGuardRegistry.listAllBlocking().map(entry => entry.contribution.moduleId));
    protectedModules.add(shell.activeModuleId);
    for (const key of componentCache.keys()) {
      if (!protectedModules.has(key.split(":")[1]!)) releasedKeys.add(key);
    }
    cacheRevision.value += 1;
  });
  
  
  const activeGeneration = computed(() => {
    void editorModuleRegistry.revision.value;
    return editorModuleRegistry.getGeneration(shell.activeModuleId);
  });

  watch(
    [() => shell.activeModuleId, activeGeneration, retryRevision],
    async ([moduleId, generation]) => {
      const requestId = ++requestRevision;
      const contribution = editorModuleRegistry.get(moduleId);
      const loader = kind === "workspace" ? contribution?.workspace : contribution?.inspector;

      loadedComponent.value = null;
      componentKey.value = "";
      loadError.value = "";
      missing.value = !generation || typeof loader !== "function";
      loading.value = false;
      if (missing.value || !generation || !loader) return;

      let generationKey = generationKeys.get(generation);
      if (generationKey === undefined) {
        generationKey = ++generationSequence;
        generationKeys.set(generation, generationKey);
      }
      const cacheKey = `${kind}:${moduleId}:${generationKey}:${retryRevision.value}`;
      const cachedComponent = componentCache.get(cacheKey);
      if (cachedComponent) {
        releasedKeys.delete(cacheKey);
        componentCache.delete(cacheKey);
        componentCache.set(cacheKey, cachedComponent);
        cacheRevision.value += 1;
        loadedComponent.value = cachedComponent;
        componentKey.value = cacheKey;
        return;
      }
      const preloaded = preloadedSurfaces.get(preloadedSurfaceKey(moduleId, kind));
      if (preloaded?.generation === generation) {
        loadedComponent.value = cacheComponent(cacheKey, preloaded.component);
        componentKey.value = cacheKey;
        return;
      }

      loading.value = true;
      try {
        const component = await loader();
        if (!isCurrentRequest(requestId, moduleId, generation)) return;
        loadedComponent.value = cacheComponent(cacheKey, component);
        componentKey.value = cacheKey;
      } catch (error) {
        if (!isCurrentRequest(requestId, moduleId, generation)) return;
        loadError.value = error instanceof Error ? error.message : String(error);
      } finally {
        if (isCurrentRequest(requestId, moduleId, generation)) loading.value = false;
      }
    },
    { immediate: true }
  );

  onBeforeUnmount(() => {
    requestRevision += 1;
  });

  function isCurrentRequest(
    requestId: number,
    moduleId: string,
    generation: symbol
  ): boolean {
    return (
      requestId === requestRevision &&
      shell.activeModuleId === moduleId &&
      editorModuleRegistry.getGeneration(moduleId) === generation
    );
  }

  function retry(): void {
    retryRevision.value += 1;
  }

  function cacheComponent(cacheKey: string, component: Component): Component {
    
    
    const wrapped = markRaw(defineComponent({
      name: surfaceComponentName(cacheKey),
      inheritAttrs: false,
      setup: (_, { attrs, slots }) => {
        const surface = shallowRef<ComponentPublicInstance | HTMLElement | null>(null);
        useModuleScrollMemory(cacheKey.split(":")[1]!, () => {
          const element = surface.value instanceof HTMLElement ? surface.value : surface.value?.$el;
          return element instanceof HTMLElement ? element
            : element instanceof Node ? element.parentElement : null;
        });
        return () => h(component, { ...attrs, ref: surface }, slots);
      }
    }));
    componentCache.set(cacheKey, wrapped);
    releasedKeys.delete(cacheKey);
    const retained = new Set(retainedComponentNames.value);
    while (componentCache.size > MAX_COMPONENT_CACHE_ENTRIES) {
      const oldestKey = [...componentCache.keys()].find(key => key !== cacheKey
        && !key.startsWith("workspace:map:") && !retained.has(surfaceComponentName(key)));
      if (oldestKey === undefined) break;
      componentCache.delete(oldestKey);
    }
    cacheRevision.value += 1;
    return wrapped;
  }

  return {
    componentKey,
    retainedComponentNames,
    loadedComponent,
    loadError,
    loading,
    missing,
    retry
  };
}

function surfaceComponentName(key: string): string {
  return `RetainedModule_${key.replaceAll(":", "_")}`;
}

function preloadedSurfaceKey(moduleId: string, kind: ModuleSurfaceKind): string {
  return `${kind}:${moduleId}`;
}
