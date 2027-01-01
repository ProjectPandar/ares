import { type KeyboardEvent as ReactKeyboardEvent, useEffect, useMemo, useRef, useState } from "react";
import { speedDialPool, type SpeedDialAction } from "./actions";
import { recentActions, sortByFrecency } from "./config";
import { aresTabs, plateActions, recentProjectActions } from "./dynamic";
import {
  clampIndex,
  commandList,
  commandSections,
  completionFor,
  favDigitFromEvent,
  favIndexForDigit,
  filterTabs,
  K_FAV_LIMIT,
  K_ROWS,
  nextSel,
  phaseClickIgnored,
  phaseCount,
  phasePlaceholder,
  revealTarget,
  ROW_H,
  searchActions,
  shouldRenderActionList,
  spacerHeight,
  visibleFavourites,
  type TabOption,
} from "./rules";
import { readSpeedDialConfig, recordActionRun, updateSpeedDialConfig } from "./storage";
import { ALT_PREFIX, CTRL_PREFIX, DetailFooter, FavMenu, FavTile, SearchHead } from "./SpeedDialParts";
import { SpeedDialList, type SpeedDialPhase } from "./SpeedDialList";
import "./speedDial.css";
import "./speedDialFavourites.css";

/** SpeedDialWebDialog's HTML page (`resources/web/dialog/SpeedDial`): a centred 540 px launcher. */
export function SpeedDial({ onClose }: { onClose: () => void }) {
  const basePool = useMemo(() => [...speedDialPool(), ...plateActions(), ...recentProjectActions()], []);
  const [openedAt] = useState(() => Math.floor(Date.now() / 1000));
  const [config, setConfig] = useState(readSpeedDialConfig);
  const [phase, setPhase] = useState<SpeedDialPhase>("commands");
  const [tabs, setTabs] = useState<TabOption[]>([]);
  const phaseEnteredAt = useRef(0);
  const [query, setQuery] = useState("");
  const [selection, setSelection] = useState({ zone: "list", i: 0 });
  const [hoverId, setHoverId] = useState<string | null>(null);
  const [renderEnd, setRenderEnd] = useState(K_ROWS);
  const [caretAtEnd, setCaretAtEnd] = useState(true);
  const [favMenu, setFavMenu] = useState<{ id: string; x: number; y: number } | null>(null);
  const [flash, setFlash] = useState<string | null>(null);
  const flashTimer = useRef<number | null>(null);
  const root = useRef<HTMLDivElement>(null);
  const input = useRef<HTMLInputElement>(null);
  const listEl = useRef<HTMLDivElement>(null);

  const pool = useMemo(() => sortByFrecency(basePool, config.stats, openedAt), [basePool, config.stats, openedAt]);
  const byId = useMemo(() => new Map<string, SpeedDialAction>(pool.map((action) => [action.id, action])), [pool]);
  const favourites = useMemo(() => visibleFavourites(config.favourites, pool), [config.favourites, pool]);
  const recents = useMemo(
    () => recentActions(pool, config.stats, config.recentCount),
    [pool, config.stats, config.recentCount],
  );
  const typed = phase === "commands" && shouldRenderActionList(query);
  const search = useMemo(() => searchActions(pool, phase === "commands" ? query : ""), [pool, phase, query]);
  const list = useMemo(
    () => (phase === "commands" ? (typed ? search.list : commandList(pool, recents, query)) : []),
    [phase, typed, search, pool, query, recents],
  );
  const tabList = useMemo(() => (phase === "tab" ? filterTabs(tabs, query) : []), [phase, tabs, query]);
  const matchIndex = phase === "commands" && typed ? search.matchIndex : {};
  const sections = phase === "commands" && !typed ? commandSections(list, recents.length, query) : null;
  const sectionCount = sections ? Object.keys(sections).length : 0;
  const listIndex = clampIndex(selection.i, list.length);
  const tabIndex = clampIndex(selection.i, tabList.length);
  const favIndex = selection.zone === "fav" ? clampIndex(selection.i, favourites.length) : 0;
  const visibleEnd = Math.min(list.length, renderEnd);
  const renderedSections = sections ? Object.keys(sections).filter((key) => Number(key) < visibleEnd).length : 0;
  const completion =
    phase === "commands" && typed && query && caretAtEnd && !/\s$/.test(query) ? completionFor(query, list) : null;
  const selectedAction =
    phase !== "commands"
      ? undefined
      : selection.zone === "fav"
        ? byId.get(favourites[favIndex] ?? "")
        : list[listIndex];
  const hoveredAction = hoverId ? byId.get(hoverId) : undefined;
  const detailAction = phase === "commands" ? (hoveredAction ?? (hoverId ? undefined : selectedAction)) : undefined;
  const spacer = spacerHeight(list.length, visibleEnd, sectionCount, renderedSections);
  const favAction = selection.zone === "fav" ? selectedAction : undefined;
  const menuIndex = favMenu ? favourites.indexOf(favMenu.id) : -1;
  const placeholder = phasePlaceholder(phase);
  const count = phaseCount(phase, query, tabList.length, pool.length, list.length);
  useEffect(() => {
    input.current?.focus();
  }, []);

  const flashHint = (text: string) => {
    setFlash(text);
    if (flashTimer.current !== null) window.clearTimeout(flashTimer.current);
    flashTimer.current = window.setTimeout(() => setFlash(null), 2500);
  };

  const resetQuery = (next: string) => {
    setQuery(next);
    setSelection({ zone: "list", i: 0 });
    setHoverId(null);
    setRenderEnd(K_ROWS);
    if (listEl.current) listEl.current.scrollTop = 0;
  };

  const clear = () => {
    resetQuery("");
    setCaretAtEnd(true);
    input.current?.focus();
  };

  const enterPhase = (next: "percent" | "tab") => {
    setPhase(next);
    setTabs(next === "tab" ? aresTabs() : []);
    phaseEnteredAt.current = next === "tab" ? Date.now() : 0;
    resetQuery("");
    setCaretAtEnd(true);
    input.current?.focus();
  };

  const exitPhase = () => {
    setPhase("commands");
    setTabs([]);
    phaseEnteredAt.current = 0;
    resetQuery("");
    input.current?.focus();
  };

  const run = (action: SpeedDialAction, param?: string) => {
    setConfig(recordActionRun(action.id));
    onClose();
    void action.run(param);
  };

  const activate = (action: SpeedDialAction) => {
    if (action.input === "percent") enterPhase("percent");
    else if (action.input === "tab") enterPhase("tab");
    else run(action);
  };

  const runJumpToLayer = () => {
    const text = query.trim();
    if (!text) return;
    const pct = Number.parseFloat(text);
    if (!Number.isFinite(pct) || pct < 0 || pct > 100) return;
    const action = pool.find((candidate) => candidate.input === "percent");
    if (action) run(action, String(pct));
  };

  const jumpToTab = (tab: TabOption) => {
    const action = pool.find((candidate) => candidate.input === "tab");
    if (action) run(action, tab.id);
  };

  const toggleFavourite = (id: string) => {
    if (favourites.includes(id)) {
      setConfig(updateSpeedDialConfig({ favourites: favourites.filter((candidate) => candidate !== id) }));
      if (selection.zone === "fav" && favourites.length === 1) setSelection({ zone: "list", i: 0 });
    } else if (favourites.length >= K_FAV_LIMIT) {
      flashHint("Favorites are full (10 max)");
    } else {
      setConfig(updateSpeedDialConfig({ favourites: [...favourites, id] }));
    }
  };

  const moveFavourite = (id: string, direction: -1 | 1) => {
    const from = favourites.indexOf(id);
    const to = from + direction;
    if (from < 0 || to < 0 || to >= favourites.length) return;
    const next = [...favourites];
    [next[from], next[to]] = [next[to]!, next[from]!];
    setConfig(updateSpeedDialConfig({ favourites: next }));
    setSelection({ zone: "fav", i: to });
    setFavMenu(null);
  };

  const acceptCompletion = () => {
    if (!completion) return;
    setQuery(query + completion.suffix);
    setHoverId(null);
    setRenderEnd(K_ROWS);
    setCaretAtEnd(true);
    if (listEl.current) listEl.current.scrollTop = 0;
  };

  const scrollSelected = () => {
    requestAnimationFrame(() => {
      root.current
        ?.querySelector(".sd-row.sd-selected, .sd-fav-tile.sd-selected")
        ?.scrollIntoView({ block: "nearest", inline: "nearest" });
    });
  };

  const onKeyDown = (event: ReactKeyboardEvent<HTMLDivElement>) => {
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
      acceptCompletion();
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
      if (selectedAction) toggleFavourite(selectedAction.id);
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
      if (phase === "percent") runJumpToLayer();
      else if (phase === "tab") {
        const tab = tabList[tabIndex];
        if (tab) jumpToTab(tab);
      } else if (selectedAction) activate(selectedAction);
    }
  };

  const onInput = (value: string, atEnd: boolean) => {
    resetQuery(value);
    setCaretAtEnd(atEnd);
  };

  const onScroll = () => {
    const element = listEl.current;
    if (!element || renderEnd >= list.length) return;
    const firstVisible = Math.max(0, Math.floor(element.scrollTop / ROW_H));
    const target = revealTarget(list.length, firstVisible, 2 * K_ROWS);
    if (target > renderEnd) setRenderEnd(target);
  };

  return (
    <div
      className="speed-dial-layer"
      data-testid="speed-dial-layer"
      onKeyDown={onKeyDown}
      onMouseDown={(event) => {
        if (event.target === event.currentTarget) onClose();
      }}
    >
      <div ref={root} className="speed-dial" role="dialog" aria-label="Speed Dial" data-testid="speed-dial">
        {flash && (
          <div className="sd-flash" role="status" data-testid="speed-dial-flash">
            {flash}
          </div>
        )}
        {phase === "commands" && favAction && <div className="sd-fav-eyebrow">{favAction.title}</div>}
        {phase === "commands" && favourites.length > 0 && (
          <div className="sd-fav-bar" data-testid="speed-dial-favourites">
            {favourites.map((id, index) => {
              const action = byId.get(id);
              if (!action) return null;
              return (
                <FavTile
                  key={id}
                  action={action}
                  index={index}
                  selected={selection.zone === "fav" && favIndex === index}
                  pool={pool}
                  altPrefix={ALT_PREFIX}
                  onRun={(chosen, tileIndex) => {
                    setSelection({ zone: "fav", i: tileIndex });
                    activate(chosen);
                  }}
                  onHover={setHoverId}
                  onContext={(favId, tileIndex, x, y) => {
                    setSelection({ zone: "fav", i: tileIndex });
                    setFavMenu({
                      id: favId,
                      x: Math.max(0, Math.min(x, window.innerWidth - 140)),
                      y: Math.max(0, Math.min(y, window.innerHeight - 110)),
                    });
                  }}
                />
              );
            })}
          </div>
        )}
        <SearchHead
          query={query}
          completion={completion}
          inputRef={input}
          count={count}
          placeholder={placeholder}
          onInput={onInput}
          onClear={clear}
          onCaret={setCaretAtEnd}
        />
        <SpeedDialList
          listRef={listEl}
          phase={phase}
          query={query}
          pool={pool}
          actions={list}
          tabs={tabList}
          matchIndex={matchIndex}
          sections={sections}
          selectedListIndex={listIndex}
          selectedTabIndex={tabIndex}
          favourites={favourites}
          ctrlPrefix={CTRL_PREFIX}
          visibleEnd={visibleEnd}
          spacer={!list.length ? 0 : spacer}
          onScroll={onScroll}
          onLeave={() => setHoverId(null)}
          onRunAction={(action, index) => {
            setSelection({ zone: "list", i: index });
            activate(action);
          }}
          onHover={setHoverId}
          onTogglePin={toggleFavourite}
          onRunTab={(tab, index) => {
            if (phaseClickIgnored(Date.now(), phaseEnteredAt.current)) return;
            setSelection({ zone: "list", i: index });
            jumpToTab(tab);
          }}
        />
        {detailAction && (
          <DetailFooter
            action={detailAction}
            expanded={config.tooltipExpanded}
            onToggle={() => setConfig(updateSpeedDialConfig({ tooltipExpanded: !config.tooltipExpanded }))}
          />
        )}
      </div>
      {favMenu && (
        <FavMenu
          menu={favMenu}
          index={menuIndex}
          length={favourites.length}
          onMove={moveFavourite}
          onUnpin={(id) => {
            toggleFavourite(id);
            setFavMenu(null);
          }}
          onClose={() => setFavMenu(null)}
        />
      )}
    </div>
  );
}
