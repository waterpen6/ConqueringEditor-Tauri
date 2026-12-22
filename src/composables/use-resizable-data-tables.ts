const STORAGE_KEY = "conquest-editor-table-columns-v1";
const MIN_COLUMN_WIDTH = 56;
const MAX_COLUMN_WIDTH = 720;
const KEYBOARD_STEP = 8;

interface ResizeTableOptions {
  readonly documentRef?: Document;
  readonly windowRef?: Window;
  readonly storage?: Storage | null;
}

interface TableState {
  readonly root: HTMLElement;
  readonly header: HTMLElement;
  readonly columns: HTMLElement[];
  readonly handles: HTMLButtonElement[];
  readonly key: string;
  widths: number[];
}

interface ActiveResize {
  readonly table: TableState;
  readonly columnIndex: number;
  readonly startWidth: number;
  readonly startX: number;
}

export interface ResizableDataTableController {
  mount(): void;
  destroy(): void;
}

export function createResizableDataTableController(
  options: ResizeTableOptions = {}
): ResizableDataTableController {
  const documentRef = options.documentRef ?? (typeof document !== "undefined" ? document : null);
  const windowRef = options.windowRef ?? (typeof window !== "undefined" ? window : null);
  const storage = options.storage ?? resolveStorage(windowRef);
  const preferences = readPreferences(storage);
  const tables = new Map<HTMLElement, TableState>();
  let activeResize: ActiveResize | null = null;
  let observer: MutationObserver | null = null;
  let applyFrame: number | ReturnType<typeof setTimeout> = 0;
  let mounted = false;

  function mount(): void {
    if (mounted || !documentRef) return;
    mounted = true;
    documentRef.addEventListener("pointerdown", onPointerDown, true);
    documentRef.addEventListener("pointermove", onPointerMove, true);
    documentRef.addEventListener("pointerup", onPointerUp, true);
    documentRef.addEventListener("pointercancel", onPointerCancel, true);
    documentRef.addEventListener("keydown", onKeyDown, true);
    documentRef.addEventListener("dblclick", onDoubleClick, true);
    if (windowRef && typeof MutationObserver !== "undefined" && documentRef.documentElement) {
      observer = new MutationObserver(scheduleApply);
      observer.observe(documentRef.documentElement, {
        childList: true,
        characterData: true,
        subtree: true
      });
    }
    scheduleApply();
  }

  function destroy(): void {
    if (!mounted) return;
    mounted = false;
    stopActiveResize(false);
    documentRef?.removeEventListener("pointerdown", onPointerDown, true);
    documentRef?.removeEventListener("pointermove", onPointerMove, true);
    documentRef?.removeEventListener("pointerup", onPointerUp, true);
    documentRef?.removeEventListener("pointercancel", onPointerCancel, true);
    documentRef?.removeEventListener("keydown", onKeyDown, true);
    documentRef?.removeEventListener("dblclick", onDoubleClick, true);
    observer?.disconnect();
    observer = null;
    cancelApply();
    for (const table of tables.values()) disposeTable(table);
    tables.clear();
  }

  function scheduleApply(): void {
    if (applyFrame || !windowRef) return;
    if (typeof windowRef.requestAnimationFrame === "function") {
      applyFrame = windowRef.requestAnimationFrame(applyTables);
    } else {
      applyFrame = windowRef.setTimeout(applyTables, 0);
    }
  }

  function cancelApply(): void {
    if (!applyFrame || !windowRef) return;
    if (typeof windowRef.cancelAnimationFrame === "function") {
      windowRef.cancelAnimationFrame(applyFrame as number);
    } else {
      windowRef.clearTimeout(applyFrame as number);
    }
    applyFrame = 0;
  }

  function applyTables(): void {
    applyFrame = 0;
    if (!documentRef) return;
    const roots = [...documentRef.querySelectorAll<HTMLElement>("[data-resizable-table]")];
    const live = new Set(roots);
    for (const [root, table] of tables) {
      if (!live.has(root) || !isStateCurrent(table)) {
        disposeTable(table);
        tables.delete(root);
      }
    }
    for (const root of roots) {
      const existing = tables.get(root);
      if (existing) {
        syncHandleLabels(existing);
        continue;
      }
      const table = createTableState(root);
      if (table) tables.set(root, table);
    }
  }

  function createTableState(root: HTMLElement): TableState | null {
    const header = findHeader(root);
    if (!header) return null;
    const columns = [...header.children].filter(
      (child): child is HTMLElement => child instanceof HTMLElement && !child.matches("[data-column-resize]")
    );
    if (columns.length < 2) return null;
    const key = root.dataset.resizableTable?.trim();
    if (!key || !/^[a-z0-9][a-z0-9._-]{0,127}$/i.test(key)) return null;
    const handles = columns.map((column, index) => createHandle(column, index));
    const stored = preferences[key];
    let storedIsValid = false;
    let widths: number[];
    if (isValidWidths(stored, columns.length)) {
      storedIsValid = true;
      widths = stored.map(clampWidth);
    } else {
      widths = readInitialWidths(root, header, columns);
    }
    const table: TableState = { root, header, columns, handles, key, widths };
    if (storedIsValid) applyWidths(table, widths);
    else syncHandleValues(table);
    return table;
  }

  function isStateCurrent(table: TableState): boolean {
    const header = findHeader(table.root);
    if (header !== table.header || !table.root.isConnected) return false;
    const columns = [...header.children].filter(
      (child) => child instanceof HTMLElement && !child.matches("[data-column-resize]")
    );
    return columns.length === table.columns.length
      && columns.every((column, index) => column === table.columns[index])
      && table.handles.every((handle) => handle.isConnected);
  }

  function createHandle(column: HTMLElement, index: number): HTMLButtonElement {
    const handle = documentRef!.createElement("button");
    handle.type = "button";
    handle.className = "data-column-resize";
    handle.dataset.columnResize = String(index);
    handle.setAttribute("aria-grabbed", "false");
    handle.setAttribute("aria-valuemin", String(MIN_COLUMN_WIDTH));
    handle.setAttribute("aria-valuemax", String(MAX_COLUMN_WIDTH));
    column.appendChild(handle);
    return handle;
  }

  function findHeader(root: HTMLElement): HTMLElement | null {
    if (root instanceof HTMLTableElement) return root.querySelector("thead tr");
    return root.querySelector<HTMLElement>("[data-resizable-table-header]")
      ?? root.querySelector<HTMLElement>("[role='row']");
  }

  function readInitialWidths(root: HTMLElement, header: HTMLElement, columns: HTMLElement[]): number[] {
    const template = windowRef?.getComputedStyle(header).gridTemplateColumns ?? "";
    const parsed = [...template.matchAll(/(-?\d+(?:\.\d+)?)px/g)].map((match) => Number(match[1]));
    if (isValidWidths(parsed, columns.length)) return parsed.map(clampWidth);
    const available = root.clientWidth > 0 ? root.clientWidth : 0;
    const fallback = columns.map((column) => column.getBoundingClientRect().width || 120);
    if (available > 0 && fallback.every((width) => width <= 1)) {
      return columns.map(() => Math.max(MIN_COLUMN_WIDTH, available / columns.length));
    }
    return fallback.map(clampWidth);
  }

  function onPointerDown(event: PointerEvent): void {
    const handle = getHandle(event.target);
    if (!handle || event.button !== 0) return;
    const table = findTable(handle);
    const index = Number(handle.dataset.columnResize);
    if (!table || !Number.isInteger(index) || index < 0 || index >= table.widths.length) return;
    const startWidth = table.widths[index];
    if (startWidth === undefined) return;
    event.preventDefault();
    stopActiveResize(false);
    handle.focus();
    activeResize = {
      table,
      columnIndex: index,
      startWidth,
      startX: event.clientX
    };
    handle.setAttribute("aria-grabbed", "true");
    documentRef?.body.classList.add("is-resizing-data-column");
  }

  function onPointerMove(event: PointerEvent): void {
    if (!activeResize) return;
    event.preventDefault();
    const { table, columnIndex, startWidth, startX } = activeResize;
    const widths = [...table.widths];
    widths[columnIndex] = clampWidth(startWidth + event.clientX - startX);
    applyWidths(table, widths);
  }

  function onPointerUp(event: PointerEvent): void {
    if (!activeResize) return;
    event.preventDefault();
    stopActiveResize(true);
  }

  function onPointerCancel(): void {
    stopActiveResize(false);
  }

  function stopActiveResize(persist: boolean): void {
    if (!activeResize) return;
    const table = activeResize.table;
    const index = activeResize.columnIndex;
    const handle = table.handles[index];
    activeResize = null;
    handle?.setAttribute("aria-grabbed", "false");
    documentRef?.body.classList.remove("is-resizing-data-column");
    if (persist) persistWidths(table);
  }

  function onKeyDown(event: KeyboardEvent): void {
    const handle = getHandle(event.target);
    if (!handle) return;
    const table = findTable(handle);
    const index = Number(handle.dataset.columnResize);
    if (!table || !Number.isInteger(index) || index < 0 || index >= table.widths.length) return;
    if (event.key === "Home") {
      event.preventDefault();
      resetTable(table);
      return;
    }
    if (event.key !== "ArrowLeft" && event.key !== "ArrowRight") return;
    const currentWidth = table.widths[index];
    if (currentWidth === undefined) return;
    event.preventDefault();
    const widths = [...table.widths];
    const step = event.shiftKey ? KEYBOARD_STEP * 3 : KEYBOARD_STEP;
    widths[index] = clampWidth(currentWidth + (event.key === "ArrowRight" ? step : -step));
    applyWidths(table, widths);
    persistWidths(table);
  }

  function onDoubleClick(event: MouseEvent): void {
    const handle = getHandle(event.target);
    if (!handle) return;
    const table = findTable(handle);
    if (!table) return;
    event.preventDefault();
    resetTable(table);
  }

  function resetTable(table: TableState): void {
    delete preferences[table.key];
    writePreferences(storage, preferences);
    table.root.style.removeProperty("--user-table-columns");
    table.root.querySelector("colgroup[data-resizable-columns]")?.remove();
    table.widths = readInitialWidths(table.root, table.header, table.columns);
    syncHandleValues(table);
  }

  function persistWidths(table: TableState): void {
    preferences[table.key] = table.widths.map(roundWidth);
    writePreferences(storage, preferences);
  }

  function applyWidths(table: TableState, widths: readonly number[]): void {
    if (!isValidWidths(widths, table.columns.length)) return;
    table.widths = widths.map(clampWidth);
    table.root.style.setProperty("--user-table-columns", table.widths.map((width) => `${roundWidth(width)}px`).join(" "));
    if (table.root instanceof HTMLTableElement) {
      let colgroup = table.root.querySelector<HTMLElement>("colgroup[data-resizable-columns]");
      if (!colgroup) {
        colgroup = documentRef!.createElement("colgroup");
        colgroup.dataset.resizableColumns = "true";
        table.root.prepend(colgroup);
      }
      while (colgroup.children.length < table.widths.length) colgroup.appendChild(documentRef!.createElement("col"));
      table.widths.forEach((width, index) => {
        const column = colgroup!.children[index] as HTMLElement;
        column.style.width = `${roundWidth(width)}px`;
      });
    }
    syncHandleValues(table);
  }

  function syncHandleValues(table: TableState): void {
    table.handles.forEach((handle, index) => {
      const width = table.widths[index];
      if (width !== undefined) handle.setAttribute("aria-valuenow", String(roundWidth(width)));
    });
    syncHandleLabels(table);
  }

  function syncHandleLabels(table: TableState): void {
    const chinese = documentRef?.documentElement.lang.toLowerCase().startsWith("zh");
    table.handles.forEach((handle, index) => {
      const column = table.columns[index];
      const text = column?.textContent?.trim()
        || (chinese ? `第 ${index + 1} 列` : `column ${index + 1}`);
      const label = chinese ? `调整“${text}”列宽` : `Resize the “${text}” column`;
      handle.setAttribute("aria-label", label);
      handle.title = label;
    });
  }

  function disposeTable(table: TableState): void {
    table.handles.forEach((handle) => handle.remove());
    table.root.style.removeProperty("--user-table-columns");
    table.root.querySelector("colgroup[data-resizable-columns]")?.remove();
  }

  function getHandle(target: EventTarget | null): HTMLButtonElement | null {
    return target instanceof HTMLElement ? target.closest<HTMLButtonElement>("[data-column-resize]") : null;
  }

  function findTable(handle: HTMLElement): TableState | null {
    for (const table of tables.values()) {
      if (table.handles.includes(handle as HTMLButtonElement)) return table;
    }
    return null;
  }

  return { mount, destroy };
}

function resolveStorage(windowRef: Window | null): Storage | null {
  try {
    return windowRef?.localStorage ?? null;
  } catch {
    return null;
  }
}

function readPreferences(storage: Storage | null): Record<string, number[]> {
  if (!storage) return {};
  try {
    const parsed: unknown = JSON.parse(storage.getItem(STORAGE_KEY) ?? "{}");
    if (!parsed || typeof parsed !== "object" || Array.isArray(parsed)) return {};
    const preferences: Record<string, number[]> = {};
    for (const [key, value] of Object.entries(parsed)) {
      if (
        /^[a-z0-9][a-z0-9._-]{0,127}$/i.test(key)
        && Array.isArray(value)
        && isValidWidths(value, value.length)
      ) {
        preferences[key] = value;
      }
    }
    return preferences;
  } catch {
    return {};
  }
}

function writePreferences(storage: Storage | null, preferences: Record<string, number[]>): void {
  if (!storage) return;
  try {
    storage.setItem(STORAGE_KEY, JSON.stringify(preferences));
  } catch {
    
  }
}

function isValidWidths(value: unknown, count: number): value is number[] {
  return Array.isArray(value)
    && value.length === count
    && value.every((width) => typeof width === "number" && Number.isFinite(width) && width > 0);
}

function clampWidth(value: number): number {
  return Math.max(MIN_COLUMN_WIDTH, Math.min(MAX_COLUMN_WIDTH, Number(value) || MIN_COLUMN_WIDTH));
}

function roundWidth(value: number): number {
  return Math.round(value * 10) / 10;
}
