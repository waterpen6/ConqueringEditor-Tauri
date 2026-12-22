import { coreLocalePacks } from "./core-locales";
import { deploymentLocaleMessages } from "./bundles/deployment";
import { viewportLocaleMessages } from "./bundles/viewport";
import { LocaleRegistry } from "./registry";

export const localeRegistry = new LocaleRegistry(coreLocalePacks, "zh-CN");
localeRegistry.replaceOwner("core:deployment", deploymentLocaleMessages);
localeRegistry.replaceOwner("core:viewport", viewportLocaleMessages);

export * from "./contracts";
export * from "./core-locales";
export * from "./registry";
