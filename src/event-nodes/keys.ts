import type { EventNodeKind } from "./contracts";

export function eventNodeNamespace(kind: EventNodeKind, type: string): string {
  return `events.node.${kind}.${eventMessageSegment(type)}`;
}

export function eventMessageSegment(value: string): string {
  const segment = value
    .replace(/([a-z0-9])([A-Z])/g, "$1-$2")
    .replace(/^-/, "negative-")
    .replace(/[^A-Za-z0-9-]+/g, "-")
    .replace(/^-+|-+$/g, "")
    .toLowerCase();
  return /^[a-z]/.test(segment) ? segment : `value-${segment || "empty"}`;
}
