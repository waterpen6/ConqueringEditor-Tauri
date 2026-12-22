import type {
  CanonicalEventPopupLayout,
  EventPopupElementAssets,
  EventPopupModeLayout,
  EventPopupRegion,
  EventPopupStyle
} from "../types/contracts";
import type {
  EventPopupModeKey,
  EventPopupRegionKey,
  EventPopupResizeHandle
} from "./contracts";

export const EVENT_POPUP_BOARD_WIDTH = 960 as const;
export const EVENT_POPUP_BOARD_HEIGHT = 640 as const;
export const EVENT_POPUP_REGION_MIN_SIZE = 40;
export const EVENT_POPUP_FONT_MIN = 12;
export const EVENT_POPUP_FONT_MAX = 64;
export const EVENT_POPUP_SYSTEM_STYLE_ID = "system" as const;

export function createDefaultEventPopupLayout(): CanonicalEventPopupLayout {
  return {
    ...createDefaultEventPopupStyle(EVENT_POPUP_SYSTEM_STYLE_ID, "系统通用"),
    version: 3,
    migratedFrom: null,
    width: EVENT_POPUP_BOARD_WIDTH,
    height: EVENT_POPUP_BOARD_HEIGHT,
    styles: []
  };
}

export function createDefaultEventPopupStyle(
  id: string,
  name: string
): EventPopupStyle {
  return {
    id,
    name,
    background: "",
    elementAssets: emptyElementAssets(),
    layouts: {
      withImage: defaultMode(true),
      withoutImage: defaultMode(false)
    },
    choiceStyle: {
      fillMode: "color",
      asset: "",
      background: "#eee5cc",
      selectedBackground: "#8f3f1b",
      border: "#5b4831",
      selectedBorder: "#8f3f1b",
      text: "#362b1f",
      selectedText: "#fff8e8"
    },
    confirmStyle: {
      mode: "original",
      asset: "",
      background: "#8f3f1b",
      pressedBackground: "#6f2f1f",
      border: "#efe5cc",
      icon: "#ffffff"
    }
  };
}

export function cloneEventPopupLayout(
  source: CanonicalEventPopupLayout
): CanonicalEventPopupLayout {
  return {
    ...source,
    ...cloneEventPopupStyle(source),
    styles: source.styles.map(cloneEventPopupStyle)
  };
}

export function cloneEventPopupStyle(source: EventPopupStyle): EventPopupStyle {
  return {
    ...source,
    elementAssets: { ...source.elementAssets },
    layouts: {
      withImage: cloneMode(source.layouts.withImage),
      withoutImage: cloneMode(source.layouts.withoutImage)
    },
    choiceStyle: { ...source.choiceStyle },
    confirmStyle: { ...source.confirmStyle }
  };
}

export function eventPopupMode(
  layout: EventPopupStyle,
  mode: EventPopupModeKey
): EventPopupModeLayout {
  return layout.layouts[mode];
}

export function replaceEventPopupRegion<T extends EventPopupStyle>(
  layout: T,
  mode: EventPopupModeKey,
  region: EventPopupRegionKey,
  value: EventPopupRegion
): T {
  return {
    ...layout,
    layouts: {
      ...layout.layouts,
      [mode]: {
        ...layout.layouts[mode],
        [region]: constrainEventPopupRegion(value)
      }
    }
  } as T;
}

export function replaceEventPopupElementAsset<T extends EventPopupStyle>(
  style: T,
  region: EventPopupRegionKey,
  asset: string
): T {
  return {
    ...style,
    elementAssets: {
      ...style.elementAssets,
      [region]: asset
    }
  } as T;
}

export function moveEventPopupRegion(
  region: EventPopupRegion,
  deltaX: number,
  deltaY: number
): EventPopupRegion {
  return constrainEventPopupRegion({
    ...region,
    x: region.x + Math.round(deltaX),
    y: region.y + Math.round(deltaY)
  });
}

export function resizeEventPopupRegion(
  region: EventPopupRegion,
  handle: EventPopupResizeHandle,
  deltaX: number,
  deltaY: number
): EventPopupRegion {
  const dx = Math.round(deltaX);
  const dy = Math.round(deltaY);
  let left = region.x;
  let top = region.y;
  let right = region.x + region.width;
  let bottom = region.y + region.height;
  if (handle.includes("w")) left += dx;
  if (handle.includes("e")) right += dx;
  if (handle.includes("n")) top += dy;
  if (handle.includes("s")) bottom += dy;
  left = clamp(left, 0, right - EVENT_POPUP_REGION_MIN_SIZE);
  top = clamp(top, 0, bottom - EVENT_POPUP_REGION_MIN_SIZE);
  right = clamp(right, left + EVENT_POPUP_REGION_MIN_SIZE, EVENT_POPUP_BOARD_WIDTH);
  bottom = clamp(bottom, top + EVENT_POPUP_REGION_MIN_SIZE, EVENT_POPUP_BOARD_HEIGHT);
  return {
    ...region,
    x: left,
    y: top,
    width: right - left,
    height: bottom - top
  };
}

export function constrainEventPopupRegion(region: EventPopupRegion): EventPopupRegion {
  const width = clamp(
    Math.round(region.width),
    EVENT_POPUP_REGION_MIN_SIZE,
    EVENT_POPUP_BOARD_WIDTH
  );
  const height = clamp(
    Math.round(region.height),
    EVENT_POPUP_REGION_MIN_SIZE,
    EVENT_POPUP_BOARD_HEIGHT
  );
  return {
    x: clamp(Math.round(region.x), 0, EVENT_POPUP_BOARD_WIDTH - width),
    y: clamp(Math.round(region.y), 0, EVENT_POPUP_BOARD_HEIGHT - height),
    width,
    height,
    fontSize: region.fontSize === null
      ? null
      : clamp(Math.round(region.fontSize), EVENT_POPUP_FONT_MIN, EVENT_POPUP_FONT_MAX)
  };
}

function defaultMode(withImage: boolean): EventPopupModeLayout {
  const x = withImage ? 390 : 96;
  const width = withImage ? 458 : 752;
  return {
    image: { x: 80, y: 88, width: 280, height: 427, fontSize: null },
    title: { x, y: 80, width, height: 64, fontSize: 36 },
    body: { x, y: 153, width, height: 197, fontSize: 25 },
    effect: { x, y: 379, width, height: 143, fontSize: 25 },
    choices: { x, y: 260, width, height: 110, fontSize: null },
    confirm: { x: withImage ? 552 : 413, y: 561, width: 135, height: 72, fontSize: null }
  };
}

function cloneMode(source: EventPopupModeLayout): EventPopupModeLayout {
  return {
    image: { ...source.image },
    title: { ...source.title },
    body: { ...source.body },
    effect: { ...source.effect },
    choices: { ...source.choices },
    confirm: { ...source.confirm }
  };
}

function emptyElementAssets(): EventPopupElementAssets {
  return {
    image: "",
    title: "",
    body: "",
    effect: "",
    choices: "",
    confirm: ""
  };
}

function clamp(value: number, minimum: number, maximum: number): number {
  return Math.min(maximum, Math.max(minimum, value));
}
