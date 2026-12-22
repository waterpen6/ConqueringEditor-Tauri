export * from "./contracts";
export * from "./core-fields";
export * from "./registry";

import { CountryFieldRegistry } from "./registry";

export const countryFieldRegistry = new CountryFieldRegistry();
