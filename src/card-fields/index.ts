export * from "./contracts";
export * from "./core-fields";
export * from "./registry";

import { CardFieldRegistry } from "./registry";

export const cardFieldRegistry = new CardFieldRegistry();
