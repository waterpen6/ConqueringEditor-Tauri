export * from "./contracts";
export * from "./core-contributions";
export * from "./registry";
export * from "./settings-navigation";

import { ShellContributionRegistry } from "./registry";

export const shellContributionRegistry = new ShellContributionRegistry();
