import {
  LOCALE_MESSAGE_BUNDLE_API_VERSION,
  type LocaleMessageBundleContribution
} from "../contracts";

type CoreMapToolId =
  | "select"
  | "rules"
  | "connect"
  | "disconnect"
  | "block"
  | "restore"
  | "paint";

const messages: Record<CoreMapToolId, { zhCN: Record<string, string>; enUS: Record<string, string> }> = {
  select: {
    zhCN: {
      "map.tool.select.label": "点选",
      "map.tool.select.description": "点选地块并平移地图",
      "map.tool.select.disabled.busy": "当前操作完成后才能切换地图工具",
      "map.tool.select.disabled.ready": "点选地块"
    },
    enUS: {
      "map.tool.select.label": "Select",
      "map.tool.select.description": "Select areas and pan the map",
      "map.tool.select.disabled.busy": "Wait for the current operation before switching map tools",
      "map.tool.select.disabled.ready": "Select an area"
    }
  },
  rules: {
    zhCN: {
      "map.tool.rules.label": "规则",
      "map.tool.rules.description": "配置地图横向循环等运行规则",
      "map.tool.rules.disabled.no-map": "请先选择一张地图",
      "map.tool.rules.disabled.busy": "当前操作完成后才能切换地图工具",
      "map.tool.rules.disabled.ready": "打开地图运行规则",
      "map.tool.rules.state.unavailable": "不可用",
      "map.tool.rules.state.enabled": "已开启",
      "map.tool.rules.state.disabled": "已关闭",
      "map.tool.rules.feedback.submitting": "正在写入编辑副本",
      "map.tool.rules.feedback.unknown": "当前来源协议没有声明地图横向循环，编辑保持阻断。",
      "map.tool.rules.feedback.unsupported": "当前地图工程不支持横向循环写回。",
      "map.tool.rules.feedback.enabled": "地图左右边缘按 .wc2map 兼容语义相连。",
      "map.tool.rules.feedback.disabled": "地图左右边缘保持独立，不进行横向循环。",
      "map.tool.rules.error.unknown": "当前来源协议没有声明地图横向循环，禁止把未知值解释为关闭或开启。",
      "map.tool.rules.error.unsupported": "当前地图工程不支持横向循环写回。",
      "map.tool.rules.error.preview": "浏览器预览不能写入地图规则，请在 Tauri 应用中编辑。"
    },
    enUS: {
      "map.tool.rules.label": "Rules",
      "map.tool.rules.description": "Configure horizontal wrapping and other map runtime rules",
      "map.tool.rules.disabled.no-map": "Select a map first",
      "map.tool.rules.disabled.busy": "Wait for the current operation before switching map tools",
      "map.tool.rules.disabled.ready": "Open map runtime rules",
      "map.tool.rules.state.unavailable": "Unavailable",
      "map.tool.rules.state.enabled": "Enabled",
      "map.tool.rules.state.disabled": "Disabled",
      "map.tool.rules.feedback.submitting": "Writing the controlled working copy",
      "map.tool.rules.feedback.unknown": "The source protocol does not declare horizontal map wrapping, so editing remains blocked.",
      "map.tool.rules.feedback.unsupported": "This map project cannot write horizontal wrapping safely.",
      "map.tool.rules.feedback.enabled": "The left and right map edges connect using .wc2map compatibility semantics.",
      "map.tool.rules.feedback.disabled": "The left and right map edges remain independent.",
      "map.tool.rules.error.unknown": "The source protocol does not declare horizontal map wrapping; an unknown value cannot be treated as disabled or enabled.",
      "map.tool.rules.error.unsupported": "This map project cannot write horizontal wrapping safely.",
      "map.tool.rules.error.preview": "Browser preview cannot write map rules. Edit them in the Tauri app."
    }
  },
  connect: {
    zhCN: {
      "map.tool.connect.label": "连接",
      "map.tool.connect.description": "在两个地块之间建立双向物理邻接",
      "map.tool.connect.disabled.unsupported": "当前工程的拓扑元数据不能安全写回",
      "map.tool.connect.disabled.busy": "当前操作完成后才能切换地图工具",
      "map.tool.connect.disabled.ready": "建立双向物理邻接",
      "map.tool.connect.feedback.submitting": "正在连接地块 #{left} 与 #{right} 的物理邻接",
      "map.tool.connect.feedback.selected-first": "已选择地块 #{id}，请选择另一个地块建立物理邻接",
      "map.tool.connect.feedback.prompt": "连接模式：选择第一块地块",
      "map.tool.connect.feedback.same-area": "地块 #{id} 已被选择，请选择另一个地块。",
      "map.tool.connect.feedback.success": "已连接地块 #{left} 与 #{right} 的物理邻接"
    },
    enUS: {
      "map.tool.connect.label": "Connect",
      "map.tool.connect.description": "Create a bidirectional physical adjacency between two areas",
      "map.tool.connect.disabled.unsupported": "This project's topology metadata cannot be written back safely",
      "map.tool.connect.disabled.busy": "Wait for the current operation before switching map tools",
      "map.tool.connect.disabled.ready": "Create a bidirectional physical adjacency",
      "map.tool.connect.feedback.submitting": "Connecting the physical adjacency between areas #{left} and #{right}",
      "map.tool.connect.feedback.selected-first": "Area #{id} selected; choose another area to create a physical adjacency",
      "map.tool.connect.feedback.prompt": "Connect mode: select the first area",
      "map.tool.connect.feedback.same-area": "Area #{id} is already selected. Choose another area.",
      "map.tool.connect.feedback.success": "Connected the physical adjacency between areas #{left} and #{right}"
    }
  },
  disconnect: {
    zhCN: {
      "map.tool.disconnect.label": "断开",
      "map.tool.disconnect.description": "删除两个地块之间的双向物理邻接",
      "map.tool.disconnect.disabled.unsupported": "当前工程的拓扑元数据不能安全写回",
      "map.tool.disconnect.disabled.busy": "当前操作完成后才能切换地图工具",
      "map.tool.disconnect.disabled.ready": "删除双向物理邻接",
      "map.tool.disconnect.feedback.submitting": "正在断开地块 #{left} 与 #{right} 的物理邻接",
      "map.tool.disconnect.feedback.selected-first": "已选择地块 #{id}，请选择一个物理相邻地块",
      "map.tool.disconnect.feedback.prompt": "断开模式：选择第一块地块",
      "map.tool.disconnect.feedback.same-area": "地块 #{id} 已被选择，请选择另一个物理相邻地块。",
      "map.tool.disconnect.feedback.success": "已断开地块 #{left} 与 #{right} 的物理邻接"
    },
    enUS: {
      "map.tool.disconnect.label": "Disconnect",
      "map.tool.disconnect.description": "Remove the bidirectional physical adjacency between two areas",
      "map.tool.disconnect.disabled.unsupported": "This project's topology metadata cannot be written back safely",
      "map.tool.disconnect.disabled.busy": "Wait for the current operation before switching map tools",
      "map.tool.disconnect.disabled.ready": "Remove a bidirectional physical adjacency",
      "map.tool.disconnect.feedback.submitting": "Disconnecting the physical adjacency between areas #{left} and #{right}",
      "map.tool.disconnect.feedback.selected-first": "Area #{id} selected; choose a physically adjacent area",
      "map.tool.disconnect.feedback.prompt": "Disconnect mode: select the first area",
      "map.tool.disconnect.feedback.same-area": "Area #{id} is already selected. Choose another physically adjacent area.",
      "map.tool.disconnect.feedback.success": "Disconnected the physical adjacency between areas #{left} and #{right}"
    }
  },
  block: {
    zhCN: {
      "map.tool.block.label": "阻断",
      "map.tool.block.description": "阻断两个既有物理邻接地块的通行",
      "map.tool.block.disabled.unsupported": "当前工程的拓扑元数据不能安全写回",
      "map.tool.block.disabled.busy": "当前操作完成后才能切换地图工具",
      "map.tool.block.disabled.ready": "阻断既有物理邻接",
      "map.tool.block.feedback.submitting": "正在阻断地块 #{left} 与 #{right} 的通行",
      "map.tool.block.feedback.selected-first": "已选择地块 #{id}，请选择一个物理相邻地块",
      "map.tool.block.feedback.prompt": "阻断模式：选择第一块地块",
      "map.tool.block.feedback.same-area": "地块 #{id} 已被选择，请选择另一个物理相邻地块。",
      "map.tool.block.feedback.success": "已阻断地块 #{left} 与 #{right} 的通行"
    },
    enUS: {
      "map.tool.block.label": "Block",
      "map.tool.block.description": "Block passage between two physically adjacent areas",
      "map.tool.block.disabled.unsupported": "This project's topology metadata cannot be written back safely",
      "map.tool.block.disabled.busy": "Wait for the current operation before switching map tools",
      "map.tool.block.disabled.ready": "Block an existing physical adjacency",
      "map.tool.block.feedback.submitting": "Blocking passage between areas #{left} and #{right}",
      "map.tool.block.feedback.selected-first": "Area #{id} selected; choose a physically adjacent area",
      "map.tool.block.feedback.prompt": "Block mode: select the first area",
      "map.tool.block.feedback.same-area": "Area #{id} is already selected. Choose another physically adjacent area.",
      "map.tool.block.feedback.success": "Blocked passage between areas #{left} and #{right}"
    }
  },
  restore: {
    zhCN: {
      "map.tool.restore.label": "恢复",
      "map.tool.restore.description": "恢复两个既有物理邻接地块的通行",
      "map.tool.restore.disabled.unsupported": "当前工程的拓扑元数据不能安全写回",
      "map.tool.restore.disabled.busy": "当前操作完成后才能切换地图工具",
      "map.tool.restore.disabled.ready": "恢复既有物理邻接",
      "map.tool.restore.feedback.submitting": "正在恢复地块 #{left} 与 #{right} 的通行",
      "map.tool.restore.feedback.selected-first": "已选择地块 #{id}，请选择一个物理相邻地块",
      "map.tool.restore.feedback.prompt": "恢复模式：选择第一块地块",
      "map.tool.restore.feedback.same-area": "地块 #{id} 已被选择，请选择另一个物理相邻地块。",
      "map.tool.restore.feedback.success": "已恢复地块 #{left} 与 #{right} 的通行"
    },
    enUS: {
      "map.tool.restore.label": "Restore",
      "map.tool.restore.description": "Restore passage between two physically adjacent areas",
      "map.tool.restore.disabled.unsupported": "This project's topology metadata cannot be written back safely",
      "map.tool.restore.disabled.busy": "Wait for the current operation before switching map tools",
      "map.tool.restore.disabled.ready": "Restore an existing physical adjacency",
      "map.tool.restore.feedback.submitting": "Restoring passage between areas #{left} and #{right}",
      "map.tool.restore.feedback.selected-first": "Area #{id} selected; choose a physically adjacent area",
      "map.tool.restore.feedback.prompt": "Restore mode: select the first area",
      "map.tool.restore.feedback.same-area": "Area #{id} is already selected. Choose another physically adjacent area.",
      "map.tool.restore.feedback.success": "Restored passage between areas #{left} and #{right}"
    }
  },
  paint: {
    zhCN: {
      "map.tool.paint.label": "归属刷",
      "map.tool.paint.description": "把保守栅格笔划归属到已选地块",
      "map.tool.paint.disabled.unsupported-native": "native 栅格写回依赖分区图集再生成",
      "map.tool.paint.disabled.unsupported": "当前工程不支持栅格归属编辑",
      "map.tool.paint.disabled.select-target": "请先点选一个目标地块",
      "map.tool.paint.disabled.busy": "当前操作完成后才能切换地图工具",
      "map.tool.paint.disabled.ready": "绘制地块栅格归属",
      "map.tool.paint.feedback.submitting": "正在提交 {count} 个地图单元",
      "map.tool.paint.feedback.target": "目标地块 #{id} {name}，按住空格拖动可平移",
      "map.tool.paint.feedback.select-target": "先使用点选工具选择目标地块",
      "map.tool.paint.feedback.max-cells": "单次笔划最多包含 {count} 个地图单元。",
      "map.tool.paint.feedback.empty": "笔划没有覆盖可编辑的地图单元。",
      "map.tool.paint.feedback.max-runs": "单次笔划最多包含 {count} 个连续区间。",
      "map.tool.paint.feedback.success": "已将 {count} 个地图单元归属到地块 #{id}"
    },
    enUS: {
      "map.tool.paint.label": "Ownership brush",
      "map.tool.paint.description": "Assign a conservative raster stroke to the selected area",
      "map.tool.paint.disabled.unsupported-native": "Native raster write-back requires partition-atlas regeneration",
      "map.tool.paint.disabled.unsupported": "This project does not support raster ownership editing",
      "map.tool.paint.disabled.select-target": "Select a target area first",
      "map.tool.paint.disabled.busy": "Wait for the current operation before switching map tools",
      "map.tool.paint.disabled.ready": "Paint raster area ownership",
      "map.tool.paint.feedback.submitting": "Submitting {count} map cells",
      "map.tool.paint.feedback.target": "Target area #{id} {name}; hold Space and drag to pan",
      "map.tool.paint.feedback.select-target": "Use the Select tool to choose a target area first",
      "map.tool.paint.feedback.max-cells": "A single stroke can contain at most {count} map cells.",
      "map.tool.paint.feedback.empty": "The stroke does not cover any editable map cells.",
      "map.tool.paint.feedback.max-runs": "A single stroke can contain at most {count} contiguous ranges.",
      "map.tool.paint.feedback.success": "Assigned {count} map cells to area #{id}"
    }
  }
};

function localeMessages(id: CoreMapToolId): readonly LocaleMessageBundleContribution[] {
  return [
    {
      apiVersion: LOCALE_MESSAGE_BUNDLE_API_VERSION,
      id: `map-tool-${id}`,
      locale: "zh-CN",
      namespace: `map.tool.${id}`,
      messages: messages[id].zhCN
    },
    {
      apiVersion: LOCALE_MESSAGE_BUNDLE_API_VERSION,
      id: `map-tool-${id}`,
      locale: "en-US",
      namespace: `map.tool.${id}`,
      messages: messages[id].enUS
    }
  ];
}

export const coreMapToolLocaleMessages: Record<
  CoreMapToolId,
  readonly LocaleMessageBundleContribution[]
> = {
  select: localeMessages("select"),
  rules: localeMessages("rules"),
  connect: localeMessages("connect"),
  disconnect: localeMessages("disconnect"),
  block: localeMessages("block"),
  restore: localeMessages("restore"),
  paint: localeMessages("paint")
};
