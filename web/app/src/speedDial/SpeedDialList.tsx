import { Fragment, type RefObject } from "react";
import type { SpeedDialAction } from "./actions";
import { ActionRow, TabRow } from "./SpeedDialParts";
import { actionEyebrow, modeBadge, type MatchEntry, type TabOption } from "./rules";

export type SpeedDialPhase = "commands" | "percent" | "tab";

export function SpeedDialList({
  listRef,
  phase,
  query,
  pool,
  actions,
  tabs,
  matchIndex,
  sections,
  selectedListIndex,
  selectedTabIndex,
  favourites,
  userMode,
  ctrlPrefix,
  visibleEnd,
  spacer,
  onScroll,
  onLeave,
  onRunAction,
  onHover,
  onTogglePin,
  onRunTab,
}: {
  listRef: RefObject<HTMLDivElement | null>;
  phase: SpeedDialPhase;
  query: string;
  pool: readonly SpeedDialAction[];
  actions: readonly SpeedDialAction[];
  tabs: readonly TabOption[];
  matchIndex: Record<string, MatchEntry>;
  sections: Record<number, string> | null;
  selectedListIndex: number;
  selectedTabIndex: number;
  favourites: readonly string[];
  userMode: string;
  ctrlPrefix: string;
  visibleEnd: number;
  spacer: number;
  onScroll: () => void;
  onLeave: () => void;
  onRunAction: (action: SpeedDialAction, index: number) => void;
  onHover: (id: string | null) => void;
  onTogglePin: (id: string) => void;
  onRunTab: (tab: TabOption, index: number) => void;
}) {
  if (phase === "percent") {
    const text = query.trim();
    return (
      <div ref={listRef} className="sd-list sd-list-empty" data-testid="speed-dial-list">
        <div className="sd-empty" data-testid="speed-dial-empty">
          {text ? `Go to ${text}% of the layer range` : "Enter a layer percentage (0-100)"}
        </div>
      </div>
    );
  }

  if (phase === "tab") {
    return (
      <div
        ref={listRef}
        className={tabs.length ? "sd-list" : "sd-list sd-list-empty"}
        data-testid="speed-dial-list"
        role="listbox"
        aria-label="Tabs"
        onMouseLeave={onLeave}
      >
        {tabs.length ? (
          tabs.map((tab, index) => (
            <TabRow key={tab.id} tab={tab} index={index} selected={index === selectedTabIndex} onRun={onRunTab} />
          ))
        ) : (
          <div className="sd-empty" data-testid="speed-dial-empty">
            {query.trim() ? "No tabs match" : "No tabs"}
          </div>
        )}
      </div>
    );
  }

  const visibleRows = actions.slice(0, visibleEnd);
  const empty = !actions.length;
  return (
    <div
      ref={listRef}
      className={empty ? "sd-list sd-list-empty" : "sd-list"}
      data-testid="speed-dial-list"
      role="listbox"
      aria-label="Actions"
      onScroll={onScroll}
      onMouseLeave={onLeave}
    >
      {empty ? (
        <div className="sd-empty" data-testid="speed-dial-empty">
          {query.trim() ? `No actions match (Total: ${pool.length})` : "No actions yet"}
        </div>
      ) : (
        visibleRows.map((action, rowIndex) => {
          const entry = matchIndex[action.id];
          const eyebrow = actionEyebrow(action);
          const eyebrowRange = entry ? (entry.useEyebrowGroup ? entry.group : entry.source) : null;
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
                selected={rowIndex === selectedListIndex}
                pinned={favourites.includes(action.id)}
                eyebrow={eyebrow}
                eyebrowRange={eyebrowRange}
                titleRange={entry ? entry.title : null}
                badge={modeBadge(action, userMode)}
                pool={pool}
                ctrlPrefix={ctrlPrefix}
                onRun={onRunAction}
                onHover={onHover}
                onTogglePin={onTogglePin}
              />
            </Fragment>
          );
        })
      )}
      {spacer > 0 && !empty && <div className="sd-spacer" style={{ height: spacer }} />}
    </div>
  );
}
