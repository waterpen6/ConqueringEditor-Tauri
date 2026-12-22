export const CAMPAIGN_CARD_RENDERER_IDENTITY = "webview2-canvas-v1";
export const CAMPAIGN_CARD_TITLE_RASTER_WIDTH = 384;
export const CAMPAIGN_CARD_TITLE_RASTER_HEIGHT = 39;
export const CAMPAIGN_CARD_TIME_RASTER_WIDTH = 424;
export const CAMPAIGN_CARD_TIME_RASTER_HEIGHT = 151;

const RENDER_SCALE = 4;
const TIME_X = 16;
const TIME_Y = 77;
const TIME_WIDTH = 122;
const TIME_HEIGHT = 28;
const TITLE_FONT =
  '"Segoe UI Variable", "Microsoft YaHei UI", "Microsoft YaHei", "PingFang SC", sans-serif';
const TIME_FONT = 'Georgia, "Times New Roman", serif';

export interface CampaignCardTextRasters {
  readonly rendererIdentity: typeof CAMPAIGN_CARD_RENDERER_IDENTITY;
  readonly titlePngBytes: number[];
  readonly timePngBytes: number[];
}

export async function rasterizeCampaignCardText(
  title: string,
  timeText: string
): Promise<CampaignCardTextRasters> {
  const titleCanvas = renderTitle(title);
  const timeCanvas = renderTime(timeText);
  const [titlePngBytes, timePngBytes] = await Promise.all([
    canvasToPngBytes(titleCanvas),
    canvasToPngBytes(timeCanvas)
  ]);
  return {
    rendererIdentity: CAMPAIGN_CARD_RENDERER_IDENTITY,
    titlePngBytes,
    timePngBytes
  };
}

function renderTitle(title: string): HTMLCanvasElement {
  const output = createCanvas(
    CAMPAIGN_CARD_TITLE_RASTER_WIDTH,
    CAMPAIGN_CARD_TITLE_RASTER_HEIGHT
  );
  if (!title) return output;

  const characters = Array.from(title);
  let fontSize = 33;
  let spacing = Math.max(3, Math.round(fontSize * 0.23));
  const measurement = createCanvas(1, 1).getContext("2d");
  if (!measurement) throw new Error("当前 WebView2 不支持战役卡文字测量");
  while (measureTitle(measurement, characters, fontSize, spacing) > 376 && fontSize > 18) {
    fontSize -= 1;
    spacing = Math.max(2, Math.round(fontSize * 0.23));
  }

  const high = createCanvas(
    CAMPAIGN_CARD_TITLE_RASTER_WIDTH * RENDER_SCALE,
    CAMPAIGN_CARD_TITLE_RASTER_HEIGHT * RENDER_SCALE
  );
  const context = high.getContext("2d");
  if (!context) throw new Error("当前 WebView2 不支持战役卡标题栅格化");
  context.font = `500 ${fontSize * RENDER_SCALE}px ${TITLE_FONT}`;
  context.textAlign = "left";
  context.textBaseline = "middle";
  context.lineJoin = "round";
  context.miterLimit = 2;
  context.shadowColor = "rgba(12, 4, 7, 0.96)";
  context.shadowBlur = 2.2 * RENDER_SCALE;
  context.strokeStyle = "rgba(12, 4, 7, 0.96)";
  context.lineWidth = 1.05 * RENDER_SCALE;
  context.fillStyle = "#ffffff";
  let x = 3 * RENDER_SCALE;
  const y = (CAMPAIGN_CARD_TITLE_RASTER_HEIGHT / 2 + 0.25) * RENDER_SCALE;
  for (const character of characters) {
    context.strokeText(character, x, y);
    context.fillText(character, x, y);
    x += context.measureText(character).width + spacing * RENDER_SCALE;
  }
  downsample(high, output);
  return output;
}

function renderTime(timeText: string): HTMLCanvasElement {
  const output = createCanvas(
    CAMPAIGN_CARD_TIME_RASTER_WIDTH,
    CAMPAIGN_CARD_TIME_RASTER_HEIGHT
  );
  if (!timeText) return output;

  let fontSize = 28;
  const measurement = createCanvas(1, 1).getContext("2d");
  if (!measurement) throw new Error("当前 WebView2 不支持战役卡时间测量");
  measurement.font = `700 ${fontSize}px ${TIME_FONT}`;
  while (measurement.measureText(timeText).width > TIME_WIDTH - 8 && fontSize > 12) {
    fontSize -= 1;
    measurement.font = `700 ${fontSize}px ${TIME_FONT}`;
  }

  const high = createCanvas(TIME_WIDTH * RENDER_SCALE, TIME_HEIGHT * RENDER_SCALE);
  const context = high.getContext("2d");
  if (!context) throw new Error("当前 WebView2 不支持战役卡时间栅格化");
  context.font = `700 ${fontSize * RENDER_SCALE}px ${TIME_FONT}`;
  context.textAlign = "left";
  context.textBaseline = "alphabetic";
  context.lineJoin = "round";
  context.shadowColor = "rgba(15, 12, 8, 0.9)";
  context.shadowBlur = 1.1 * RENDER_SCALE;
  context.shadowOffsetX = 0.7 * RENDER_SCALE;
  context.shadowOffsetY = 0.7 * RENDER_SCALE;
  context.strokeStyle = "rgba(20, 16, 10, 0.84)";
  context.lineWidth = 0.7 * RENDER_SCALE;
  context.fillStyle = "#fffef6";
  const baseline = Math.min(TIME_HEIGHT - 3, Math.max(fontSize, 24)) * RENDER_SCALE;
  context.strokeText(timeText, 3 * RENDER_SCALE, baseline);
  context.fillText(timeText, 3 * RENDER_SCALE, baseline);

  const local = createCanvas(TIME_WIDTH, TIME_HEIGHT);
  downsample(high, local);
  const outputContext = output.getContext("2d");
  if (!outputContext) throw new Error("当前 WebView2 不支持战役卡时间层合成");
  outputContext.drawImage(local, TIME_X, TIME_Y);
  return output;
}

function measureTitle(
  context: CanvasRenderingContext2D,
  characters: readonly string[],
  fontSize: number,
  spacing: number
): number {
  context.font = `500 ${fontSize}px ${TITLE_FONT}`;
  return characters.reduce(
    (width, character, index) =>
      width + context.measureText(character).width + (index ? spacing : 0),
    0
  );
}

function createCanvas(width: number, height: number): HTMLCanvasElement {
  const canvas = document.createElement("canvas");
  canvas.width = width;
  canvas.height = height;
  return canvas;
}

function downsample(source: HTMLCanvasElement, target: HTMLCanvasElement): void {
  const context = target.getContext("2d");
  if (!context) throw new Error("当前 WebView2 不支持战役卡高质量缩放");
  context.imageSmoothingEnabled = true;
  context.imageSmoothingQuality = "high";
  context.drawImage(source, 0, 0, target.width, target.height);
}

function canvasToPngBytes(canvas: HTMLCanvasElement): Promise<number[]> {
  return new Promise((resolve, reject) => {
    canvas.toBlob(async (blob) => {
      if (!blob || blob.type !== "image/png") {
        reject(new Error("WebView2 未能生成有效的战役卡 PNG 栅格"));
        return;
      }
      try {
        const bytes = new Uint8Array(await blob.arrayBuffer());
        if (
          bytes.byteLength < 8
          || ![137, 80, 78, 71, 13, 10, 26, 10].every(
            (value, index) => bytes[index] === value
          )
        ) {
          throw new Error("WebView2 返回的战役卡栅格缺少 PNG 签名");
        }
        resolve(Array.from(bytes));
      } catch (error) {
        reject(error);
      }
    }, "image/png");
  });
}
