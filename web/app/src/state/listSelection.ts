export type ListRow =
  | { kind: "object"; object: number }
  | { kind: "part"; object: number; volume: number }
  | { kind: "instance"; object: number; instance: number }
  | { kind: "layer"; object: number; min: number; max: number };

export type SelectionModeName = "instance" | "volume" | "layer";

const rowKey = (row: ListRow) =>
  row.kind === "object"
    ? `object:${row.object}`
    : row.kind === "part"
      ? `part:${row.object}:${row.volume}`
      : row.kind === "instance"
        ? `instance:${row.object}:${row.instance}`
        : `layer:${row.object}:${row.min}:${row.max}`;

const same = (a: ListRow, b: ListRow) => rowKey(a) === rowKey(b);
const modeOf = (row: ListRow): SelectionModeName =>
  row.kind === "part" ? "volume" : row.kind === "layer" ? "layer" : "instance";

/** Rules A to D of `GUI_ObjectList.cpp` (`225-300`, `5543-5693`). */
export function clickRow(
  rows: readonly ListRow[],
  state: { selected: readonly ListRow[]; anchor: ListRow | null; mode: SelectionModeName },
  clicked: ListRow,
  keys: { shift: boolean; toggle: boolean },
): { selected: ListRow[]; anchor: ListRow; mode: SelectionModeName; conflict: SelectionModeName | null } {
  const clickedIndex = rows.findIndex((row) => same(row, clicked));
  const anchorIndex = state.anchor ? rows.findIndex((row) => same(row, state.anchor!)) : -1;
  let selected: ListRow[];
  let anchor: ListRow;
  if (keys.shift && anchorIndex >= 0 && clickedIndex >= 0) {
    const [from, to] = anchorIndex <= clickedIndex ? [anchorIndex, clickedIndex] : [clickedIndex, anchorIndex];
    const range = rows.slice(from, to + 1);
    selected = keys.toggle
      ? rows.filter((row) => state.selected.some((item) => same(item, row)) || range.some((item) => same(item, row)))
      : [...range];
    anchor = state.anchor!;
  } else if (keys.toggle) {
    selected = state.selected.some((row) => same(row, clicked))
      ? state.selected.filter((row) => !same(row, clicked))
      : rows.filter((row) => state.selected.some((item) => same(item, row)) || same(row, clicked));
    anchor = clicked;
  } else {
    selected = [clicked];
    anchor = clicked;
  }
  let mode: SelectionModeName = selected.length <= 1 ? modeOf(selected[0] ?? clicked) : state.mode;
  let conflict: SelectionModeName | null = null;
  const first = selected[0];
  const conflictCheck =
    clicked.kind === "object"
      ? null
      : clicked.kind === "part" && mode === "instance"
        ? mode
        : clicked.kind === "layer" && mode !== "layer"
          ? mode
          : clicked.kind === "instance" && mode !== "instance"
            ? mode
            : (clicked.kind === "part" || clicked.kind === "layer") &&
                (mode === "volume" || mode === "layer") &&
                first !== undefined &&
                first.object !== clicked.object
              ? mode
              : null;
  if (conflictCheck) {
    conflict = conflictCheck;
    if (!keys.shift) {
      selected = selected.filter((row) => !same(row, clicked));
      mode = selected.length <= 1 ? modeOf(selected[0] ?? clicked) : mode;
      return { selected, anchor, mode, conflict };
    }
  }
  if (selected.length > 1) {
    if (mode === "volume" || mode === "layer") {
      const kind = mode === "volume" ? "part" : "layer";
      const firstOfKind = selected.find((row) => row.kind === kind);
      if (firstOfKind) selected = selected.filter((row) => row.kind === kind && row.object === firstOfKind.object);
      else selected = [];
    } else {
      const objects = selected.filter((row) => row.kind === "object");
      selected = selected.filter((row) => {
        if (row.kind === "part" || row.kind === "layer") return false;
        if (row.kind === "instance" && objects.some((item) => item.object === row.object)) return false;
        return true;
      });
    }
  }
  return { selected, anchor, mode, conflict };
}

/** Rule E (`select_item_all_children`, `GUI_ObjectList.cpp:5513-5541`). */
export function allRowsLike(rows: readonly ListRow[], selected: readonly ListRow[]): ListRow[] {
  const first = selected[0];
  if (!first || first.kind === "object") return rows.filter((row) => row.kind === "object");
  if (first.kind === "part") return rows.filter((row) => row.kind === "part" && row.object === first.object);
  if (first.kind === "layer") return rows.filter((row) => row.kind === "layer" && row.object === first.object);
  return rows.filter((row) => row.kind === "instance" && row.object === first.object);
}
