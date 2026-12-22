import type { ImportedMapSummary, ImportPreview } from "../../types/contracts";

export interface MapInventoryOption {
  key: string;
  importId: string;
  mapId: number;
  name: string;
  source: string;
}

type MapInventoryArtifact = Pick<
  ImportPreview,
  "artifactKind" | "artifactPath" | "importId"
> & {
  maps: readonly Pick<ImportedMapSummary, "mapId" | "name">[];
};

export function mapInventoryKey(importId: string, mapId: number): string {
  return `${encodeURIComponent(importId)}::${mapId}`;
}

export function buildMapInventoryOptions(
  artifacts: readonly MapInventoryArtifact[]
): MapInventoryOption[] {
  return artifacts
    .flatMap((artifact) => {
      const source = artifactSourceLabel(artifact);
      return artifact.maps.map((map) => ({
        key: mapInventoryKey(artifact.importId, map.mapId),
        importId: artifact.importId,
        mapId: map.mapId,
        name: map.name.trim() || `Map #${map.mapId}`,
        source
      }));
    })
    .sort((left, right) =>
      left.mapId - right.mapId
      || left.name.localeCompare(right.name, "zh-CN")
      || left.source.localeCompare(right.source, "zh-CN")
      || left.importId.localeCompare(right.importId, "en-US")
    );
}

function artifactSourceLabel(artifact: MapInventoryArtifact): string {
  const normalized = artifact.artifactPath.replaceAll("\\", "/").replace(/\/+$/u, "");
  return normalized.split("/").at(-1) || artifact.artifactKind;
}
