import type { ReactNode, RefObject } from "react";
import { OrcaIcon } from "../shell/icons";
import type { SpeedDialAction } from "./actions";
import { actionLabel, favSlotForIndex, tabTitle, tileIcon, type Range, type TabOption } from "./rules";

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

const isMac = typeof navigator !== "undefined" && /Mac/i.test(navigator.platform);
export const ALT_PREFIX = isMac ? "⌥+" : "Alt+";
export const CTRL_PREFIX = isMac ? "⌘+" : "Ctrl+";

function PinIcon({ on }: { on: boolean }) {
  return (
    <svg
      width="15"
      height="15"
      viewBox="0 0 24 24"
      fill={on ? "currentColor" : "none"}
      stroke="currentColor"
      strokeWidth="1.7"
      strokeLinejoin="round"
    >
      <path d="M6 3.5A1.5 1.5 0 0 1 7.5 2h9A1.5 1.5 0 0 1 18 3.5V21l-6-4.2L6 21z" />
    </svg>
  );
}

export function FavTile({
  action,
  index,
  selected,
  pool,
  altPrefix,
  onRun,
  onHover,
  onContext,
}: {
  action: SpeedDialAction;
  index: number;
  selected: boolean;
  pool: readonly SpeedDialAction[];
  altPrefix: string;
  onRun: (action: SpeedDialAction, index: number) => void;
  onHover: (id: string | null) => void;
  onContext: (id: string, index: number, x: number, y: number) => void;
}) {
  const slot = favSlotForIndex(index);
  return (
    <button
      type="button"
      className={selected ? "sd-fav-tile sd-selected" : "sd-fav-tile"}
      title={action.title}
      aria-label={actionLabel(action, pool)}
      data-testid="speed-dial-favourite"
      data-id={action.id}
      onClick={() => onRun(action, index)}
      onMouseMove={() => onHover(action.id)}
      onContextMenu={(event) => {
        event.preventDefault();
        event.stopPropagation();
        onContext(action.id, index, event.clientX, event.clientY);
      }}
    >
      <span className="sd-tile" aria-hidden="true">
        <OrcaIcon name={tileIcon(action)} size={16} />
      </span>
      {slot && (
        <span className="sd-fav-slot" title={`Favorite ${slot === "0" ? "10" : slot} (${altPrefix}${slot})`}>
          {slot}
        </span>
      )}
    </button>
  );
}

export function ActionRow({
  action,
  rowIndex,
  selected,
  pinned,
  eyebrow,
  eyebrowRange,
  titleRange,
  badge,
  pool,
  ctrlPrefix,
  onRun,
  onHover,
  onTogglePin,
}: {
  action: SpeedDialAction;
  rowIndex: number;
  selected: boolean;
  pinned: boolean;
  eyebrow: string;
  eyebrowRange: Range[] | null;
  titleRange: Range[] | null;
  badge: string;
  pool: readonly SpeedDialAction[];
  ctrlPrefix: string;
  onRun: (action: SpeedDialAction, rowIndex: number) => void;
  onHover: (id: string | null) => void;
  onTogglePin: (id: string) => void;
}) {
  const pinLabel = pinned ? `Unpin from favorites (${ctrlPrefix}B)` : `Pin to favorites (${ctrlPrefix}B)`;
  return (
    <div
      className={selected ? "sd-row sd-selected" : "sd-row"}
      role="option"
      aria-selected={selected}
      aria-label={actionLabel(action, pool)}
      data-testid="speed-dial-row"
      data-id={action.id}
      onClick={() => onRun(action, rowIndex)}
      onMouseEnter={() => onHover(action.id)}
    >
      <span className="sd-tile" aria-hidden="true">
        <OrcaIcon name={tileIcon(action)} size={16} />
      </span>
      <span className="sd-row-left">
        <span className="sd-eyebrow">{marked(eyebrow, eyebrowRange)}</span>
        <span className="sd-row-line">
          <span className="sd-name">{marked(action.title, titleRange)}</span>
          {badge && <span className="sd-mode">{badge}</span>}
        </span>
      </span>
      <button
        type="button"
        className={pinned ? "sd-pin on" : "sd-pin"}
        title={pinLabel}
        aria-label={pinLabel}
        data-testid="speed-dial-pin"
        onClick={(event) => {
          event.stopPropagation();
          onTogglePin(action.id);
        }}
      >
        <PinIcon on={pinned} />
      </button>
    </div>
  );
}

export function DetailFooter({
  action,
  expanded,
  onToggle,
}: {
  action: SpeedDialAction;
  expanded: boolean;
  onToggle: () => void;
}) {
  if (!action.desc) return null;
  return (
    <div className="sd-detail" data-testid="speed-dial-detail">
      {expanded && <div className="sd-detail-desc">{action.desc}</div>}
      <button
        type="button"
        className="sd-detail-toggle"
        aria-expanded={expanded}
        aria-label={expanded ? "Hide details" : "Show details"}
        title={expanded ? "Hide details" : "Show details"}
        onClick={onToggle}
      >
        <svg
          viewBox="0 0 16 16"
          width="12"
          height="12"
          fill="none"
          stroke="currentColor"
          strokeWidth="1.6"
          strokeLinecap="round"
          strokeLinejoin="round"
          aria-hidden="true"
        >
          <polyline points="4,6 8,10 12,6" />
        </svg>
      </button>
    </div>
  );
}

export function FavMenu({
  menu,
  index,
  length,
  onMove,
  onUnpin,
  onClose,
}: {
  menu: { id: string; x: number; y: number };
  index: number;
  length: number;
  onMove: (id: string, direction: -1 | 1) => void;
  onUnpin: (id: string) => void;
  onClose: () => void;
}) {
  return (
    <>
      <div
        className="sd-ctx-backdrop"
        onMouseDown={(event) => {
          event.preventDefault();
          onClose();
        }}
        onContextMenu={(event) => {
          event.preventDefault();
          onClose();
        }}
      />
      <div className="sd-ctx" role="menu" aria-label="Favorite" style={{ left: menu.x, top: menu.y }}>
        <button type="button" role="menuitem" disabled={index <= 0} onClick={() => onMove(menu.id, -1)}>
          Move left
        </button>
        <button
          type="button"
          role="menuitem"
          disabled={index < 0 || index >= length - 1}
          onClick={() => onMove(menu.id, 1)}
        >
          Move right
        </button>
        <button type="button" role="menuitem" onClick={() => onUnpin(menu.id)}>
          Unpin
        </button>
      </div>
    </>
  );
}

export function SearchHead({
  query,
  completion,
  inputRef,
  count,
  placeholder,
  onInput,
  onClear,
  onCaret,
}: {
  query: string;
  completion: { suffix: string } | null;
  inputRef: RefObject<HTMLInputElement | null>;
  count: string | null;
  placeholder: string;
  onInput: (value: string, atEnd: boolean) => void;
  onClear: () => void;
  onCaret: (atEnd: boolean) => void;
}) {
  return (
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
            <span className="sd-ghost" aria-hidden="true">
              <span className="sd-ghost-typed">{query}</span>
              <span className="sd-ghost-suffix">{completion.suffix}</span>
            </span>
          )}
          <input
            ref={inputRef}
            className="sd-input"
            type="text"
            placeholder={placeholder}
            spellCheck={false}
            autoComplete="off"
            aria-label="Search actions"
            data-testid="speed-dial-input"
            value={query}
            onChange={(event) => onInput(event.target.value, event.target.selectionStart === event.target.value.length)}
            onKeyUp={(event) =>
              onCaret(
                event.currentTarget.selectionStart === event.currentTarget.value.length &&
                  event.currentTarget.value === query,
              )
            }
            onClick={(event) =>
              onCaret(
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
            title="Clear"
            aria-label="Clear"
            data-testid="speed-dial-clear"
            onClick={onClear}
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
      {count !== null && (
        <div className="sd-count" data-testid="speed-dial-count">
          {count}
        </div>
      )}
    </div>
  );
}

export function TabRow({
  tab,
  index,
  selected,
  onRun,
}: {
  tab: TabOption;
  index: number;
  selected: boolean;
  onRun: (tab: TabOption, index: number) => void;
}) {
  const label = tabTitle(tab);
  return (
    <div
      className={selected ? "sd-row sd-selected" : "sd-row"}
      role="option"
      aria-selected={selected}
      aria-label={label}
      data-testid="speed-dial-row"
      data-id={tab.id}
      onClick={() => onRun(tab, index)}
    >
      <span className="sd-tile sd-tab-tile" aria-hidden="true">
        <OrcaIcon name={tab.icon || "action_default"} size={16} />
      </span>
      <span className="sd-row-left">
        <span className="sd-row-line">
          <span className="sd-name">{label}</span>
        </span>
      </span>
    </div>
  );
}
