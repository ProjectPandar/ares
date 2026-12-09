export interface ViewportColors {
  background: number;
  bed: number;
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
    gridMinor: color("--bed-grid"),
    gridMajor: color("--bed-grid-major"),
    outline: color("--bed-outline"),
    current: color("--accent"),
  };
}
