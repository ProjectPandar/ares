import { type MouseEvent, useRef } from "react";
import { cmdDown } from "../shell/keys";
import { setTargets } from "../state/filamentAssignment";
import { selectLayerRange } from "../state/layerRanges";
import { clickRow, type ListMode, type ListRow, parseRow } from "../state/listSelection";
import { useApp } from "../state/store";

const HINT: Record<"object" | "part", string> = {
  object: "If the first selected item is an object, the second should also be an object.",
  part: "If the first selected item is a part, the second should be a part in the same object.",
};
const conflictText = (mode: ListMode) => `Selection conflicts\n\n${HINT[mode === "instance" ? "object" : "part"]}`;

/** The selected rows, from the app's one selection. */
export function selectedRows(): ListRow[] {
  const { filamentSelection, layerRangeSelection } = useApp.getState();
  const rows = filamentSelection.map(({ object, volume, instance }): ListRow => {
    if (volume !== undefined) return { kind: "part", object, volume };
    return instance === undefined ? { kind: "object", object } : { kind: "instance", object, instance };
  });
  if (layerRangeSelection?.kind !== "range") return rows;
  const { object, min, max } = layerRangeSelection;
  return [...rows, { kind: "layer", object, min, max }];
}

/** Makes `rows` the app's selection. The app knows one selected height range, so of several the last one stays. */
export function selectRows(rows: readonly ListRow[]) {
  const layer = rows.findLast((row) => row.kind === "layer");
  if (layer) return selectLayerRange(layer.object, layer.min, layer.max);
  const state = useApp.getState();
  setTargets(
    rows.flatMap((row) => {
      if (row.kind === "layer") return [];
      if (row.kind === "part") {
        const object = state.scene?.objects.find(({ id }) => id === row.object);
        const instance =
          state.selectedInstance !== null && state.selectedInstance < (object?.instances.length ?? 0)
            ? state.selectedInstance
            : 0;
        return [{ object: row.object, volume: row.volume, instance }];
      }
      const { kind: _, ...target } = row;
      return [target];
    }),
    "list",
  );
}

/** The rows of the object list on screen, from top to bottom. */
export const visibleRows = (list: Element) =>
  [...list.querySelectorAll<HTMLElement>("[data-list-row]")].map((row) => parseRow(row.dataset.listRow!));

export function useListClick() {
  const anchor = useRef<ListRow | null>(null);
  return (event: MouseEvent<HTMLDivElement>) => {
    const key = (event.target as Element).closest<HTMLElement>("[data-list-row]")?.dataset.listRow;
    if (key === undefined) return;
    const result = clickRow({
      rows: visibleRows(event.currentTarget),
      selected: selectedRows(),
      anchor: anchor.current,
      clicked: parseRow(key),
      shift: event.shiftKey,
      toggle: cmdDown(event),
    });
    anchor.current = result.anchor;
    selectRows(result.selected);
    if (result.conflict) useApp.setState({ listSelectionConflict: conflictText(result.conflict) });
  };
}
