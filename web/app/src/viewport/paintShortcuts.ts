import type { PaintTool } from "../state/colorPainting";
import type { FuzzyTool } from "../state/fuzzyPainting";
import type { SupportTool } from "../state/supportPainting";
import { shortcutRegistry } from "../shortcuts/registryInstance";

export type PaintShortcut = readonly [key: string, meaning: string];

const paint: PaintShortcut = ["Left mouse button", "Paint"];
const erase: PaintShortcut = ["Shift+Left mouse button", "Erase"];
const brushSize: PaintShortcut = ["Ctrl+Mouse wheel", "Brush size"];
const fillAngle: PaintShortcut = ["Ctrl+Mouse wheel", "Smart fill angle"];
const gapArea: PaintShortcut = ["Ctrl+Mouse wheel", "Gap area"];
const toggleWireframe: PaintShortcut = [shortcutRegistry.display("ShowWireframe"), "Toggle Wireframe"];
const enforceSupport: PaintShortcut = ["Left mouse button", "Enforce supports"];
const blockSupport: PaintShortcut = ["Right mouse button", "Block supports"];
const enforceSeam: PaintShortcut = ["Left mouse button", "Enforce seam"];
const blockSeam: PaintShortcut = ["Right mouse button", "Block seam"];
const addFuzzy: PaintShortcut = ["Left mouse button", "Add fuzzy skin"];
const removeFuzzy: PaintShortcut = ["Shift+Left mouse button", "Remove fuzzy skin"];

/** Keys the Color Painting panel actually handles (`GLGizmoMmuSegmentation.cpp:160-184`). */
export function colorShortcuts(tool: PaintTool): readonly PaintShortcut[] {
  if (tool === "fill") return [paint, erase, fillAngle, toggleWireframe];
  if (tool === "gapFill") return [gapArea, toggleWireframe];
  return [paint, erase, brushSize, toggleWireframe];
}

export function supportShortcuts(tool: SupportTool): readonly PaintShortcut[] {
  if (tool === "gapFill") return [gapArea];
  if (tool === "fill") return [enforceSupport, blockSupport, erase, fillAngle];
  return [enforceSupport, blockSupport, erase, brushSize];
}

export const seamShortcuts: readonly PaintShortcut[] = [enforceSeam, blockSeam, erase, brushSize];

export function fuzzyShortcuts(tool: FuzzyTool): readonly PaintShortcut[] {
  if (tool === "fill") return [addFuzzy, removeFuzzy, fillAngle];
  if (tool === "triangle") return [addFuzzy, removeFuzzy];
  return [addFuzzy, removeFuzzy, brushSize];
}
