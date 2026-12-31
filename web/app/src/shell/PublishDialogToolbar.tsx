import { OrcaIcon } from "./icons";

type Pseudo = "selected" | "unselected" | null;

export interface PublishDialogToolbarProps {
  query: string;
  pseudo: Pseudo;
  menu: boolean;
  filtering: boolean;
  listEmpty: boolean;
  onQuery: (value: string) => void;
  onFocusSearch: () => void;
  onClearPseudo: () => void;
  onMenu: (open: boolean) => void;
  onAll: () => void;
  onNone: () => void;
  onSelectVisible: (value: boolean) => void;
  onFilter: (selected: boolean) => void;
}

/** The message, search box, All/None or pseudo chip, funnel and filter menu (`PublishSettingsDialog.cpp:662-700,1856-2085`). */
export function PublishDialogToolbar(props: PublishDialogToolbarProps) {
  const { query, pseudo, menu, filtering, listEmpty } = props;
  return (
    <div className="publish-head">
      <p className="publish-message">Select which settings to be published in the 3MF file</p>
      <div className="publish-toolbar">
        <span className="publish-search-wrap">
          <span className="publish-search-icon" aria-hidden>
            <OrcaIcon name="search" size={16} />
          </span>
          <input
            className="publish-search"
            type="text"
            placeholder="Type to filter..."
            aria-label="Search settings"
            value={query}
            onFocus={props.onFocusSearch}
            onChange={(event) => props.onQuery(event.target.value)}
          />
        </span>
        {pseudo ? (
          <button type="button" className="publish-chip" onClick={props.onClearPseudo}>
            {pseudo === "selected" ? "Filter selected ×" : "Filter non-selected ×"}
          </button>
        ) : (
          <>
            <button type="button" className="publish-link" onClick={props.onAll}>
              All
            </button>
            <button type="button" className="publish-link" onClick={props.onNone}>
              None
            </button>
          </>
        )}
        <button
          type="button"
          className="publish-filter"
          aria-label="Filter"
          aria-haspopup="menu"
          aria-expanded={menu}
          onClick={() => props.onMenu(!menu)}
        >
          <OrcaIcon name="filter" size={16} />
        </button>
        {menu && (
          <div className="publish-filter-menu" role="menu" aria-label="Filter">
            <button
              type="button"
              role="menuitem"
              disabled={filtering}
              onClick={() => {
                props.onAll();
                props.onMenu(false);
              }}
            >
              Select All
            </button>
            <button
              type="button"
              role="menuitem"
              disabled={filtering}
              onClick={() => {
                props.onNone();
                props.onMenu(false);
              }}
            >
              Deselect All
            </button>
            <div role="separator" className="publish-menu-separator" />
            <button
              type="button"
              role="menuitem"
              disabled={listEmpty || !filtering}
              onClick={() => {
                props.onSelectVisible(true);
                props.onMenu(false);
              }}
            >
              Select visible
            </button>
            <button
              type="button"
              role="menuitem"
              disabled={listEmpty || !filtering}
              onClick={() => {
                props.onSelectVisible(false);
                props.onMenu(false);
              }}
            >
              Deselect visible
            </button>
            <div role="separator" className="publish-menu-separator" />
            <button
              type="button"
              role="menuitemcheckbox"
              aria-checked={pseudo === "selected"}
              onClick={() => {
                props.onFilter(true);
                props.onMenu(false);
              }}
            >
              Filter selected
            </button>
            <button
              type="button"
              role="menuitemcheckbox"
              aria-checked={pseudo === "unselected"}
              onClick={() => {
                props.onFilter(false);
                props.onMenu(false);
              }}
            >
              Filter non-selected
            </button>
          </div>
        )}
      </div>
    </div>
  );
}
