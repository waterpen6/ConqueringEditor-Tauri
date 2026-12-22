import type { AssetLibraryMutation, CanonicalAssetLibraryProject } from "../../types/contracts";

export function isLibraryMetadataEdit(mutation: AssetLibraryMutation): boolean {
  return ["renameAsset", "moveAsset", "removeAssets", "renameGroup", "removeGroup"].includes(mutation.type);
}

export function projectLibraryMetadata(project: CanonicalAssetLibraryProject, mutation: AssetLibraryMutation): CanonicalAssetLibraryProject {
  switch (mutation.type) {
    case "renameAsset": return { ...project, items: project.items.map(item => item.id === mutation.assetId ? { ...item, name: mutation.name } : item) };
    case "moveAsset": return { ...project, items: project.items.map(item => item.id === mutation.assetId ? { ...item, groupId: mutation.groupId } : item) };
    case "removeAssets": {
      const ids = new Set(mutation.assetIds);
      const items = project.items.filter(item => !ids.has(item.id));
      return { ...project, items, totalBytes: items.reduce((total, item) => total + item.byteLength, 0) };
    }
    case "renameGroup": return { ...project, groups: project.groups.map(group => group.id === mutation.groupId ? { ...group, name: mutation.name } : group) };
    case "removeGroup": return { ...project, groups: project.groups.filter(group => group.id !== mutation.groupId),
      items: project.items.map(item => item.groupId === mutation.groupId ? { ...item, groupId: mutation.moveAssetsTo } : item) };
    default: return project;
  }
}
