const BLOCKING_BUSY_ACTIONS = new Set([
  "open",
  "import",
  "export",
  "apply-deploy",
  "apply-map-replacement",
  "manage-project-map",
  "autoload-module-map",
  "export-project-map",
  "export-imported-map",
  "restore-project-session",
  "import-scenario-catalog"
]);



const BLOCKING_BACKGROUND_OPERATION_PREFIXES = [
  "open-",
  "import-",
  "build-",
  "apply-deploy-",
  "replace-project-map-",
  "export-project-map-",
  "export-imported-map-",
  "restore-project-session-",
  "import-scenario-catalog-"
];

export function shouldBlockWorkspaceInteraction(
  busyAction: string | null | undefined,
  backgroundOperationId?: string | null
): boolean {
  if (busyAction && BLOCKING_BUSY_ACTIONS.has(busyAction)) return true;
  if (!backgroundOperationId) return false;
  return BLOCKING_BACKGROUND_OPERATION_PREFIXES.some((prefix) =>
    backgroundOperationId.startsWith(prefix)
  );
}
