 
export function runShortcutMenuAction(
  action: () => void | Promise<void>,
  close: () => void,
  reportError: (error: unknown) => void
): void {
  let result: void | Promise<void>;
  try {
    result = action();
  } catch (error) {
    try {
      reportError(error);
    } finally {
      close();
    }
    return;
  }
  if (!isPromiseLike(result)) {
    close();
    return;
  }
  void Promise.resolve(result)
    .catch(reportError)
    .finally(close);
}

function isPromiseLike(value: void | Promise<void>): value is Promise<void> {
  return Boolean(value && typeof value.then === "function");
}
