import { type KeyboardEvent as ReactKeyboardEvent, useEffect, useMemo, useRef, useState } from "react";
import { speedDialPool, type SpeedDialAction } from "./actions";
import { recentActions, sortByFrecency } from "./config";
import { ModePrompt } from "./ModePrompt";
import { speedDialKeyDown } from "./keyboard";
import {
  acceptCompletion,
  jumpToTab,
  moveFavourite,
  runJumpToLayer,
  scrollSelected,
  toggleFavourite,
} from "./operations";
import { setMode } from "../state/appearance";
import { useApp } from "../state/store";
import { useSettingsActions } from "./useSettingsActions";
import { useSpeedDialProbe } from "./useSpeedDialProbe";
import { aresTabs, plateActions, recentProjectActions } from "./dynamic";
import {
  clampIndex,
  commandList,
  commandSections,
  completionFor,
  filterTabs,
  K_ROWS,
  needsModeSwitch,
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
  const { actions: settingsActions, ready: settingsReady } = useSettingsActions();
  const userMode = useApp((state) => state.mode);
  const basePool = useMemo(
    () => [...speedDialPool(), ...plateActions(), ...recentProjectActions(), ...settingsActions],
    [settingsActions],
  );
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
  const [modePrompt, setModePrompt] = useState<{ action: SpeedDialAction; mode: "advanced" | "expert" } | null>(null);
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
  useSpeedDialProbe(pool, favourites, recents, userMode, config.tooltipExpanded);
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
    else if (action.mode && action.mode !== "simple" && action.mode !== "develop" && needsModeSwitch(action, userMode))
      setModePrompt({ action, mode: action.mode });
    else run(action);
  };

  const confirmMode = () => {
    if (!modePrompt) return;
    const { action, mode } = modePrompt;
    setMode(mode);
    setModePrompt(null);
    run(action);
  };

  const runLayer = () => runJumpToLayer(query, pool, run);
  const runTab = (tab: TabOption) => jumpToTab(tab, pool, run);
  const pin = (id: string) => toggleFavourite(id, favourites, selection, setSelection, setConfig, flashHint);
  const moveFav = (id: string, direction: -1 | 1) =>
    moveFavourite(id, direction, favourites, setConfig, setSelection, setFavMenu);
  const complete = () => acceptCompletion(completion, query, setQuery, setHoverId, setRenderEnd, setCaretAtEnd, listEl);

  const onKeyDown = (event: ReactKeyboardEvent<HTMLDivElement>) =>
    speedDialKeyDown(event, {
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
      root,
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
      scrollSelected: () => scrollSelected(root),
    });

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
      <div
        ref={root}
        className="speed-dial"
        role="dialog"
        aria-label="Speed Dial"
        data-testid="speed-dial"
        data-settings-ready={settingsReady ? "true" : "false"}
      >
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
          userMode={userMode}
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
          onTogglePin={pin}
          onRunTab={(tab, index) => {
            if (phaseClickIgnored(Date.now(), phaseEnteredAt.current)) return;
            setSelection({ zone: "list", i: index });
            runTab(tab);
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
      {modePrompt && (
        <ModePrompt
          title={modePrompt.action.title}
          requiredMode={modePrompt.mode}
          currentMode={userMode}
          onConfirm={confirmMode}
          onCancel={() => {
            setModePrompt(null);
            onClose();
          }}
        />
      )}
      {favMenu && (
        <FavMenu
          menu={favMenu}
          index={menuIndex}
          length={favourites.length}
          onMove={moveFav}
          onUnpin={(id) => {
            pin(id);
            setFavMenu(null);
          }}
          onClose={() => setFavMenu(null)}
        />
      )}
    </div>
  );
}
