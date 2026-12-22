
export const SITUATION_DIALOG_LAYOUT = {
  width: 1619,
  height: 972,
  close: { x: 63, y: 52, width: 108, height: 108 }
} as const;

export const SITUATION_CLOSE_PREVIEW_STYLE = {
  left: `${SITUATION_DIALOG_LAYOUT.close.x / SITUATION_DIALOG_LAYOUT.width * 100}%`,
  top: `${SITUATION_DIALOG_LAYOUT.close.y / SITUATION_DIALOG_LAYOUT.height * 100}%`,
  width: `${SITUATION_DIALOG_LAYOUT.close.width / SITUATION_DIALOG_LAYOUT.width * 100}%`,
  height: `${SITUATION_DIALOG_LAYOUT.close.height / SITUATION_DIALOG_LAYOUT.height * 100}%`
};
