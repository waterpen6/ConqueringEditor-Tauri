import { scenarioEditorLocaleMessages } from "../i18n/bundles/scenario";
import {
  validateScenarioArmiesState,
  validateScenarioConstructionState
} from "../features/scenario-objects/model";
import type { ViewportOverlayMarker } from "../rendering/viewport-overlays";
import type { ScenarioMode } from "../types/contracts";
import {
  SCENARIO_EDITOR_API_VERSION,
  type ScenarioEditorContribution,
  type ScenarioEditorValidationIssue
} from "./contracts";

export function coreScenarioEditors(
  mode: ScenarioMode
): readonly ScenarioEditorContribution[] {
  const structureNamespace = namespace(mode, "structure");
  const armiesNamespace = namespace(mode, "armies");
  return [
    {
      apiVersion: SCENARIO_EDITOR_API_VERSION,
      id: "structure",
      mode,
      label: "建筑与设施",
      labelKey: `${structureNamespace}.label`,
      description: "编辑地块建筑类型、等级与固定设施",
      descriptionKey: `${structureNamespace}.description`,
      order: 10,
      component: () =>
        import("../components/scenario/ScenarioStructureSection.vue").then(
          (loaded) => loaded.default
        ),
      validate: (state) =>
        attachMessageKeys(structureNamespace, validateScenarioConstructionState(state)),
      viewportMarkers: (scenario) =>
        Object.values(scenario.areas).flatMap((area) => {
          const markers: ViewportOverlayMarker[] = [];
          if (area.construction.kind !== "none") {
            markers.push({
              id: `construction-${area.id}`,
              areaId: area.id,
              anchor: "construction" as const,
              shape: "square" as const,
              tone: "brass" as const,
              label: `${area.construction.kind} ${area.construction.level}`,
              text: String(area.construction.level)
            });
          }
          if (area.installation !== "none") {
            markers.push({
              id: `installation-${area.id}`,
              areaId: area.id,
              anchor: "installation" as const,
              shape: "diamond" as const,
              tone: "steel" as const,
              label: area.installation,
              text: installationAbbreviation(area.installation)
            });
          }
          return markers;
        }),
      localeMessages: scenarioEditorLocaleMessages(mode, "structure"),
      capability: "scenario-object-edit"
    },
    {
      apiVersion: SCENARIO_EDITOR_API_VERSION,
      id: "armies",
      mode,
      label: "驻军",
      labelKey: `${armiesNamespace}.label`,
      description: "维护地块驻军顺序、兵种和实例覆盖数值",
      descriptionKey: `${armiesNamespace}.description`,
      order: 20,
      component: () =>
        import("../components/scenario/ScenarioArmiesSection.vue").then(
          (loaded) => loaded.default
        ),
      validate: (state, area, runtimeProfile) =>
        attachMessageKeys(armiesNamespace, validateScenarioArmiesState(state, area.countryId, runtimeProfile)),
      viewportMarkers: (scenario) =>
        Object.values(scenario.areas)
          .filter((area) => area.armies.length > 0)
          .map((area) => ({
            id: `armies-${area.id}`,
            areaId: area.id,
            anchor: "army" as const,
            shape: "circle" as const,
            tone: "crimson" as const,
            label: `${area.armies.length} armies`,
            text: String(area.armies.length)
          })),
      localeMessages: scenarioEditorLocaleMessages(mode, "armies"),
      capability: "scenario-object-edit"
    }
  ];
}

function installationAbbreviation(
  installation: "fort" | "entrenchment" | "antiaircraft" | "radar"
): string {
  if (installation === "fort") return "F";
  if (installation === "entrenchment") return "E";
  if (installation === "antiaircraft") return "AA";
  return "R";
}

function namespace(mode: ScenarioMode, id: string): string {
  return `scenario.editor.${mode}.${id}`;
}

function attachMessageKeys(
  namespacePrefix: string,
  issues: readonly ScenarioEditorValidationIssue[]
): ScenarioEditorValidationIssue[] {
  return issues.map((issue) => ({
    ...issue,
    messageKey: `${namespacePrefix}.validation.${issue.code}`
  }));
}
