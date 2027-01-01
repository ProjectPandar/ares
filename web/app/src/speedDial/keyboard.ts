import type { KeyboardEvent as ReactKeyboardEvent, RefObject } from "react";
import type { SpeedDialAction } from "./actions";
import { favDigitFromEvent, favIndexForDigit, K_ROWS, nextSel, revealTarget, type TabOption } from "./rules";
import type { SpeedDialPhase } from "./SpeedDialList";

export interface KeyContext {
  phase: SpeedDialPhase;
  query: string;
  completion: { suffix: string } | null;
  selection: { zone: string; i: number };
  favourites: readonly string[];
  list: readonly SpeedDialAction[];
  tabList: readonly TabOption[];
  listIndex: number;
  tabIndex: number;
  favIndex: number;
  renderEnd: number;
  selectedAction: SpeedDialAction | undefined;
  favMenu: { id: string; x: number; y: number } | null;
  modePrompt: unknown;
  byId: ReadonlyMap<string, SpeedDialAction>;
  root: RefObject<HTMLDivElement | null>;
  setModePrompt: (value: null) => void;
  onClose: () => void;
  exitPhase: () => void;
  clear: () => void;
  setFavMenu: (value: null) => void;
  complete: () => void;
  pin: (id: string) => void;
  activate: (action: SpeedDialAction) => void;
  runLayer: () => void;
  runTab: (tab: TabOption) => void;
  setSelection: (value: { zone: string; i: number }) => void;
  setHoverId: (value: null) => void;
  setRenderEnd: (value: number) => void;
  scrollSelected: () => void;
}

export function speedDialKeyDown(event: ReactKeyboardEvent<HTMLDivElement>, ctx: KeyContext) {
  const {
    phase,
    query,
    completion,
    selection,
    favourites,
    list,
    tabList,
    listIndex,
    tabIndex,
    favIndex,
    renderEnd,
    selectedAction,
    favMenu,
    modePrompt,
    byId,
    setModePrompt,
    onClose,
    exitPhase,
    clear,
    setFavMenu,
    complete,
    pin,
    activate,
    runLayer,
    runTab,
    setSelection,
    setHoverId,
    setRenderEnd,
    scrollSelected,
  } = ctx;
  if (modePrompt) {
    if (event.key === "Escape") {
      event.preventDefault();
      event.stopPropagation();
      setModePrompt(null);
      onClose();
    }
    return;
  }
  if (event.key === "Escape" && favMenu) {
    event.preventDefault();
    event.stopPropagation();
    setFavMenu(null);
    return;
  }
  if (event.key === "Escape") {
    event.preventDefault();
    event.stopPropagation();
    if (phase !== "commands") exitPhase();
    else if (query) clear();
    else onClose();
    return;
  }
  if (
    event.key === "Tab" &&
    phase === "commands" &&
    !event.altKey &&
    !event.ctrlKey &&
    !event.metaKey &&
    !event.shiftKey &&
    completion
  ) {
    event.preventDefault();
    event.stopPropagation();
    complete();
    return;
  }
  if (
    phase === "commands" &&
    (event.ctrlKey || event.metaKey) &&
    !event.altKey &&
    !event.shiftKey &&
    event.key.toLowerCase() === "b"
  ) {
    event.preventDefault();
    event.stopPropagation();
    if (selectedAction) pin(selectedAction.id);
    return;
  }
  if (phase === "commands" && event.altKey && !event.ctrlKey && !event.metaKey) {
    const slot = favIndexForDigit(favDigitFromEvent(event));
    if (slot >= 0 && slot < favourites.length) {
      event.preventDefault();
      event.stopPropagation();
      const action = byId.get(favourites[slot]!);
      if (action) activate(action);
      return;
    }
  }
  const leftRight = event.key === "ArrowLeft" || event.key === "ArrowRight";
  if (event.key === "ArrowDown" || event.key === "ArrowUp" || (leftRight && selection.zone === "fav")) {
    if (phase === "percent") return;
    event.preventDefault();
    event.stopPropagation();
    const length = phase === "tab" ? tabList.length : list.length;
    const currentIndex = phase === "tab" ? tabIndex : listIndex;
    const next = nextSel(
      { zone: selection.zone, i: selection.zone === "fav" ? favIndex : currentIndex },
      event.key,
      length,
      phase === "commands" ? favourites.length : 0,
    );
    setSelection(next);
    setHoverId(null);
    if (next.zone === "list" && next.i >= renderEnd) setRenderEnd(revealTarget(list.length, next.i, K_ROWS));
    scrollSelected();
    return;
  }
  if (event.key === "Enter") {
    event.preventDefault();
    event.stopPropagation();
    if (phase === "percent") runLayer();
    else if (phase === "tab") {
      const tab = tabList[tabIndex];
      if (tab) runTab(tab);
    } else if (selectedAction) activate(selectedAction);
  }
}
