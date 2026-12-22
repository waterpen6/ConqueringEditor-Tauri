
export function isCustomAlliance(code: string): boolean {
  return /^x[0-9a-f]{6}$/u.test(code);
}

export function isNumericAlliance(code: string): boolean {
  return /^(?:0|[1-9][0-9]*)$/u.test(code) && Number(code) <= 2147483647;
}

export function isFactionAlliance(code: string): boolean {
  return (/^[a-z]$/u.test(code) && code !== "d" && code !== "n") || isCustomAlliance(code)
    || (isNumericAlliance(code) && !["0", "4", "14", "93"].includes(code));
}

export function customAllianceCode(color: string): string {
  return /^#[0-9a-f]{6}$/iu.test(color) ? `x${color.slice(1).toLowerCase()}` : "";
}

export function allianceDisplayLabel(code: string): string {
  if (["n", "d", "4", "14", "93"].includes(code)) return "中立区";
  return isCustomAlliance(code) ? `阵营 #${code.slice(1).toUpperCase()}` : `阵营 ${code.toUpperCase()}`;
}
