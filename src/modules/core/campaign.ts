import { BookOpenText } from "@lucide/vue";
import { coreCampaignWorkspaceViews } from "../../campaign-views";
import { battleEntryAtlasLocaleMessages } from "../../i18n/bundles/battle-entry-atlases";
import { campaignPresentationLocaleMessages } from "../../i18n/bundles/campaign-presentation";
import { campaignDialogueLocaleMessages } from "../../i18n/bundles/campaign-dialogues";
import { campaignScenarioLocaleMessages } from "../../i18n/bundles/scenario";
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
import {
  battleEntryAtlasesExporter,
  battlePresentationExporter
} from "../../managed-resource-exporters";
import { coreScenarioEditors } from "../../scenario-editors/core-editors";
import { coreScenarioRules } from "../../scenario-rules";
import { scenarioLifecycleWorkspaceAction } from "../../scenario-workspace-actions";
import { campaignEntitySearchProvider } from "../../search-providers";
import { defineCoreWorkspaceModule } from "./define-workspace-module";

export const campaignModule = defineCoreWorkspaceModule({
  id: "campaign",
  label: "战役",
  labelKey: "module.campaign.label",
  description: "总览、对话与战役界面",
  descriptionKey: "module.campaign.description",
  order: 20,
  icon: BookOpenText,
  workspace: () =>
    import("../../components/campaign/CampaignWorkspace.vue").then((loaded) => loaded.default),
  localeMessages: [
    ...campaignScenarioLocaleMessages,
    ...campaignDialogueLocaleMessages,
    ...campaignPresentationLocaleMessages,
    ...battleEntryAtlasLocaleMessages
  ],
  commands: [
    scenarioQuickPaintCommand("campaign"),
    ...scenarioIncomeBrushCommands("campaign")
  ],
  mapTools: [scenarioQuickPaintTool("battle"), scenarioTerrainBrushTool("battle"), scenarioIncomeBrushTool("battle"), scenarioStructureBrushTool("battle")],
  mapContextActions: [
    scenarioAreaEnabledContextAction("battle"),
    scenarioAreaCountryContextAction("battle"),
    scenarioCountryAllianceContextAction("battle"),
    scenarioCountryAddContextAction("battle"),
    scenarioQuickPaintContextAction("battle"),
    scenarioAreaAvailabilityBrushContextAction("battle", true),
    scenarioAreaAvailabilityBrushContextAction("battle", false),
    scenarioIncomeBrushContextAction("battle"),
    scenarioStructureBrushContextAction("battle"),
    scenarioStructureBrushContextAction("battle", true),
    scenarioObjectTuningContextAction("battle"),
    scenarioAddArmyContextAction("battle"),
    scenarioAddArmyContextAction("battle", true),
    scenarioArmyEffectContextAction("battle"),
    scenarioArmyEffectRemovalContextAction("battle"),
    scenarioMoveArmyContextAction("battle"),
    scenarioQuickDeleteArmyContextAction("battle")
  ],
  scenarioEditors: coreScenarioEditors("battle"),
  scenarioRules: coreScenarioRules("battle"),
  scenarioWorkspaceActions: [scenarioLifecycleWorkspaceAction("battle")],
  managedResourceExporters: [battlePresentationExporter, battleEntryAtlasesExporter],
  searchProviders: [campaignEntitySearchProvider],
  campaignViews: coreCampaignWorkspaceViews,
  capabilities: [
    "workspace.campaign",
    "workspace.campaign.dialogues",
    "workspace.campaign.presentation",
    "workspace.campaign.entry-atlases",
    "search.campaign-presentation.v1"
  ]
});
