import type { LoadingOverlayTaskInput } from "../stores/loading-overlay";


export const MAP_LOADING_OVERLAY_TASK: LoadingOverlayTaskInput = Object.freeze({
  titleKey: "map.canvas.loading.title",
  titleFallback: "正在载入地图",
  descriptionKey: "map.canvas.loading.description",
  descriptionFallback: "正在准备可见地块、纹理与首帧画面"
});
