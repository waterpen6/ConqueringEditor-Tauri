import { Swords } from "@lucide/vue";
import { conquestScenarioLocaleMessages } from "../../i18n/bundles/scenario";
import {
  scenarioAddArmyContextAction,
  scenarioStructureBrushContextAction,
  scenarioObjectTuningContextAction,
  scenarioArmyEffectContextAction,
  scenarioArmyEffectRemovalContextAction,
  scenarioAreaCountryContextAction,
  scenarioAreaEnabledContextAction,
  scenarioAreaAvailabilityBrushContextAction,
  scenarioCountryAllianceContextAction,
  scenarioCountryAddContextAction,
  scenarioMoveArmyContextAction,
  scenarioQuickDeleteArmyContextAction,
  scenarioIncomeBrushContextAction,
  scenarioQuickPaintContextAction
} from "../../map-context-actions";
import {
  scenarioIncomeBrushTool,
  scenarioStructureBrushTool,
  scenarioIncomeBrushCommands,
  scenarioQuickPaintCommand,
  scenarioQuickPaintTool,
  scenarioTerrainBrushTool
} from "../../map-tools";
import { coreScenarioEditors } from "../../scenario-editors/core-editors";
import { coreScenarioRules } from "../../scenario-rules";
import { scenarioLifecycleWorkspaceAction } from "../../scenario-workspace-actions";
import { defineCoreWorkspaceModule } from "./define-workspace-module";

export const conquestModule = defineCoreWorkspaceModule({
  id: "conquest",
  label: "征服",
  labelKey: "module.conquest.label",
  description: "征服剧本与规则",
  descriptionKey: "module.conquest.description",
  order: 30,
  icon: Swords,
  workspace: () =>
    import("../../components/conquest/ConquestWorkspace.vue").then((loaded) => loaded.default),
  localeMessages: conquestScenarioLocaleMessages,
  commands: [
    scenarioQuickPaintCommand("conquest"),
    ...scenarioIncomeBrushCommands("conquest")
  ],
  mapTools: [scenarioQuickPaintTool("conquest"), scenarioTerrainBrushTool("conquest"), scenarioIncomeBrushTool("conquest"), scenarioStructureBrushTool("conquest")],
  mapContextActions: [
    scenarioAreaEnabledContextAction("conquest"),
    scenarioAreaCountryContextAction("conquest"),
    scenarioCountryAllianceContextAction("conquest"),
    scenarioCountryAddContextAction("conquest"),
    scenarioQuickPaintContextAction("conquest"),
    scenarioAreaAvailabilityBrushContextAction("conquest", true),
    scenarioAreaAvailabilityBrushContextAction("conquest", false),
    scenarioIncomeBrushContextAction("conquest"),
    scenarioStructureBrushContextAction("conquest"),
    scenarioStructureBrushContextAction("conquest", true),
    scenarioObjectTuningContextAction("conquest"),
    scenarioAddArmyContextAction("conquest"),
    scenarioAddArmyContextAction("conquest", true),
    scenarioArmyEffectContextAction("conquest"),
    scenarioArmyEffectRemovalContextAction("conquest"),
    scenarioMoveArmyContextAction("conquest"),
    scenarioQuickDeleteArmyContextAction("conquest")
  ],
  scenarioEditors: coreScenarioEditors("conquest"),
  scenarioRules: coreScenarioRules("conquest"),
  scenarioWorkspaceActions: [scenarioLifecycleWorkspaceAction("conquest")],
  capabilities: [
    "workspace.conquest"
  ]
});
