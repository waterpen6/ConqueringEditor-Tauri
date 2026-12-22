import {
  LOCALE_MESSAGE_BUNDLE_API_VERSION,
  type LocaleMessageBundleContribution
} from "../contracts";

const zhCN = {
  "viewport.canvas.aria.navigate": "可交互地图画布",
  "viewport.canvas.aria.raster": "栅格归属编辑画布",
  "viewport.canvas.aria.area-brush": "场景快速填色画布",
  "viewport.canvas.aria.tax-income": "税收编辑画布",
  "viewport.canvas.instructions.navigate": "拖拽或使用方向键平移，滚轮或加减键缩放，按 0 适配窗口，单击选择地块，Shift+F10 打开快捷菜单。",
  "viewport.canvas.instructions.raster": "按住并拖动绘制地块归属，按住空格拖动可平移，方向键平移，滚轮或加减键缩放，Shift+F10 打开快捷菜单。",
  "viewport.canvas.instructions.area-brush": "按住并拖动快速填色，按住空格拖动可平移，方括号调整笔刷，滚轮缩放，Shift+F10 打开快捷菜单。",
  "viewport.canvas.instructions.tax-income": "点击金钱或工业文字或数值直接编辑；切换地块、字段或范围时会先保存当前输入，按 Enter 保存，按 Esc 取消。",
  "viewport.canvas.live.initializing": "正在初始化地图渲染器",
  "viewport.canvas.live.refreshing": "正在刷新可见地图分块",
  "viewport.canvas.live.loading": "正在加载可见地图分块",
  "viewport.canvas.live.loaded": "已加载 {chunks} 个可见分块、{areas} 个地块",
  "viewport.canvas.live.load-failed": "地图加载失败：{error}",
  "viewport.canvas.live.raster-drawing": "正在绘制栅格笔划，已覆盖 {count} 个单元",
  "viewport.canvas.live.raster-submitted": "已提交覆盖 {count} 个单元的栅格笔划",
  "viewport.canvas.live.raster-canceled": "已取消栅格笔划",
  "viewport.canvas.live.area-brush-drawing": "正在快速填色，已覆盖 {count} 个地块",
  "viewport.canvas.live.area-brush-submitted": "已提交覆盖 {count} 个地块的快速填色笔划",
  "viewport.canvas.live.area-brush-canceled": "已取消快速填色笔划",
  "viewport.canvas.live.tax-income-invalid": "税收数值必须是 -9999 到 9999 的整数",
  "viewport.canvas.live.tool-updated": "地图工具状态已更新",
  "viewport.canvas.loading.title": "正在载入地图",
  "viewport.canvas.loading.description": "构建可见分块与 GPU 纹理",
  "viewport.canvas.error.title": "地图视口不可用",
  "viewport.canvas.error.retry": "重新加载",
  "viewport.canvas.warning.separator": "；",
  "viewport.canvas.warning.retained-labels": "保留背景中的烘焙标签仍然可见；标签开关只能隐藏独立绘制的标签。",
  "viewport.canvas.warning.retained-boundaries": "边界开关不能移除保留背景中已有的边界像素。",
  "viewport.canvas.warning.label-limit": "当前可见标签 {count} 个，仅渲染前 {limit} 个以维持交互性能",
  "viewport.canvas.warning.bent-labels": "{count} 个弯曲标签因 Canvas 能力或纹理预算限制回退为直线预览，原始 bend 数据未被修改",
  "viewport.canvas.warning.overlay-invalid": "已忽略 {count} 个无效或重复的视口叠加 marker",
  "viewport.canvas.warning.overlay-fill-invalid": "已忽略 {count} 个无效或重复的视口地块填色",
  "viewport.canvas.warning.overlay-limit": "视口叠加 marker 超过 {limit} 个，已省略 {count} 个以维持交互性能"
} as const;

const enUS: Record<keyof typeof zhCN, string> = {
  "viewport.canvas.aria.navigate": "Interactive map canvas",
  "viewport.canvas.aria.raster": "Raster ownership editing canvas",
  "viewport.canvas.aria.area-brush": "Scenario quick-paint canvas",
  "viewport.canvas.aria.tax-income": "Tax income editing canvas",
  "viewport.canvas.instructions.navigate": "Drag or use the arrow keys to pan. Use the wheel or plus and minus keys to zoom, press 0 to fit, click to select an area, and press Shift+F10 for quick actions.",
  "viewport.canvas.instructions.raster": "Press and drag to paint area ownership. Hold Space and drag to pan, use the arrow keys to pan, use the wheel or plus and minus keys to zoom, and press Shift+F10 for quick actions.",
  "viewport.canvas.instructions.area-brush": "Press and drag to quick-paint areas. Hold Space and drag to pan, use brackets to resize the brush, use the wheel to zoom, and press Shift+F10 for quick actions.",
  "viewport.canvas.instructions.tax-income": "Click a money or industry label or value to edit it. The current input is saved before switching areas, fields, or scopes; press Enter to save or Esc to cancel.",
  "viewport.canvas.live.initializing": "Initializing the map renderer",
  "viewport.canvas.live.refreshing": "Refreshing visible map chunks",
  "viewport.canvas.live.loading": "Loading visible map chunks",
  "viewport.canvas.live.loaded": "Loaded {chunks} visible chunks and {areas} areas",
  "viewport.canvas.live.load-failed": "Map loading failed: {error}",
  "viewport.canvas.live.raster-drawing": "Painting a raster stroke across {count} cells",
  "viewport.canvas.live.raster-submitted": "Submitted a raster stroke covering {count} cells",
  "viewport.canvas.live.raster-canceled": "Raster stroke canceled",
  "viewport.canvas.live.area-brush-drawing": "Quick-painting across {count} areas",
  "viewport.canvas.live.area-brush-submitted": "Submitted a quick-paint stroke covering {count} areas",
  "viewport.canvas.live.area-brush-canceled": "Quick-paint stroke canceled",
  "viewport.canvas.live.tax-income-invalid": "Tax income must be an integer from -9999 to 9999.",
  "viewport.canvas.live.tool-updated": "Map tool state updated",
  "viewport.canvas.loading.title": "Loading map",
  "viewport.canvas.loading.description": "Building visible chunks and GPU textures",
  "viewport.canvas.error.title": "Map viewport unavailable",
  "viewport.canvas.error.retry": "Reload",
  "viewport.canvas.warning.separator": "; ",
  "viewport.canvas.warning.retained-labels": "Baked labels in the retained background remain visible; the label toggle only hides separately rendered labels.",
  "viewport.canvas.warning.retained-boundaries": "The boundary toggle cannot remove boundary pixels already present in the retained background.",
  "viewport.canvas.warning.label-limit": "There are {count} visible labels; only the first {limit} are rendered to preserve interaction performance",
  "viewport.canvas.warning.bent-labels": "{count} curved labels fell back to straight text because Canvas capability or the texture budget was unavailable; their original bend data is unchanged",
  "viewport.canvas.warning.overlay-invalid": "Ignored {count} invalid or duplicate viewport overlay markers",
  "viewport.canvas.warning.overlay-fill-invalid": "Ignored {count} invalid or duplicate viewport area fills",
  "viewport.canvas.warning.overlay-limit": "Viewport overlay markers exceeded {limit}; omitted {count} markers to preserve interaction performance"
};

export const viewportLocaleMessages: readonly LocaleMessageBundleContribution[] = [
  {
    apiVersion: LOCALE_MESSAGE_BUNDLE_API_VERSION,
    id: "viewport-ui",
    locale: "zh-CN",
    namespace: "viewport",
    messages: zhCN
  },
  {
    apiVersion: LOCALE_MESSAGE_BUNDLE_API_VERSION,
    id: "viewport-ui",
    locale: "en-US",
    namespace: "viewport",
    messages: enUS
  }
];
