import { Container, Graphics, Text } from "pixi.js";
import type { ViewportPatch } from "../services/viewport-patch";
import type { AreaPassageDisplay } from "../features/maps/area-passage";

export function renderPassageArrows(layer: Container, patch: ViewportPatch,
  display: AreaPassageDisplay | null | undefined, zoom: number, previewAreaId: number | null = null): void {
  const labels = new Map(layer.children.filter((child): child is Text => child instanceof Text).map(child => [child.label, child]));
  for (const child of layer.removeChildren()) if (!(child instanceof Text)) child.destroy();
  const origin = display ? patch.areas.get(display.selectedId)?.anchors.army : null;
  if (display && origin) for (const neighbor of display.neighbors) {
    const target = patch.areas.get(neighbor.areaId)?.anchors.army;
    if (!target || !neighbor.available || neighbor.mode === "blocked") continue;
    let dx = target.x - origin.x;
    if (display.wrapX && Math.abs(dx) > patch.mapWidth / 2) dx -= Math.sign(dx) * patch.mapWidth;
    const dy = target.y - origin.y;
    const distance = Math.hypot(dx, dy);
    if (distance < 1) continue;
    const ux = dx / distance, uy = dy / distance;
    const margin = Math.min(15 / zoom, distance * 0.22);
    const head = Math.min(8 / zoom, distance * 0.18);
    const start = { x: origin.x + ux * margin, y: origin.y + uy * margin };
    const end = { x: origin.x + dx - ux * margin, y: target.y - uy * margin };
    for (const offset of display.wrapX ? [-patch.mapWidth, 0, patch.mapWidth] : [0]) {
      const line = new Graphics().moveTo(start.x + offset, start.y).lineTo(end.x + offset, end.y);
      const arrow = (x: number, y: number, direction: number) => {
        line.moveTo(x + offset - ux * head * direction - uy * head * 0.55, y - uy * head * direction + ux * head * 0.55)
          .lineTo(x + offset, y)
          .lineTo(x + offset - ux * head * direction + uy * head * 0.55, y - uy * head * direction - ux * head * 0.55);
      };
      if (neighbor.mode !== "inbound") arrow(end.x, end.y, 1);
      if (neighbor.mode !== "outbound") arrow(start.x, start.y, -1);
      line.stroke({ color: 0xfff8e6, width: 6 / zoom, alpha: 0.98 });
      line.stroke({ color: neighbor.mode === "inbound" ? 0x784016 : 0x123f32, width: 2.5 / zoom });
      layer.addChild(line);
    }
  }
  const ids = new Set(display ? [display.selectedId, ...display.neighbors.map(neighbor => neighbor.areaId)] : []);
  if (previewAreaId !== null) ids.add(previewAreaId);
  for (const id of ids) {
    const anchor = patch.areas.get(id)?.anchors.army;
    if (!anchor) continue;
    for (const offset of display?.wrapX ? [-patch.mapWidth, 0, patch.mapWidth] : [0]) {
      const key = `${id}:${offset}`;
      const label = labels.get(key) ?? new Text({ text: `#${id}`, style: {
        fontFamily: "Arial, sans-serif", fontSize: 13, fontWeight: "bold",
        fill: id === previewAreaId || id === display?.selectedId ? 0xffdf83 : 0xffffff,
        stroke: { color: 0x182b30, width: 4, join: "round" }
      } });
      labels.delete(key);
      label.label = key;
      label.style.fill = id === previewAreaId || id === display?.selectedId ? 0xffdf83 : 0xffffff;
      label.anchor.set(0.5, 1);
      label.scale.set(1 / zoom);
      label.position.set(anchor.x + offset, anchor.y - 16 / zoom);
      label.eventMode = "none";
      layer.addChild(label);
    }
  }
  for (const label of labels.values()) label.destroy();
}
