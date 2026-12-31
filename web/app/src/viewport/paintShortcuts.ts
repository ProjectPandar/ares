import type { PaintTool } from "../state/colorPainting";
import type { FuzzyTool } from "../state/fuzzyPainting";
import type { SeamTool } from "../state/seamPainting";
import type { SupportTool } from "../state/supportPainting";

export type PaintShortcut = readonly [key: string, meaning: string];

const paint: PaintShortcut = ["Left mouse button", "Paint"];
const erase: PaintShortcut = ["Shift+Left mouse button", "Erase"];
const brushSize: PaintShortcut = ["Ctrl+Mouse wheel", "Brush size"];
const fillAngle: PaintShortcut = ["Ctrl+Mouse wheel", "Smart fill angle"];
const enforceSupport: PaintShortcut = ["Left mouse button", "Enforce supports"];
const blockSupport: PaintShortcut = ["Right mouse button", "Block supports"];
const enforceSeam: PaintShortcut = ["Left mouse button", "Enforce seam"];
const blockSeam: PaintShortcut = ["Right mouse button", "Block seam"];
const addFuzzy: PaintShortcut = ["Left mouse button", "Add fuzzy skin"];
const removeFuzzy: PaintShortcut = ["Shift+Left mouse button", "Remove fuzzy skin"];

/** Keys the Color Painting panel actually handles; Toggle Wireframe and Gap area's wheel are not wired yet. */
export function colorShortcuts(tool: PaintTool): readonly PaintShortcut[] {
  if (tool === "fill") return [paint, erase, fillAngle];
  if (tool === "gapFill") return [];
  return [paint, erase, brushSize];
}

export function supportShortcuts(tool: SupportTool): readonly PaintShortcut[] {
  if (tool === "gapFill") return [];
  if (tool === "fill") return [enforceSupport, blockSupport, erase, fillAngle];
  return [enforceSupport, blockSupport, erase, brushSize];
}

export function seamShortcuts(_tool: SeamTool): readonly PaintShortcut[] {
  return [enforceSeam, blockSeam, erase, brushSize];
}

export function fuzzyShortcuts(tool: FuzzyTool): readonly PaintShortcut[] {
  if (tool === "fill") return [addFuzzy, removeFuzzy, fillAngle];
  if (tool === "triangle") return [addFuzzy, removeFuzzy];
  return [addFuzzy, removeFuzzy, brushSize];
}
