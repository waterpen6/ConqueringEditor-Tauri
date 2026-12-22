import type { CanonicalScenario, ScenarioRuntimeIdentityReport } from '../types/contracts';

export function scenarioCreationReady(report: ScenarioRuntimeIdentityReport | null | undefined): boolean {
  return (report?.creationReady ?? report?.lifecycleReady) === true;
}

export function scenarioLifecycleTargetReady(
  report: ScenarioRuntimeIdentityReport | null | undefined,
  scenario: Pick<CanonicalScenario, 'fileName' | 'mode'> | null | undefined
): boolean {
  if (!report || !scenario) return false;
  const matches = report.entries.filter(entry => entry.scenarioFileName.toLowerCase() === scenario.fileName.toLowerCase());
  const target = matches[0];
  if (matches.length !== 1 || target?.mode !== scenario.mode || target.status !== 'verified' || target.blockers?.length) return false;
  return !report.entries.some(other => other !== target && (
    (other.status === 'blocked' && !other.runtimeFileNames?.length)
    || (other.runtimeFileNames ?? []).some(name => (target.runtimeFileNames ?? []).some(owned => owned.toLowerCase() === name.toLowerCase()))
  ));
}
