import { readonly, shallowRef } from "vue";
import type { AssetLibraryKind, ManagedImagePreviewPayload } from "../types/contracts";

export interface AssetSourceComparisonPreview {
  request: ManagedImagePreviewPayload<object>;
  revision?: number;
  label: string;
}

export interface AssetSourcePickerRequest {
  title: string;
  filterName: string;
  extensions: readonly string[];
  libraryKinds: readonly AssetLibraryKind[];
  importKind: AssetLibraryKind;
  persistLocal?: boolean;
  comparison?: AssetSourceComparisonPreview;
}

export interface PendingAssetSourcePicker {
  id: string;
  request: AssetSourcePickerRequest;
}

const pending = shallowRef<PendingAssetSourcePicker | null>(null);
let settlePending: ((sourcePath: string | null) => void) | null = null;

function choose(request: AssetSourcePickerRequest): Promise<string | null> {
  if (pending.value || settlePending) {
    return Promise.reject(new Error("已有素材源选择窗口正在处理"));
  }
  const extensions = [...new Set(request.extensions.map((extension) =>
    extension.trim().replace(/^\./, "").toLocaleLowerCase()
  ).filter(Boolean))];
  if (!request.title.trim() || !request.filterName.trim() || !extensions.length) {
    return Promise.reject(new Error("素材源选择请求缺少标题、筛选名称或扩展名"));
  }
  const normalized: AssetSourcePickerRequest = {
    ...request,
    title: request.title.trim(),
    filterName: request.filterName.trim(),
    extensions,
    libraryKinds: [...new Set(request.libraryKinds)]
  };
  pending.value = { id: crypto.randomUUID(), request: normalized };
  return new Promise((resolve) => {
    settlePending = resolve;
  });
}

function settle(sourcePath: string | null): void {
  const resolve = settlePending;
  if (!resolve) return;
  settlePending = null;
  pending.value = null;
  resolve(sourcePath);
}

export const assetSourcePickerController = Object.freeze({
  pending: readonly(pending),
  choose,
  select(sourcePath: string): void {
    const normalized = sourcePath.trim();
    if (!normalized || normalized !== sourcePath || normalized.includes("\0")) {
      throw new Error("素材源路径无效");
    }
    settle(normalized);
  },
  cancel(): void {
    settle(null);
  }
});

export function selectAssetSource(request: AssetSourcePickerRequest): Promise<string | null> {
  return assetSourcePickerController.choose(request);
}
