import { ManagedResourceExporterRegistry } from "./registry";

export const managedResourceExporterRegistry = new ManagedResourceExporterRegistry();

export * from "./contracts";
export * from "./core-exporters";
export * from "./registry";
