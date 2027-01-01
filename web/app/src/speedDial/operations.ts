import type { Dispatch, RefObject, SetStateAction } from "react";
import type { SpeedDialAction } from "./actions";
import type { SpeedDialConfig } from "./config";
import { K_ROWS } from "./rules";
import type { TabOption } from "./rules";
import { updateSpeedDialConfig } from "./storage";

type Setter<T> = Dispatch<SetStateAction<T>>;

export function runJumpToLayer(
  query: string,
  pool: readonly SpeedDialAction[],
  run: (action: SpeedDialAction, param?: string) => void,
) {
  const text = query.trim();
  if (!text) return;
  const pct = Number.parseFloat(text);
  if (!Number.isFinite(pct) || pct < 0 || pct > 100) return;
  const action = pool.find((candidate) => candidate.input === "percent");
  if (action) run(action, String(pct));
}

export function jumpToTab(
  tab: TabOption,
  pool: readonly SpeedDialAction[],
  run: (action: SpeedDialAction, param?: string) => void,
) {
  const action = pool.find((candidate) => candidate.input === "tab");
  if (action) run(action, tab.id);
}

export function toggleFavourite(
  id: string,
  favourites: readonly string[],
  selection: { zone: string; i: number },
  setSelection: Setter<{ zone: string; i: number }>,
  setConfig: Setter<SpeedDialConfig>,
  flashHint: (text: string) => void,
) {
  if (favourites.includes(id)) {
    setConfig(updateSpeedDialConfig({ favourites: favourites.filter((candidate) => candidate !== id) }));
    if (selection.zone === "fav" && favourites.length === 1) setSelection({ zone: "list", i: 0 });
  } else if (favourites.length >= 10) {
    flashHint("Favorites are full (10 max)");
  } else {
    setConfig(updateSpeedDialConfig({ favourites: [...favourites, id] }));
  }
}

export function moveFavourite(
  id: string,
  direction: -1 | 1,
  favourites: readonly string[],
  setConfig: Setter<SpeedDialConfig>,
  setSelection: Setter<{ zone: string; i: number }>,
  setFavMenu: Setter<{ id: string; x: number; y: number } | null>,
) {
  const from = favourites.indexOf(id);
  const to = from + direction;
  if (from < 0 || to < 0 || to >= favourites.length) return;
  const next = [...favourites];
  [next[from], next[to]] = [next[to]!, next[from]!];
  setConfig(updateSpeedDialConfig({ favourites: next }));
  setSelection({ zone: "fav", i: to });
  setFavMenu(null);
}

export function acceptCompletion(
  completion: { suffix: string } | null,
  query: string,
  setQuery: Setter<string>,
  setHoverId: Setter<string | null>,
  setRenderEnd: Setter<number>,
  setCaretAtEnd: Setter<boolean>,
  listEl: RefObject<HTMLDivElement | null>,
) {
  if (!completion) return;
  setQuery(query + completion.suffix);
  setHoverId(null);
  setRenderEnd(K_ROWS);
  setCaretAtEnd(true);
  if (listEl.current) listEl.current.scrollTop = 0;
}

export function scrollSelected(root: RefObject<HTMLDivElement | null>) {
  requestAnimationFrame(() => {
    root.current
      ?.querySelector(".sd-row.sd-selected, .sd-fav-tile.sd-selected")
      ?.scrollIntoView({ block: "nearest", inline: "nearest" });
  });
}
