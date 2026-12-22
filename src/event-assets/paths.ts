import type { EventAssetSlotContribution } from "./contracts";

const WINDOWS_RESERVED_NAME = /^(?:con|prn|aux|nul|com[1-9]|lpt[1-9])$/i;
const UNSAFE_FILE_CHARACTERS = /[<>:"/\\|?*\u0000-\u001F\u007F]+/g;

export function allocateEventAssetTargetPath(
  sourcePath: string,
  slot: EventAssetSlotContribution,
  existingPaths: readonly string[]
): string {
  const sourceName = sourcePath.split(/[\\/]/).at(-1)?.trim() ?? "";
  const separator = sourceName.lastIndexOf(".");
  const rawExtension = separator > 0 ? sourceName.slice(separator + 1).toLowerCase() : "";
  if (!slot.extensions.includes(rawExtension)) {
    throw new Error(`${slot.label}不支持 .${rawExtension || "未知"} 文件。`);
  }
  let stem = sourceName
    .slice(0, separator)
    .normalize("NFKC")
    .replace(UNSAFE_FILE_CHARACTERS, "-")
    .replace(/\s+/g, "-")
    .replace(/[. -]+$/g, "")
    .replace(/^[. -]+/g, "")
    .slice(0, 96);
  if (!stem) stem = "asset";
  if (WINDOWS_RESERVED_NAME.test(stem)) stem = `asset-${stem.toLowerCase()}`;

  const occupied = new Set(existingPaths.map((path) => path.toLocaleLowerCase("en-US")));
  const candidate = (suffix = "") =>
    `${slot.targetDirectory}/${stem}${suffix}.${rawExtension}`;
  let target = candidate();
  let index = 2;
  while (occupied.has(target.toLocaleLowerCase("en-US"))) {
    target = candidate(`-${index}`);
    index += 1;
  }
  return target;
}
