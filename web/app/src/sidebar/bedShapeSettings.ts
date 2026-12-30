import type { BedShapeAccept, ConfigOverrides, OptionMap } from "@ares-slicer/wasm";

/** The printer's current printable area, texture and model, with the draft's edits applied. */
export function bedShapeValues(values: OptionMap, draft: ConfigOverrides) {
  const area = draft.printable_area ?? values.printable_area;
  const raw = Array.isArray(area) ? area : typeof area === "string" ? area.split(",") : [];
  const points = raw
    .map((point): [number, number] | null => {
      const [x, y] = Array.isArray(point) ? point.map(Number) : String(point).split("x").map(Number);
      return Number.isFinite(x) && Number.isFinite(y) ? [x, y] : null;
    })
    .filter((point): point is [number, number] => point !== null);
  const texture = draft.bed_custom_texture ?? values.bed_custom_texture ?? "";
  const model = draft.bed_custom_model ?? values.bed_custom_model ?? "";
  return { points, texture: String(texture), model: String(model) };
}

export function bedShapeEdits(accepted: BedShapeAccept) {
  return {
    printable_area: accepted.printableArea,
    bed_custom_texture: accepted.bedCustomTexture,
    bed_custom_model: accepted.bedCustomModel,
  };
}
