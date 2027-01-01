import {
  Fragment,
  type KeyboardEvent as ReactKeyboardEvent,
  type ReactNode,
  useEffect,
  useMemo,
  useRef,
  useState,
} from "react";
import { OrcaIcon } from "../shell/icons";
import { speedDialPool } from "./actions";
import {
  actionEyebrow,
  actionLabel,
  commandList,
  commandSections,
  completionFor,
  K_ROWS,
  modeBadge,
  nextSel,
  ROW_H,
  resultCountText,
  revealTarget,
  searchActions,
  shouldRenderActionList,
  spacerHeight,
  T,
  tileIcon,
  type Range,
  type SearchableAction,
} from "./rules";
import "./speedDial.css";

function marked(text: string, ranges: Range[] | null | undefined): ReactNode {
  if (!ranges || !ranges.length) return text;
  const nodes: ReactNode[] = [];
  let last = 0;
  ranges.forEach(([start, end], index) => {
    if (start > last) nodes.push(text.slice(last, start));
    nodes.push(<mark key={index}>{text.slice(start, end)}</mark>);
    last = end;
  });
  if (last < text.length) nodes.push(text.slice(last));
  return nodes;
}

function selectionIndex(selection: { zone: string; i: number }, length: number) {
  return Math.max(0, Math.min(selection.i, Math.max(0, length - 1)));
}

/** SpeedDialWebDialog's HTML page (`resources/web/dialog/SpeedDial`): a centred 540 px launcher. */
export function SpeedDial({ onClose }: { onClose: () => void }) {
  const pool = useMemo(() => speedDialPool(), []);
  const [query, setQuery] = useState("");
  const [selection, setSelection] = useState({ zone: "list", i: 0 });
  const [hoverId, setHoverId] = useState<string | null>(null);
  const [renderEnd, setRenderEnd] = useState(K_ROWS);
  const [caretAtEnd, setCaretAtEnd] = useState(true);
  const root = useRef<HTMLDivElement>(null);
  const input = useRef<HTMLInputElement>(null);
  const listEl = useRef<HTMLDivElement>(null);

  const typed = shouldRenderActionList(query);
  const search = useMemo(() => searchActions(pool, query), [pool, query]);
  const list = useMemo(() => (typed ? search.list : commandList(pool, [], query)), [typed, search, pool, query]);
  const matchIndex = typed ? search.matchIndex : {};
  const sections = typed ? null : commandSections(list, 0, query);
  const sectionCount = sections ? Object.keys(sections).length : 0;
  const index = selection.zone === "list" ? selectionIndex(selection, list.length) : 0;
  const visibleEnd = Math.min(list.length, renderEnd);
  const renderedSections = sections ? Object.keys(sections).filter((key) => Number(key) < visibleEnd).length : 0;
  const completion = typed && query && caretAtEnd && !/\s$/.test(query) ? completionFor(query, list) : null;
  const selectedAction = list[index];
  const hoveredAction = hoverId ? pool.find((action) => action.id === hoverId) : undefined;
  const detailAction = hoveredAction ?? (hoverId ? undefined : selectedAction);
  const noMatches = !list.length;
  const userMode = "simple";

  useEffect(() => {
    input.current?.focus();
  }, []);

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

  const run = (action: SearchableAction) => {
    if (!action) return;
    onClose();
    const command = pool.find((candidate) => candidate.id === action.id);
    if (command) void command.run();
  };

  const acceptCompletion = () => {
    if (!completion) return;
    const next = query + completion.suffix;
    setQuery(next);
    setHoverId(null);
    setRenderEnd(K_ROWS);
    setCaretAtEnd(true);
    if (listEl.current) listEl.current.scrollTop = 0;
  };

  const scrollSelected = () => {
    requestAnimationFrame(() => {
      root.current?.querySelector(".sd-row.sd-selected")?.scrollIntoView({ block: "nearest" });
    });
  };

  const onKeyDown = (event: ReactKeyboardEvent<HTMLDivElement>) => {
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
    if ((event.key === "ArrowDown" || event.key === "ArrowUp") && selection.zone === "list") {
      event.preventDefault();
      event.stopPropagation();
      const next = nextSel({ zone: "list", i: index }, event.key, list.length, 0);
      setSelection(next);
      setHoverId(null);
      const nextIndex = next.i;
      if (nextIndex >= renderEnd) setRenderEnd(revealTarget(list.length, nextIndex, K_ROWS));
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
        <div className="sd-head">
          <div className="sd-search">
            <span className="sd-search-icon" aria-hidden="true">
              <svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2">
                <circle cx="11" cy="11" r="7" />
                <line x1="21" y1="21" x2="16.5" y2="16.5" />
              </svg>
            </span>
            <span className="sd-search-field">
              {completion && (
                <span className="sd-ghost" id="sd-ghost" hidden={false} aria-hidden="true">
                  <span className="sd-ghost-typed">{query}</span>
                  <span className="sd-ghost-suffix">{completion.suffix}</span>
                </span>
              )}
              <input
                ref={input}
                className="sd-input"
                type="text"
                placeholder={T("sd_search", "Search actions")}
                spellCheck={false}
                autoComplete="off"
                aria-label={T("sd_search", "Search actions")}
                data-testid="speed-dial-input"
                value={query}
                onChange={(event) =>
                  onInput(event.target.value, event.target.selectionStart === event.target.value.length)
                }
                onKeyUp={(event) =>
                  setCaretAtEnd(
                    event.currentTarget.selectionStart === event.currentTarget.value.length &&
                      event.currentTarget.value === query,
                  )
                }
                onClick={(event) =>
                  setCaretAtEnd(
                    event.currentTarget.selectionStart === event.currentTarget.value.length &&
                      event.currentTarget.value === query,
                  )
                }
              />
            </span>
            {query && (
              <button
                type="button"
                className="sd-clear"
                title={T("sd_clear", "Clear")}
                aria-label={T("sd_clear", "Clear")}
                data-testid="speed-dial-clear"
                onClick={clear}
              >
                <svg
                  viewBox="0 0 16 16"
                  width="12"
                  height="12"
                  fill="none"
                  stroke="currentColor"
                  strokeWidth="1.6"
                  strokeLinecap="round"
                  aria-hidden="true"
                >
                  <line x1="5" y1="5" x2="11" y2="11" />
                  <line x1="11" y1="5" x2="5" y2="11" />
                </svg>
              </button>
            )}
          </div>
          {typed && !noMatches && (
            <div className="sd-count" data-testid="speed-dial-count">
              {resultCountText(pool.length, list.length, query)}
            </div>
          )}
        </div>
        <div
          ref={listEl}
          className={noMatches ? "sd-list sd-list-empty" : "sd-list"}
          data-testid="speed-dial-list"
          role="listbox"
          aria-label="Actions"
          hidden={false}
          onScroll={onScroll}
          onMouseLeave={() => setHoverId(null)}
        >
          {noMatches ? (
            <div className="sd-empty" data-testid="speed-dial-empty">
              {typed
                ? T("sd_no_match_total", "No actions match (Total: %s)", String(pool.length))
                : T("sd_no_actions", "No actions yet")}
            </div>
          ) : (
            visibleRows.map((action, rowIndex) => {
              const entry = matchIndex[action.id];
              const eyebrow = actionEyebrow(action);
              const eyebrowRange = entry ? (entry.useEyebrowGroup ? entry.group : entry.source) : null;
              const selected = rowIndex === index;
              return (
                <Fragment key={action.id}>
                  {sections?.[rowIndex] !== undefined && (
                    <div className="sd-section" role="presentation">
                      {sections[rowIndex]}
                    </div>
                  )}
                  <div
                    className={selected ? "sd-row sd-selected" : "sd-row"}
                    role="option"
                    aria-selected={selected}
                    aria-label={actionLabel(action, pool)}
                    data-testid="speed-dial-row"
                    data-id={action.id}
                    onClick={() => {
                      setSelection({ zone: "list", i: rowIndex });
                      run(action);
                    }}
                    onMouseEnter={() => setHoverId(action.id)}
                  >
                    <span className="sd-tile" aria-hidden="true">
                      <OrcaIcon name={tileIcon(action)} size={16} />
                    </span>
                    <span className="sd-row-left">
                      <span className="sd-eyebrow">{marked(eyebrow, eyebrowRange)}</span>
                      <span className="sd-row-line">
                        <span className="sd-name">{marked(action.title, entry ? entry.title : null)}</span>
                        {modeBadge(action, userMode) && <span className="sd-mode">{modeBadge(action, userMode)}</span>}
                      </span>
                    </span>
                  </div>
                </Fragment>
              );
            })
          )}
          {spacer > 0 && !noMatches && <div className="sd-spacer" style={{ height: spacer }} />}
        </div>
        {detailAction && (detailAction.desc || detailAction.wiki) && (
          <div className="sd-detail" data-testid="speed-dial-detail">
            {detailAction.desc && <div className="sd-detail-desc">{detailAction.desc}</div>}
          </div>
        )}
      </div>
    </div>
  );
}
