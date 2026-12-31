import type { SettingsSearchMatch } from "@ares-slicer/wasm";
import { useEffect, useMemo, useRef, useState, type KeyboardEvent } from "react";
import { slicer } from "../state/slicer";
import { useApp } from "../state/store";
import { jumpToSetting } from "../state/warningLinks";
import { settingsSearchCatalogJson } from "./settingsSearchCatalog";
import "./settingsSearch.css";

function markedParts(marked: string): { text: string; strong?: boolean }[] {
  return marked
    .split(/(<b>.*?<\/b>)/g)
    .filter(Boolean)
    .map((part) =>
      part.startsWith("<b>") && part.endsWith("</b>") ? { text: part.slice(3, -4), strong: true } : { text: part },
    );
}

function MarkedLabel({ match }: { match: SettingsSearchMatch }) {
  return (
    <>
      {markedParts(match.marked).map((part, index) =>
        part.strong ? <mark key={index}>{part.text}</mark> : <span key={index}>{part.text}</span>,
      )}
    </>
  );
}

/** Settings search overlay (Search.cpp SearchDialog); Escape closes only this dialog. */
export function SettingsSearchDialog({ onClose }: { onClose: (focusTrigger: boolean) => void }) {
  const defs = useApp((state) => state.configDefs);
  const scene = useApp((state) => state.scene);
  const printerPanel = useApp((state) => state.printerPanel);
  const [query, setQuery] = useState("");
  const [matches, setMatches] = useState<SettingsSearchMatch[]>([]);
  const [active, setActive] = useState(0);
  const input = useRef<HTMLInputElement>(null);
  const extruderCount = Array.isArray(scene?.settings?.printer?.nozzle_diameter)
    ? scene.settings.printer.nozzle_diameter.length
    : (printerPanel?.nozzleDiameters.length ?? 1);
  const catalog = useMemo(
    () => (defs.size ? settingsSearchCatalogJson(defs, extruderCount) : null),
    [defs, extruderCount],
  );
  useEffect(() => {
    input.current?.focus();
  }, []);
  useEffect(() => {
    if (!catalog) return;
    let stale = false;
    // Sidebar search uses the all-modes index so hidden-by-mode options stay jumpable
    // (W1/W39 SettingsPages focusKey reveals them); the current mode is still sent to core.
    void slicer.searchSettings(catalog, query, "develop", "all").then(
      (found) => {
        if (stale) return;
        setMatches(found);
        setActive(0);
      },
      () => {
        if (!stale) setMatches([]);
      },
    );
    return () => {
      stale = true;
    };
  }, [catalog, query]);
  const choose = (match: SettingsSearchMatch | undefined) => {
    if (!match) return;
    onClose(false);
    jumpToSetting(match.key, match.kind, match.page);
  };
  const onKeyDown = (event: KeyboardEvent<HTMLDivElement>) => {
    if (event.key === "Escape") {
      event.preventDefault();
      event.stopPropagation();
      onClose(true);
    } else if (event.key === "ArrowDown") {
      event.preventDefault();
      setActive((index) => Math.min(index + 1, Math.max(0, matches.length - 1)));
    } else if (event.key === "ArrowUp") {
      event.preventDefault();
      setActive((index) => Math.max(index - 1, 0));
    } else if (event.key === "Enter") {
      event.preventDefault();
      choose(matches[active]);
    }
  };
  return (
    <div className="search-backdrop" onMouseDown={() => onClose(true)}>
      <div
        className="settings-search"
        role="dialog"
        aria-label="Search settings"
        data-testid="settings-search-dialog"
        onMouseDown={(event) => event.stopPropagation()}
        onKeyDown={onKeyDown}
      >
        <div className="settings-search-field">
          <input
            ref={input}
            data-testid="settings-search-input"
            aria-label="Search settings"
            role="combobox"
            aria-expanded="true"
            aria-controls="settings-search-results"
            aria-activedescendant={matches[active] ? `settings-search-${active}` : undefined}
            value={query}
            placeholder="Search settings"
            onChange={(event) => setQuery(event.target.value)}
          />
        </div>
        <div id="settings-search-results" className="settings-search-results" role="listbox" aria-label="Settings">
          {matches.length === 0 ? (
            <div className="settings-search-empty" data-testid="settings-search-empty">
              No matching settings
            </div>
          ) : (
            matches.map((match, index) => (
              <button
                key={`${match.key}:${match.kind}:${match.category}:${index}`}
                id={`settings-search-${index}`}
                type="button"
                role="option"
                aria-selected={index === active}
                className={index === active ? "settings-search-result active" : "settings-search-result"}
                data-testid="settings-search-result"
                data-key={match.key}
                data-kind={match.kind}
                data-page={match.page}
                data-extruder={match.extruderIndex ?? undefined}
                title={match.tooltip || `${match.page} : ${match.group} : ${match.label}`}
                onMouseEnter={() => setActive(index)}
                onClick={() => choose(match)}
              >
                <MarkedLabel match={match} />
              </button>
            ))
          )}
        </div>
      </div>
    </div>
  );
}
