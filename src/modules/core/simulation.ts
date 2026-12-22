import { FlaskConical } from "@lucide/vue";
import { simulationLocaleMessages } from "../../simulation/locale";
import { defineCoreWorkspaceModule } from "./define-workspace-module";

export const simulationModule = defineCoreWorkspaceModule({
  id: "simulation",
  label: "沙盘推演",
  labelKey: "simulation.module.label",
  description: "真实引擎批量推演与平衡性分析",
  descriptionKey: "simulation.module.description",
  order: 84,
  icon: FlaskConical,
  workspace: () =>
    import("../../simulation/SimulationWorkspace.vue").then((loaded) => loaded.default),
  localeMessages: simulationLocaleMessages,
  capabilities: ["workspace.simulation", "simulation.remake-engine-v1"]
});
