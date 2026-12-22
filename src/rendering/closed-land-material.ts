interface MaterialLevel { readonly edge: number; readonly pixels: Uint8Array }
let materialPromise: Promise<readonly MaterialLevel[]> | null = null;
const EDGE = 224;

const SOURCE_INSET = 1;

function materialPixels(): Promise<readonly MaterialLevel[]> {
  return materialPromise ??= new Promise((resolve, reject) => {
    const image = new Image();
    image.onload = () => {
      const canvas = document.createElement("canvas");
      canvas.width = canvas.height = EDGE;
      const context = canvas.getContext("2d");
      if (!context) { reject(new Error("无法读取未启用地块材质")); return; }
      context.drawImage(image, SOURCE_INSET, SOURCE_INSET, EDGE, EDGE, 0, 0, EDGE, EDGE);
      const rgba = context.getImageData(0, 0, EDGE, EDGE).data;
      const pixels = new Uint8Array(EDGE * EDGE);
      for (let i = 0; i < pixels.length; i += 1) {
        pixels[i] = (77 * rgba[i * 4]! + 150 * rgba[i * 4 + 1]! + 29 * rgba[i * 4 + 2]!) >> 8;
      }
      const levels: MaterialLevel[] = [{ edge: EDGE, pixels }];
      while (levels.at(-1)!.edge % 2 === 0) {
        const previous = levels.at(-1)!;
        const edge = previous.edge / 2;
        const pixels = new Uint8Array(edge * edge);
        for (let y = 0; y < edge; y += 1) {
          for (let x = 0; x < edge; x += 1) {
            const start = y * 2 * previous.edge + x * 2;
            pixels[y * edge + x] = Math.round((previous.pixels[start]! + previous.pixels[start + 1]!
              + previous.pixels[start + previous.edge]! + previous.pixels[start + previous.edge + 1]!) / 4);
          }
        }
        levels.push({ edge, pixels });
      }
      resolve(levels);
      canvas.width = canvas.height = 0;
    };
    image.onerror = () => reject(new Error("未启用地块材质加载失败"));
    image.src = new URL("../assets/closed-land-source.webp", import.meta.url).href;
  });
}

function coordinate(index: number, edge: number): number {
  const wrapped = ((index % (edge * 2)) + edge * 2) % (edge * 2);
  return wrapped < edge ? wrapped : edge * 2 - 1 - wrapped;
}

export async function applyClosedLandMaterial(
  context: CanvasRenderingContext2D,
  plan: { left: number; top: number; right: number; bottom: number; pixelWidth: number; pixelHeight: number },
  signal?: AbortSignal
): Promise<void> {
  const levels = await materialPixels();
  const stepX = (plan.right - plan.left) / plan.pixelWidth;
  const stepY = (plan.bottom - plan.top) / plan.pixelHeight;
  const level = Math.min(levels.length - 1, Math.floor(Math.log2(Math.max(1, stepX, stepY))));
  const material = levels[level]!;
  const materialScale = material.edge / EDGE;
  const pixels = context.getImageData(0, 0, plan.pixelWidth, plan.pixelHeight);
  const data = pixels.data;
  const columns = new Uint16Array(plan.pixelWidth * 2);
  const fractions = new Float32Array(plan.pixelWidth);
  for (let x = 0; x < plan.pixelWidth; x += 1) {
    const position = (plan.left + (x + 0.5) * stepX) * materialScale - 0.5;
    const left = Math.floor(position);
    columns[x * 2] = coordinate(left, material.edge);
    columns[x * 2 + 1] = coordinate(left + 1, material.edge);
    fractions[x] = position - left;
  }
  
  
  const luminances = new Uint8Array(plan.pixelWidth * plan.pixelHeight);
  let sliceStartedAt = performance.now();
  const yieldIfNeeded = async (): Promise<void> => {
    if (signal?.aborted) throw new DOMException("地图纹理请求已取消", "AbortError");
    if (performance.now() - sliceStartedAt >= 8) {
      
      
      await new Promise<void>(resolve => setTimeout(resolve, 0));
      sliceStartedAt = performance.now();
    }
  };
  for (let y = 0; y < plan.pixelHeight; y += 1) {
    if (y % 32 === 0) await yieldIfNeeded();
    for (let x = 0; x < plan.pixelWidth; x += 1) {
      const index = y * plan.pixelWidth + x;
      luminances[index] = (77 * data[index * 4]! + 150 * data[index * 4 + 1]! + 29 * data[index * 4 + 2]!) >> 8;
    }
  }
  const radiusX = Math.max(1, Math.min(3, Math.round(3 / stepX)));
  const radiusY = Math.max(1, Math.min(3, Math.round(3 / stepY)));
  const neighbor = (sample: number, center: number): number => data[sample * 4 + 3] ? luminances[sample]! : center;
  for (let y = 0; y < plan.pixelHeight; y += 1) {
    if (y % 32 === 0) await yieldIfNeeded();
    const position = (plan.top + (y + 0.5) * stepY) * materialScale - 0.5;
    const top = Math.floor(position);
    const my0 = coordinate(top, material.edge) * material.edge;
    const my1 = coordinate(top + 1, material.edge) * material.edge;
    const fy = position - top;
    for (let x = 0; x < plan.pixelWidth; x += 1) {
      const pixelIndex = y * plan.pixelWidth + x;
      const index = pixelIndex * 4;
      if (!data[index + 3]) continue;
      const mx0 = columns[x * 2]!;
      const mx1 = columns[x * 2 + 1]!;
      const fx = fractions[x]!;
      const upper = material.pixels[my0 + mx0]! * (1 - fx) + material.pixels[my0 + mx1]! * fx;
      const lower = material.pixels[my1 + mx0]! * (1 - fx) + material.pixels[my1 + mx1]! * fx;
      const grain = upper * (1 - fy) + lower * fy;
      const center = luminances[pixelIndex]!;
      const surrounding = (neighbor(y * plan.pixelWidth + Math.max(0, x - radiusX), center)
        + neighbor(y * plan.pixelWidth + Math.min(plan.pixelWidth - 1, x + radiusX), center)
        + neighbor(Math.max(0, y - radiusY) * plan.pixelWidth + x, center)
        + neighbor(Math.min(plan.pixelHeight - 1, y + radiusY) * plan.pixelWidth + x, center)) / 4;
      const ink = Math.max(0, Math.min(0.24, (surrounding - center) / 160));
      const gray = Math.round((165 + grain * 0.4) * (1 - ink));
      data[index] = data[index + 1] = data[index + 2] = gray;
    }
  }
  context.putImageData(pixels, 0, 0);
}
