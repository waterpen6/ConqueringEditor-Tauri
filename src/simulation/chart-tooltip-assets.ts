import {
  resolveArmyVisualTarget,
  resolveCountryFlagVisual
} from "../features/country-visuals/model";
import { queryManagedImagePreview } from "../services/tauri-client";
import type {
  CanonicalArmyDefinitionCatalog,
  CanonicalCountryVisualAtlas,
  ManagedImagePreviewPayload
} from "../types/contracts";

interface SimulationChartAssetSource {
  readonly revision?: number;
  readonly atlases?: readonly CanonicalCountryVisualAtlas[] | null;
  readonly armyDefinitions?: CanonicalArmyDefinitionCatalog | null;
}

type AssetSourceReader = () => SimulationChartAssetSource;

interface QueuedAssetRequest {
  readonly key: string;
  readonly revision: number;
  readonly request: ManagedImagePreviewPayload<object>;
  readonly resolve: (url: string | null) => void;
}

const MAX_CONCURRENT_TOOLTIP_ASSETS = 3;

export class SimulationChartTooltipAssets {
  private readonly requests = new Map<string, Promise<string | null>>();
  private readonly objectUrls = new Set<string>();
  private readonly queue: QueuedAssetRequest[] = [];
  private activeRequests = 0;
  private disposed = false;

  constructor(private readonly source: AssetSourceReader) {}

  countryFlag(countryId: string, title: string): HTMLSpanElement {
    return this.imageHost(
      "simulation-chart-tooltip__flag",
      title,
      this.countryFlagRequest(countryId)
    );
  }

  countryFlagUrl(countryId: string): Promise<string | null> {
    const request = this.countryFlagRequest(countryId);
    return request ? this.resolve(request) : Promise.resolve(null);
  }

  armyModel(countryId: string, unitType: string, title: string): HTMLSpanElement {
    return this.imageHost(
      "simulation-chart-tooltip__army",
      title,
      this.armyModelRequest(countryId, unitType)
    );
  }

  dispose(): void {
    if (this.disposed) return;
    this.disposed = true;
    for (const request of this.queue.splice(0)) request.resolve(null);
    this.requests.clear();
    for (const url of this.objectUrls) URL.revokeObjectURL(url);
    this.objectUrls.clear();
  }

  private countryFlagRequest(countryId: string): ManagedImagePreviewPayload<object> | null {
    const target = resolveCountryFlagVisual(this.source().atlases, countryId);
    return target
      ? {
          resourceId: "project-country-visuals",
          selector: {
            descriptorFile: target.atlas.descriptorFile,
            spriteName: target.sprite.name
          }
        }
      : null;
  }

  private armyModelRequest(
    countryId: string,
    unitType: string
  ): ManagedImagePreviewPayload<object> | null {
    const source = this.source();
    const atlas = source.atlases?.find(
      (candidate) => candidate.descriptorFile === "army_hd.xml"
    ) ?? null;
    const definition = armyDefinition(source.armyDefinitions, countryId, unitType);
    const target = resolveArmyVisualTarget(
      atlas,
      unitType,
      countryId,
      definition?.attributes.sprite
    );
    const spriteName = target?.templateSpriteName ?? target?.spriteName;
    return spriteName
      ? {
          resourceId: "project-country-visuals",
          selector: { descriptorFile: "army_hd.xml", spriteName }
        }
      : null;
  }

  private imageHost(
    className: string,
    title: string,
    request: ManagedImagePreviewPayload<object> | null
  ): HTMLSpanElement {
    const host = document.createElement("span");
    host.className = `simulation-chart-tooltip__image ${className}`;
    host.title = title;
    host.setAttribute("aria-hidden", "true");
    if (!request) return host;

    const image = document.createElement("img");
    image.alt = "";
    image.decoding = "async";
    host.append(image);
    void this.resolve(request).then((url) => {
      if (!url || this.disposed) return;
      image.src = url;
      host.classList.add("is-ready");
    });
    return host;
  }

  private resolve(request: ManagedImagePreviewPayload<object>): Promise<string | null> {
    const revision = this.source().revision;
    if (revision === undefined || this.disposed) return Promise.resolve(null);
    const key = `${revision}:${request.resourceId}:${stableJson(request.selector)}`;
    const pending = this.requests.get(key);
    if (pending) return pending;
    const promise = new Promise<string | null>((resolve) => {
      this.queue.push({ key, revision, request, resolve });
      this.drain();
    });
    this.requests.set(key, promise);
    return promise;
  }

  private drain(): void {
    while (
      !this.disposed
      && this.activeRequests < MAX_CONCURRENT_TOOLTIP_ASSETS
      && this.queue.length
    ) {
      const queued = this.queue.shift()!;
      this.activeRequests += 1;
      void queryManagedImagePreview(queued.revision, queued.request)
        .then((response) => {
          if (this.disposed) {
            queued.resolve(null);
            return;
          }
          const url = URL.createObjectURL(new Blob([response.buffer], { type: "image/png" }));
          this.objectUrls.add(url);
          queued.resolve(url);
        })
        .catch(() => {
          this.requests.delete(queued.key);
          queued.resolve(null);
        })
        .finally(() => {
          this.activeRequests -= 1;
          this.drain();
        });
    }
  }
}

function armyDefinition(
  catalog: CanonicalArmyDefinitionCatalog | null | undefined,
  countryId: string,
  unitType: string
) {
  const countryCandidates = countryId === "others"
    ? ["others"]
    : [countryId, "others"];
  for (const candidate of countryCandidates) {
    const definition = catalog?.groups
      .find((group) => group.countryId === candidate)
      ?.definitions.find((entry) => entry.armyType === unitType);
    if (definition) return definition;
  }
  return null;
}

function stableJson(value: unknown): string {
  if (value === null || typeof value !== "object") {
    return JSON.stringify(value) ?? "undefined";
  }
  if (Array.isArray(value)) return `[${value.map(stableJson).join(",")}]`;
  const record = value as Record<string, unknown>;
  return `{${Object.keys(record)
    .sort()
    .map((key) => `${JSON.stringify(key)}:${stableJson(record[key])}`)
    .join(",")}}`;
}
