export interface ViewportColors {
  background: number;
  bed: number;
  /** Bed3D::DEFAULT_MODEL_COLOR(_DARK) raw RGB (hotbed shader). */
  model: readonly [number, number, number];
  gridMinor: number;
  gridMajor: number;
  outline: number;
  /** The current plate's outline and index. */
  current: number;
}

export function themeColors(): ViewportColors {
  const style = getComputedStyle(document.documentElement);
  const color = (name: string) => parseInt(style.getPropertyValue(name).trim().slice(1), 16);
  return {
    background: color("--canvas-bg"),
    bed: color("--bed"),
    model: document.documentElement.dataset.theme === "dark" ? [0.255, 0.255, 0.283] : [0.3255, 0.337, 0.337],
    gridMinor: color("--bed-grid"),
    gridMajor: color("--bed-grid-major"),
    outline: color("--bed-outline"),
    current: color("--accent"),
  };
}
