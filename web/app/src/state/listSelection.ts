/** A selectable row of the object list. */
export type ListRow =
  | { kind: "object"; object: number }
  | { kind: "part"; object: number; volume: number }
  | { kind: "instance"; object: number; instance: number }
  | { kind: "layer"; object: number; min: number; max: number };

/** `SELECTION_MODE` (`GUI_ObjectList.hpp`). */
export type ListMode = "instance" | "volume" | "layer";

/** The row's `data-list-row`. */
export function rowKey(row: ListRow): string {
  switch (row.kind) {
    case "object":
      return `object:${row.object}`;
    case "part":
      return `part:${row.object}:${row.volume}`;
    case "instance":
      return `instance:${row.object}:${row.instance}`;
    case "layer":
      return `layer:${row.object}:${row.min}:${row.max}`;
  }
}

export function parseRow(key: string): ListRow {
  const [kind, ...values] = key.split(":");
  const [object, first, second] = values.map(Number);
  switch (kind as ListRow["kind"]) {
    case "object":
      return { kind: "object", object };
    case "part":
      return { kind: "part", object, volume: first };
    case "instance":
      return { kind: "instance", object, instance: first };
    case "layer":
      return { kind: "layer", object, min: first, max: second };
  }
}

export const same = (a: ListRow, b: ListRow) => rowKey(a) === rowKey(b);
export const contains = (rows: readonly ListRow[], row: ListRow) => rows.some((item) => same(item, row));

/** `update_selection_mode` (`:5543-5557`). */
function modeOf(row: ListRow): ListMode {
  if (row.kind === "part") return "volume";
  return row.kind === "layer" ? "layer" : "instance";
}

interface Click {
  /** The visible rows from top to bottom. */
  rows: readonly ListRow[];
  selected: readonly ListRow[];
  anchor: ListRow | null;
  clicked: ListRow;
  shift: boolean;
  toggle: boolean;
}

/** GtkTreeView's multiple selection: what the click alone selects, from top to bottom. */
function rawSelection({ rows, selected, anchor, clicked, shift, toggle }: Click): ListRow[] {
  const from = shift && anchor ? rows.findIndex((row) => same(row, anchor)) : -1;
  if (from >= 0) {
    const to = rows.findIndex((row) => same(row, clicked));
    const range = rows.slice(Math.min(from, to), Math.max(from, to) + 1);
    return toggle ? rows.filter((row) => contains(selected, row) || contains(range, row)) : range;
  }
  if (!toggle) return [clicked];
  if (contains(selected, clicked)) return selected.filter((row) => !same(row, clicked));
  return rows.filter((row) => contains(selected, row) || same(row, clicked));
}

/** `check_last_selection` (`:5560-5619`): the clicked row does not fit the selection. */
function conflicts(selected: readonly ListRow[], clicked: ListRow, mode: ListMode): boolean {
  if (clicked.kind === "object") return false;
  if (modeOf(clicked) !== mode) return true;
  return mode !== "instance" && selected.some(({ object }) => object !== clicked.object);
}

/** `fix_multiselection_conflicts` (`:5621-5693`). Plate rows are no rows here: a range passes over them. */
function repaired(selected: readonly ListRow[], clicked: ListRow, mode: ListMode): ListRow[] {
  if (mode === "instance") {
    const whole = new Set(selected.filter(({ kind }) => kind === "object").map(({ object }) => object));
    return selected.filter(({ kind, object }) => kind === "object" || (kind === "instance" && !whole.has(object)));
  }
  const { object } = same(selected[0], clicked) ? selected.at(-1)! : selected[0];
  return selected.filter((row) => modeOf(row) === mode && row.object === object);
}

/** One click in the list. `conflict` is the mode the clicked row does not fit, for the "Selection conflicts" window. */
export function clickRow(click: Click): { selected: ListRow[]; anchor: ListRow; conflict: ListMode | null } {
  const { selected: before, clicked, shift } = click;
  const selected = rawSelection(click);
  const anchor = shift && click.anchor && contains(click.rows, click.anchor) ? click.anchor : clicked;
  if (selected.length <= 1) return { selected, anchor, conflict: null };
  const mode = modeOf(before[0] ?? anchor);
  const conflict = conflicts(selected, clicked, mode) ? mode : null;
  if (conflict && !shift) return { selected: selected.filter((row) => !same(row, clicked)), anchor, conflict };
  return { selected: repaired(selected, clicked, mode), anchor, conflict };
}

/** Ctrl+A in the list, `select_item_all_children` (`:5513-5541`); `GetSelection` knows no item when several rows are selected. */
export function allRowsLike(
  rows: readonly ListRow[],
  objects: readonly number[],
  selected: readonly ListRow[],
): ListRow[] {
  const [only] = selected;
  if (selected.length !== 1 || only.kind === "object") return objects.map((object) => ({ kind: "object", object }));
  return rows.filter(({ kind, object }) => kind === only.kind && object === only.object);
}
