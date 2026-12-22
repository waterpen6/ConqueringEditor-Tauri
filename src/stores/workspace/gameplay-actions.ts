import type { WorkspaceCore } from "./core";
import type { GameplayRules, GameplayIconUpload, ResourceAmount } from "../../types/gameplay-rules";
import { withCardResourceCosts } from '../../features/cards/resource-costs';
import { applyGameplayRuleEdits } from '../../features/gameplay/rule-edits';
import { executeEditorCommand } from "../../services/tauri-client";
import { commandErrorMessage } from "../../i18n/command-error";

export function createGameplayActions(core: WorkspaceCore) {
  let validationRejected = false;
  let failure: ReturnType<typeof commandErrorMessage> | null = null;
  async function replaceGameplayRules(project: GameplayRules, icon?: GameplayIconUpload, baseline?: GameplayRules | null): Promise<boolean> {
    validationRejected = false;
    failure = null;
    const current = core.summary.value;
    if (!current) return false;
    try {
      if (baseline !== undefined) project = applyGameplayRuleEdits(core.gameplayRules.value, baseline, project, true);
      const result = await executeEditorCommand(current.revision, { type: "replaceGameplayRules", project, icon });
      core.applyChangeSet(result.value);
      core.deployPlan.value = null;
      return true;
    } catch (error) {
      validationRejected = typeof error === "object" && error !== null && "code" in error
        && error.code === "INVALID_GAMEPLAY_RULES";
      failure = commandErrorMessage(error);
      
      
      if (!validationRejected) core.setGlobalError(failure);
      return false;
    }
  }
  async function setGameplayCardCosts(country: string, cardId: number, costs: ResourceAmount[] | null): Promise<boolean> {
    return replaceGameplayRules(withCardResourceCosts(core.gameplayRules.value, country, cardId, costs));
  }
  return { replaceGameplayRules, setGameplayCardCosts, gameplayFailure: () => failure,
    gameplayValidationRejected: () => validationRejected };
}
