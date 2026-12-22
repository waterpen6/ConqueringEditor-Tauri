import { Flag } from "@lucide/vue";
import { coreCountryFields } from "../../country-fields";
import { allCountriesLocaleMessages } from "../../i18n/bundles/all-countries";
import { countriesLocaleMessages } from "../../i18n/bundles/countries";
import {
  countryDefinitionsExporter,
  countryVisualsExporter
} from "../../managed-resource-exporters";
import { defineCoreWorkspaceModule } from "./define-workspace-module";

export const countriesModule = defineCoreWorkspaceModule({
  id: "countries",
  label: "国家",
  labelKey: "module.countries.label",
  description: "国家、阵营与资源",
  descriptionKey: "module.countries.description",
  order: 40,
  icon: Flag,
  workspace: () =>
    import("../../components/countries/AllCountriesWorkspace.vue").then((loaded) => loaded.default),
  localeMessages: [...countriesLocaleMessages, ...allCountriesLocaleMessages],
  countryFields: coreCountryFields,
  managedResourceExporters: [countryDefinitionsExporter, countryVisualsExporter],
  capabilities: [
    "workspace.countries",
    "country-fields.v1",
    "managed-resource-exporters.country-definitions-v1",
    "managed-resource-exporters.country-visuals-v1"
  ]
});
