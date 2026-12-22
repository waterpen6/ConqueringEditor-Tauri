import { computed, ref, toRaw, watch, type Ref } from "vue";
import { appLogger } from "../../services/app-logger";

interface QueueOptions {
  priority?: "idle";
  blocking?: boolean;
  kind?: string;
  history?: "none";
  failureMessage?: () => { message: string } | null | undefined;
  validationRejected?: () => boolean;
}

export interface WriteObserverEntry {
  canStage?: boolean;
  start?(): boolean;
  retain?(): void;
  setStagedActive?(active: boolean): void;
  supersede?(): void;
  finish(result: unknown, failed: boolean): void;
}
export type WriteObserver = (kind: string | undefined, args: readonly unknown[], options: QueueOptions) => WriteObserverEntry | void;

interface PendingWrite {
  options: QueueOptions;
  run(): Promise<void>;
}

class RejectedEdit extends Error {}


function snapshot<T>(value: T): T {
  if (value === null || typeof value !== "object") return value;
  const raw = toRaw(value);
  if (Array.isArray(raw)) return raw.map(snapshot) as T;
  if (Object.getPrototypeOf(raw) === Object.prototype || Object.getPrototypeOf(raw) === null) {
    return Object.fromEntries(Object.entries(raw).map(([key, entry]) => [key, snapshot(entry)])) as T;
  }
  return structuredClone(raw);
}

export function createWorkspaceWriteQueue(
  busyAction: Ref<string | null>, session: Ref<number>,
  stageEdit: (kind: string | undefined, args: readonly unknown[]) => boolean = () => false,
  globalFailure?: () => { message: string } | null
) {
  const pendingCount = ref(0);
  const stagedCount = ref(0);
  const stagedRedoCount = ref(0);
  const stagedError = ref("");
  const validationBlocked = ref(false);
  const editRevision = ref(0);
  type StagedWrite = { generation: number; kind?: string; args: unknown[]; createdAt: number; observed: WriteObserverEntry | void; run(): Promise<void> };
  const staged: StagedWrite[] = [];
  const undone: StagedWrite[] = [];
  let committing: Promise<void> | null = null;
  const runningInBackground = ref(false);
  const pending: PendingWrite[] = [];
  const waiters = new Set<() => void>();
  let draining = false;
  let lastYield = -Infinity;
  let observer: WriteObserver | undefined;
  const interactionBusyAction = computed({
    get: () => runningInBackground.value ? null : busyAction.value,
    set: (value: string | null) => { busyAction.value = value; }
  });

  async function waitUntilIdle(): Promise<void> {
    while (busyAction.value) {
      await new Promise<void>(resolve => {
        const stop = watch(busyAction, value => { if (!value) { stop(); resolve(); } });
      });
    }
  }

  async function drain(): Promise<void> {
    if (draining) return;
    draining = true;
    try {
      await Promise.resolve();
      while (pending.length) {
        
        if (performance.now() - lastYield >= 8) {
          await new Promise<void>(resolve => setTimeout(resolve, 0));
          lastYield = performance.now();
        }
        while (busyAction.value) await waitUntilIdle();
        
        
        const index = pending.findIndex(write => write.options.priority !== "idle");
        const write = pending.splice(index < 0 ? 0 : index, 1)[0]!;
        runningInBackground.value = !write.options.blocking;
        try { await write.run(); }
        finally {
          runningInBackground.value = false;
          pendingCount.value -= 1;
        }
      }
    } finally {
      draining = false;
      for (const resolve of waiters) resolve();
      waiters.clear();
    }
  }

  function defer<Args extends unknown[], Result>(
    action: (...args: Args) => Promise<Result>, canceled: Result, options: QueueOptions = {}
  ) {
    return (...args: Args): Promise<Result> => {
      const generation = session.value;
      const captured = snapshot(args);
      let reportedFailure = "";
      
      
      
      if (!committing && stageEdit(options.kind, captured)
        && (options.kind === "putScenarioCountry" || options.kind === "replaceCountryProfiles")) {
        for (let i = staged.length - 1; i >= 0; --i) {
          const previous = staged[i]!;
          if (previous.generation !== generation || Date.now() - previous.createdAt > 500
            || (previous.kind !== "putScenarioCountry" && previous.kind !== "replaceCountryProfiles")) break;
          if (previous.kind !== options.kind || (options.kind === "putScenarioCountry"
            && (previous.args[0] !== captured[0] || previous.args[2] !== captured[2]))) continue;
          if (!previous.observed?.supersede) break;
          previous.observed.supersede();
          staged.splice(i, 1);
          break;
        }
      }
      const observed = observer?.(options.kind, captured, options);
      const deferred = options.priority !== "idle" && options.history !== "none"
        && (canceled === false || canceled === undefined)
        && observed?.canStage !== false
        && stageEdit(options.kind, captured);
      const enqueue = (retainOnFailure: boolean): Promise<Result> => {
        pendingCount.value += 1;
        const result = new Promise<Result>((resolve, reject) => {
        pending.push({ options, run: async () => {
          let finished = false;
          const finish = (value: Result, failed: boolean) => {
            if (finished) return;
            finished = true;
            observed?.finish(value, failed);
          };
          try {
            
            if (session.value !== generation || observed?.start?.() === false) {
              if (retainOnFailure) throw new Error("编辑目标或工程会话已变化，待保存修改已保留，未写入其他工程。");
              finish(canceled, true);
              resolve(canceled);
              return;
            }
            const previousLocal = retainOnFailure ? options.failureMessage?.() : null;
            const previousGlobal = retainOnFailure ? globalFailure?.() : null;
            const value = await action(...captured);
            if (retainOnFailure && value === false) {
              const local = options.failureMessage?.();
              const global = globalFailure?.();
              const reason = (local !== previousLocal && local?.message)
                || (global !== previousGlobal && global?.message);
              const gameplay = options.kind === "replaceGameplayRules" || options.kind === "setGameplayCardCosts";
              const label = gameplay ? "玩法规则未保存" : "修改未保存";
              const message = reason || `${label}，草稿已保留。请检查最近的修改后重新保存。`;
              if (options.validationRejected?.()) throw new RejectedEdit(message);
              throw new Error(message);
            }
            finish(value, false);
            reportedFailure = "";
            resolve(value);
          } catch (error) {
            if (retainOnFailure) observed?.retain?.();
            else finish(canceled, true);
            const message = error instanceof Error ? error.message : String(error);
            if (message !== reportedFailure) {
              reportedFailure = message;
              appLogger.error("workspace.write-queue", "写入操作未完成，保留原始编辑等待恢复", error,
                { kind: options.kind ?? null, session: generation, currentSession: session.value,
                  staged: retainOnFailure, pendingCount: pendingCount.value });
            }
            reject(error);
          }
        } });
        });
        void drain();
        return result;
      };
      if (deferred) {
        if (options.kind !== "undo" && options.kind !== "redo") {
          undone.length = 0;
          stagedRedoCount.value = 0;
        }
        staged.push({ generation, kind: options.kind, args: captured, createdAt: Date.now(), observed,
          run: async () => { await enqueue(true); } });
        stagedCount.value = staged.length;
        editRevision.value += 1;
        
        return Promise.resolve((canceled === false ? true : undefined) as Result);
      }
      
      
      if (staged.length && options.history !== "none" && options.priority !== "idle") {
        return commitStaged().then(() => enqueue(false));
      }
      return enqueue(false);
    };
  }

  function commitStaged(): Promise<void> {
    if (committing) return committing;
    const batch = staged.slice();
    if (!batch.length) return Promise.resolve();
    stagedError.value = "";
    validationBlocked.value = false;
    committing = (async () => {
      for (const [index, entry] of batch.entries()) {
        if (entry.generation !== session.value) throw new Error("工程会话已变化，已停止写入。未保存的修改仍保留。");
        try {
          await entry.run();
        } catch (error) {
          
          
          const next = batch[index + 1];
          if (!(error instanceof RejectedEdit) || entry.kind !== "replaceGameplayRules"
            || next?.kind !== entry.kind || next.generation !== session.value
            || !entry.observed?.supersede || entry.args[1] || next.args[1]
            || entry.args[2] === undefined || next.args[2] === undefined
            || JSON.stringify(entry.args[0]) !== JSON.stringify(next.args[2])) throw error;
          next.args[2] = entry.args[2];
          entry.observed.supersede();
        }
        staged.splice(staged.indexOf(entry), 1);
        stagedCount.value = staged.length;
      }
    })().catch(error => {
      validationBlocked.value = error instanceof RejectedEdit;
      stagedError.value = error instanceof Error ? error.message : String(error);
      throw error;
    }).finally(() => { committing = null; });
    return committing;
  }

  function undoStaged(): boolean {
    const entry = staged.at(-1);
    if (committing || !entry?.observed?.setStagedActive || entry.generation !== session.value) return false;
    staged.pop();
    undone.push(entry);
    entry.observed.setStagedActive(false);
    stagedCount.value = staged.length;
    stagedRedoCount.value = undone.length;
    editRevision.value += 1;
    if (!staged.length) {
      stagedError.value = "";
      validationBlocked.value = false;
    }
    return true;
  }

  function redoStaged(): boolean {
    const entry = undone.at(-1);
    if (committing || !entry?.observed?.setStagedActive || entry.generation !== session.value) return false;
    undone.pop();
    staged.push(entry);
    entry.observed.setStagedActive(true);
    stagedCount.value = staged.length;
    stagedRedoCount.value = undone.length;
    editRevision.value += 1;
    return true;
  }

  async function flush(): Promise<void> {
    while (pendingCount.value) await new Promise<void>(resolve => waiters.add(resolve));
  }

  return { defer, flush, commitStaged, undoStaged, redoStaged, stagedCount, stagedRedoCount, stagedError, validationBlocked, editRevision, pendingCount, interactionBusyAction,
    observe: (value: WriteObserver) => { observer = value; } };
}

export type WorkspaceWriteQueue = ReturnType<typeof createWorkspaceWriteQueue>;
