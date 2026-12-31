/**
 * GLCanvas3D `_update_select_plate_toolbar_stats_item` and
 * `_render_imgui_select_plate_toolbar` (`GLCanvas3D.cpp:7822-7831,10623-10661`).
 */
export type AllPlatesItemState = "unsliced" | "slicing" | "sliced" | "failed";

interface SliceLike {
  gcodeCheckResult?: { errorCode?: number; filamentPrintableConflict?: readonly unknown[] };
  toolpaths?: { vertexCount: number } | null;
}

export interface AllPlatesStateInput {
  plates: readonly { instances: readonly unknown[] }[];
  plateSlices: Record<number, SliceLike>;
  plateErrors: Record<number, unknown>;
  selected: boolean;
  slicing: boolean;
}

export function allPlatesState({ plates, plateSlices, plateErrors, selected, slicing }: AllPlatesStateInput) {
  const nonempty = plates.flatMap((plate, index) => (plate.instances.length > 0 ? [index] : []));
  const total = nonempty.length;
  const showItem = total > 1;
  const ready = (slice: SliceLike | undefined) => {
    const check = slice?.gcodeCheckResult;
    return (check?.errorCode ?? 0) === 0 && (check?.filamentPrintableConflict?.length ?? 0) === 0;
  };
  const slicedCount = nonempty.filter((index) => plateSlices[index] && ready(plateSlices[index])).length;
  const failed = nonempty.some((index) => plateErrors[index] || (plateSlices[index] && !ready(plateSlices[index])));
  const state: AllPlatesItemState = failed
    ? "failed"
    : slicedCount === 0
      ? "unsliced"
      : slicedCount === total
        ? "sliced"
        : "slicing";
  const validMoves = total > 0 && nonempty.every((index) => (plateSlices[index]?.toolpaths?.vertexCount ?? 0) > 0);
  const active = selected && showItem && !failed;
  return {
    showItem,
    nonempty,
    total,
    slicedCount,
    state,
    selected: active,
    validMoves,
    showTable: active && state === "sliced" && !slicing && validMoves,
  };
}
