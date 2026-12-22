import type {
  EditorCommandRuntime,
  InputBinding,
  InputEventContext,
  KeybindingConflict
} from "./contracts";
import type { EditorCommandRegistry } from "./registry";

export interface InputDispatchResult {
  matched: boolean;
  executed: boolean;
  conflict?: KeybindingConflict;
}

export async function dispatchInputBinding(
  registry: EditorCommandRegistry,
  binding: InputBinding,
  eventContext: InputEventContext,
  runtime: EditorCommandRuntime
): Promise<InputDispatchResult> {
  const resolution = registry.keybindings.resolve(binding, eventContext);
  if (resolution.conflict) {
    return { matched: true, executed: false, conflict: resolution.conflict };
  }
  if (!resolution.commandId) return { matched: false, executed: false };
  return {
    matched: true,
    executed: await registry.execute(resolution.commandId, runtime)
  };
}

