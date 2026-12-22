import { runWorkspaceCommand } from "./tauri-client";

export interface ModReleaseView {
  etag: string;
  recordError: string | null;
  modId: string | null;
  applicationId: string | null;
  versionName: string;
  nextVersionCode: number;
  lastVersionCode: number | null;
  certificateSha256: string | null;
  signingStatus: "pending" | "ready" | "missingOrChanged";
  contentFingerprint: string;
  compatibilityReviewRequired: boolean;
  directory: string;
  backupPath: string | null;
}

export type ModReleaseAction =
  | { action: "inspect" | "initialize" | "fork" }
  | { action: "update"; versionName: string; nextVersionCode: number; reviewedContent: string | null }
  | { action: "backup" | "restore"; path: string; password: string }
  | { action: "adopt"; packageName: string; versionName: string; nextVersionCode: number;
      keystorePath: string; alias: string; storePassword: string; keyPassword: string };

export async function manageModRelease(revision: number, rootPath: string, expectedEtag: string,
  environmentRoot: string | null, change: ModReleaseAction): Promise<ModReleaseView> {
  const response = await runWorkspaceCommand<{
    rootPath: string; expectedEtag: string; environmentRoot: string | null; change: ModReleaseAction;
  }, ModReleaseView>("manage_mod_release", revision, { rootPath, expectedEtag, environmentRoot, change });
  return response.value;
}
