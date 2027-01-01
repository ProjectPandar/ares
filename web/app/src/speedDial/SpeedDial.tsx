import { Fragment, type KeyboardEvent as ReactKeyboardEvent, useEffect, useMemo, useRef, useState } from "react";
import { speedDialPool, type SpeedDialAction } from "./actions";
import { recentActions, sortByFrecency } from "./config";
import {
  actionEyebrow,
  commandList,
  commandSections,
  completionFor,
  favDigitFromEvent,
  favIndexForDigit,
  K_FAV_LIMIT,
  K_ROWS,
  nextSel,
  resultCountText,
  revealTarget,
  ROW_H,
  searchActions,
  shouldRenderActionList,
  spacerHeight,
  visibleFavourites,
} from "./rules";
import { readSpeedDialConfig, recordActionRun, updateSpeedDialConfig } from "./storage";
import { ActionRow, DetailFooter, FavMenu, FavTile, SearchHead } from "./SpeedDialParts";
import "./speedDial.css";
import "./speedDialFavourites.css";

function clampIndex(index: number, length: number) {
  return Math.max(0, Math.min(index, Math.max(0, length - 1)));
}

const isMac = typeof navigator !== "undefined" && /Mac/i.test(navigator.platform);
const altPrefix = isMac ? "⌥+" : "Alt+";
const ctrlPrefix = isMac ? "⌘+" : "Ctrl+";

/** SpeedDialWebDialog's HTML page (`resources/web/dialog/SpeedDial`): a centred 540 px launcher. */
export function SpeedDial({ onClose }: { onClose: () => void }) {
  const basePool = useMemo(() => speedDialPool(), []);
  const [openedAt] = useState(() => Math.floor(Date.now() / 1000));
  const [config, setConfig] = useState(readSpeedDialConfig);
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

  const typed = shouldRenderActionList(query);
  const search = useMemo(() => searchActions(pool, query), [pool, query]);
  const list = useMemo(
    () => (typed ? search.list : commandList(pool, recents, query)),
    [typed, search, pool, query, recents],
  );
  const matchIndex = typed ? search.matchIndex : {};
  const sections = typed ? null : commandSections(list, recents.length, query);
  const sectionCount = sections ? Object.keys(sections).length : 0;
  const listIndex = selection.zone === "list" ? clampIndex(selection.i, list.length) : 0;
  const favIndex = selection.zone === "fav" ? clampIndex(selection.i, favourites.length) : 0;
  const visibleEnd = Math.min(list.length, renderEnd);
  const renderedSections = sections ? Object.keys(sections).filter((key) => Number(key) < visibleEnd).length : 0;
  const completion = typed && query && caretAtEnd && !/\s$/.test(query) ? completionFor(query, list) : null;
  const selectedAction = selection.zone === "fav" ? byId.get(favourites[favIndex] ?? "") : list[listIndex];
  const hoveredAction = hoverId ? byId.get(hoverId) : undefined;
  const detailAction = hoveredAction ?? (hoverId ? undefined : selectedAction);
  const noMatches = !list.length;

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

  const run = (action: SpeedDialAction) => {
    setConfig(recordActionRun(action.id));
    onClose();
    void action.run();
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
      if (query) clear();
      else onClose();
      return;
    }
    if (event.key === "Tab" && !event.altKey && !event.ctrlKey && !event.metaKey && !event.shiftKey && completion) {
      event.preventDefault();
      event.stopPropagation();
      acceptCompletion();
      return;
    }
    if ((event.ctrlKey || event.metaKey) && !event.altKey && !event.shiftKey && event.key.toLowerCase() === "b") {
      event.preventDefault();
      event.stopPropagation();
      if (selectedAction) toggleFavourite(selectedAction.id);
      return;
    }
    if (event.altKey && !event.ctrlKey && !event.metaKey) {
      const slot = favIndexForDigit(favDigitFromEvent(event));
      if (slot >= 0 && slot < favourites.length) {
        event.preventDefault();
        event.stopPropagation();
        const action = byId.get(favourites[slot]!);
        if (action) run(action);
        return;
      }
    }
    const leftRight = event.key === "ArrowLeft" || event.key === "ArrowRight";
    if (event.key === "ArrowDown" || event.key === "ArrowUp" || (leftRight && selection.zone === "fav")) {
      event.preventDefault();
      event.stopPropagation();
      const next = nextSel(
        { zone: selection.zone, i: selection.zone === "fav" ? favIndex : listIndex },
        event.key,
        list.length,
        favourites.length,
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
      if (selectedAction) run(selectedAction);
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

  const visibleRows = list.slice(0, visibleEnd);
  const spacer = spacerHeight(list.length, visibleEnd, sectionCount, renderedSections);
  const favAction = selection.zone === "fav" ? selectedAction : undefined;
  const menuIndex = favMenu ? favourites.indexOf(favMenu.id) : -1;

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
        {favAction && <div className="sd-fav-eyebrow">{favAction.title}</div>}
        {favourites.length > 0 && (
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
                  altPrefix={altPrefix}
                  onRun={(chosen, tileIndex) => {
                    setSelection({ zone: "fav", i: tileIndex });
                    run(chosen);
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
          count={typed && !noMatches ? resultCountText(pool.length, list.length, query) : null}
          onInput={onInput}
          onClear={clear}
          onCaret={setCaretAtEnd}
        />
        <div
          ref={listEl}
          className={noMatches ? "sd-list sd-list-empty" : "sd-list"}
          data-testid="speed-dial-list"
          role="listbox"
          aria-label="Actions"
          onScroll={onScroll}
          onMouseLeave={() => setHoverId(null)}
        >
          {noMatches ? (
            <div className="sd-empty" data-testid="speed-dial-empty">
              {typed ? `No actions match (Total: ${pool.length})` : "No actions yet"}
            </div>
          ) : (
            visibleRows.map((action, rowIndex) => {
              const entry = matchIndex[action.id];
              const eyebrow = actionEyebrow(action);
              const eyebrowRange = entry ? (entry.useEyebrowGroup ? entry.group : entry.source) : null;
              const selected = rowIndex === listIndex;
              const pinned = favourites.includes(action.id);
              return (
                <Fragment key={action.id}>
                  {sections?.[rowIndex] !== undefined && (
                    <div className="sd-section" role="presentation">
                      {sections[rowIndex]}
                    </div>
                  )}
                  <ActionRow
                    action={action}
                    rowIndex={rowIndex}
                    selected={selected}
                    pinned={pinned}
                    eyebrow={eyebrow}
                    eyebrowRange={eyebrowRange}
                    titleRange={entry ? entry.title : null}
                    pool={pool}
                    ctrlPrefix={ctrlPrefix}
                    onRun={(chosen, chosenIndex) => {
                      setSelection({ zone: "list", i: chosenIndex });
                      run(chosen);
                    }}
                    onHover={setHoverId}
                    onTogglePin={toggleFavourite}
                  />
                </Fragment>
              );
            })
          )}
          {spacer > 0 && !noMatches && <div className="sd-spacer" style={{ height: spacer }} />}
        </div>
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
