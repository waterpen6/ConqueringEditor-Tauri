import { readonly, shallowRef, type DeepReadonly, type Ref } from "vue";

export type ExtensionRuntimeIssuePhase =
  | "search-query"
  | "search-activation"
  | "module-navigation"
  | "workspace-leave"
  | "application-close"
  | "module-lifecycle-mutation"
  | "map-context-resolve"
  | "map-context-execute"
  | "scenario-workspace-action-load";

export type ExtensionRuntimeIssueReason = "failure" | "timeout";

export interface ExtensionRuntimeIssue {
  readonly id: number;
  readonly ownerId: string;
  readonly contributionId: string;
  readonly phase: ExtensionRuntimeIssuePhase;
  readonly reason: ExtensionRuntimeIssueReason;
  readonly message: string;
  readonly occurrences: number;
  readonly firstOccurredAt: string;
  readonly lastOccurredAt: string;
}

export interface ExtensionRuntimeIssueInput {
  readonly ownerId: string;
  readonly contributionId: string;
  readonly phase: ExtensionRuntimeIssuePhase;
  readonly reason: ExtensionRuntimeIssueReason;
  readonly message: string;
}

const MAX_ISSUES = 50;
const MAX_IDENTITY_LENGTH = 160;
const MAX_MESSAGE_LENGTH = 2_048;
const CONTROL_CHARACTERS = /[\u0000-\u0008\u000B\u000C\u000E-\u001F\u007F]/g;

export class ExtensionRuntimeDiagnostics {
  readonly issues: DeepReadonly<Ref<readonly ExtensionRuntimeIssue[]>>;

  private readonly issueState = shallowRef<readonly ExtensionRuntimeIssue[]>([]);
  private sequence = 0;

  constructor() {
    this.issues = readonly(this.issueState);
  }

  report(source: ExtensionRuntimeIssueInput): ExtensionRuntimeIssue {
    const normalized = normalizeIssueInput(source);
    const now = new Date().toISOString();
    const previous = this.issueState.value.find((issue) => sameIssue(issue, normalized));
    const issue = Object.freeze({
      id: previous?.id ?? ++this.sequence,
      ...normalized,
      occurrences: (previous?.occurrences ?? 0) + 1,
      firstOccurredAt: previous?.firstOccurredAt ?? now,
      lastOccurredAt: now
    });
    this.issueState.value = Object.freeze([
      ...this.issueState.value.filter((candidate) => candidate.id !== issue.id),
      issue
    ].slice(-MAX_ISSUES));
    return issue;
  }

  clear(): void {
    this.issueState.value = Object.freeze([]);
  }
}

export function runtimeErrorName(error: unknown): string {
  try {
    if (
      error
      && typeof error === "object"
      && typeof (error as { name?: unknown }).name === "string"
    ) {
      return (error as { name: string }).name;
    }
  } catch {
    
  }
  return "";
}

export function runtimeErrorMessage(error: unknown, fallback: string): string {
  try {
    const message = error && typeof error === "object"
      ? (error as { message?: unknown }).message
      : error;
    if (typeof message === "string" && message.trim()) return normalizeMessage(message);
    const rendered = String(error);
    return rendered.trim() ? normalizeMessage(rendered) : fallback;
  } catch {
    return fallback;
  }
}

function normalizeIssueInput(
  source: ExtensionRuntimeIssueInput
): Omit<
  ExtensionRuntimeIssue,
  "id" | "occurrences" | "firstOccurredAt" | "lastOccurredAt"
> {
  return {
    ownerId: normalizeIdentity(source.ownerId, "unknown-owner"),
    contributionId: normalizeIdentity(source.contributionId, "unknown-contribution"),
    phase: source.phase,
    reason: source.reason,
    message: normalizeMessage(source.message) || "Unknown extension runtime failure"
  };
}

function normalizeIdentity(value: string, fallback: string): string {
  const normalized = value.replace(CONTROL_CHARACTERS, " ").trim();
  return (normalized || fallback).slice(0, MAX_IDENTITY_LENGTH);
}

function normalizeMessage(value: string): string {
  return value.replace(CONTROL_CHARACTERS, " ").trim().slice(0, MAX_MESSAGE_LENGTH);
}

function sameIssue(
  issue: ExtensionRuntimeIssue,
  candidate: ReturnType<typeof normalizeIssueInput>
): boolean {
  return issue.ownerId === candidate.ownerId
    && issue.contributionId === candidate.contributionId
    && issue.phase === candidate.phase
    && issue.reason === candidate.reason
    && issue.message === candidate.message;
}

export const extensionRuntimeDiagnostics = new ExtensionRuntimeDiagnostics();
