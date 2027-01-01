import type { OptionValue } from "@ares-slicer/wasm";
import { useEffect, useMemo, useRef, useState } from "react";
import { DialogHeader } from "../shell/DialogHeader";
import { OrcaIcon } from "../shell/icons";
import { presetCatalog } from "../state/presets";
import "./presetDependencies.css";

type DependencyKind = "printers" | "prints";
type FilterMode = "all" | "selected" | "unselected";

const COPY = {
  printers: { title: "Compatible printers", label: "Select printers", profileKind: "machine" as const },
  prints: { title: "Compatible process profiles", label: "Select profiles", profileKind: "process" as const },
};

function names(value: unknown): string[] {
  return Array.isArray(value) ? value.map(String).filter(Boolean) : [];
}

/** The `Set …` list of `MultiChoiceDialog` + `CheckList` (`Tab.cpp:8658-8720`, `CheckList.cpp:20-235`). */
function CompatibleDialog({
  kind,
  printer,
  current,
  onOk,
  onClose,
}: {
  kind: DependencyKind;
  printer?: string;
  current: string[];
  onOk: (value: string[]) => void;
  onClose: () => void;
}) {
  const dialog = useRef<HTMLDialogElement>(null);
  const menuRoot = useRef<HTMLDivElement>(null);
  const copy = COPY[kind];
  const [choices, setChoices] = useState<string[] | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [selected, setSelected] = useState<ReadonlySet<string>>(() => new Set(current));
  const [filter, setFilter] = useState("");
  const [filterMode, setFilterMode] = useState<FilterMode>("all");
  const [menuOpen, setMenuOpen] = useState(false);
  useEffect(() => {
    dialog.current?.showModal();
  }, []);
  useEffect(() => {
    if (!menuOpen) return;
    const close = (event: Event) => {
      if (event instanceof KeyboardEvent ? event.key === "Escape" : !menuRoot.current?.contains(event.target as Node))
        setMenuOpen(false);
    };
    document.addEventListener("pointerdown", close);
    document.addEventListener("keydown", close);
    return () => {
      document.removeEventListener("pointerdown", close);
      document.removeEventListener("keydown", close);
    };
  }, [menuOpen]);
  useEffect(() => {
    let stale = false;
    void presetCatalog()
      .then((catalog) => catalog.dependencyChoices(copy.profileKind, printer))
      .then(
        (loaded) => {
          if (!stale) setChoices(loaded);
        },
        (reason: unknown) => {
          if (!stale) setError(String(reason));
        },
      );
    return () => {
      stale = true;
    };
  }, [copy.profileKind, printer]);
  const shown = useMemo(() => {
    const list = choices ?? [];
    if (filterMode === "selected") return list.filter((name) => selected.has(name));
    if (filterMode === "unselected") return list.filter((name) => !selected.has(name));
    const search = filter.toLowerCase();
    return list.filter((name) => name.toLowerCase().includes(search));
  }, [choices, filter, filterMode, selected]);
  const links = filter === "" && filterMode === "all";
  const filtering = filter !== "" || filterMode !== "all";
  const selectVisibleEnabled = filter !== "" && shown.length > 0;
  const info =
    filterMode === "selected"
      ? "No selected items..."
      : filterMode === "unselected"
        ? "All items selected..."
        : "No matching items...";
  const toggle = (name: string, checked: boolean) =>
    setSelected((previous) => {
      const next = new Set(previous);
      if (checked) next.add(name);
      else next.delete(name);
      return next;
    });
  const selectAll = (checked: boolean) => setSelected(checked ? new Set(choices ?? []) : new Set());
  const selectVisible = (checked: boolean) =>
    setSelected((previous) => {
      const next = new Set(previous);
      for (const name of shown) {
        if (checked) next.add(name);
        else next.delete(name);
      }
      return next;
    });
  const chooseMode = (mode: FilterMode) => {
    setMenuOpen(false);
    setFilter("");
    setFilterMode(mode);
  };
  const ok = () => {
    const picked = (choices ?? []).filter((name) => selected.has(name));
    onOk(picked.length === 0 || picked.length === (choices ?? []).length ? [] : picked);
    dialog.current?.close();
  };
  const menuItem = (label: string, disabled: boolean, run: () => void) => (
    <button type="button" role="menuitem" disabled={disabled} onClick={run}>
      {label}
    </button>
  );
  return (
    <dialog
      ref={dialog}
      className="dialog dependency-dialog"
      aria-labelledby="dependency-dialog-title"
      onClose={onClose}
    >
      <DialogHeader
        id="dependency-dialog-title"
        title={copy.title}
        description={copy.label}
        close={() => dialog.current?.close()}
      />
      <div className="dialog-body dependency-body">
        <div className="dependency-filter">
          <input
            type="search"
            className="search"
            aria-label="Type to filter..."
            placeholder="Type to filter..."
            value={filter}
            autoFocus
            onChange={(event) => {
              setFilter(event.target.value);
              if (filterMode !== "all") setFilterMode("all");
            }}
          />
          {links && (
            <>
              <button type="button" className="dependency-link" onClick={() => selectAll(true)}>
                All
              </button>
              <button type="button" className="dependency-link" onClick={() => selectAll(false)}>
                None
              </button>
            </>
          )}
          <div className="dependency-menu" ref={menuRoot}>
            <button
              type="button"
              className="dependency-menu-button"
              aria-label="Filter"
              title="Filter"
              aria-haspopup="menu"
              aria-expanded={menuOpen}
              onClick={() => setMenuOpen(!menuOpen)}
            >
              <OrcaIcon name="filter" size={16} />
            </button>
            {menuOpen && (
              <div className="context-menu dependency-filter-menu" role="menu" aria-label="Filter">
                {menuItem("Select All", filtering, () => {
                  setMenuOpen(false);
                  selectAll(true);
                })}
                {menuItem("Deselect All", filtering, () => {
                  setMenuOpen(false);
                  selectAll(false);
                })}
                <div role="separator" className="menu-separator" />
                {menuItem("Select visible", !selectVisibleEnabled, () => {
                  setMenuOpen(false);
                  selectVisible(true);
                })}
                {menuItem("Deselect visible", !selectVisibleEnabled, () => {
                  setMenuOpen(false);
                  selectVisible(false);
                })}
                <div role="separator" className="menu-separator" />
                {menuItem("Filter selected", false, () => chooseMode("selected"))}
                {menuItem("Filter nonSelected", false, () => chooseMode("unselected"))}
              </div>
            )}
          </div>
        </div>
        {error && (
          <p className="preset-error" role="alert">
            {error}
          </p>
        )}
        <div className="dependency-list" role="group" aria-label={copy.label}>
          {shown.map((name) => (
            <label key={name} className="check dependency-option">
              <input
                type="checkbox"
                checked={selected.has(name)}
                onChange={(event) => toggle(name, event.target.checked)}
              />
              <span>{name}</span>
            </label>
          ))}
          {choices !== null && shown.length === 0 && <p className="side-empty">{info}</p>}
        </div>
      </div>
      <footer className="dialog-footer">
        <button type="button" className="button" onClick={() => dialog.current?.close()}>
          Cancel
        </button>
        <button type="button" className="button primary" onClick={ok} disabled={choices === null}>
          OK
        </button>
      </footer>
    </dialog>
  );
}

/** `Tab::compatible_widget_create` (`Tab.cpp:8593-8720`): the All box and Set … button. */
export function CompatiblePresets({
  kind,
  value,
  printer,
  disabled,
  all,
  onAllChange,
  onWrite,
}: {
  kind: DependencyKind;
  value: unknown;
  printer?: string;
  disabled?: boolean;
  all: boolean;
  onAllChange: (all: boolean) => void;
  onWrite?: (value: OptionValue | undefined) => void;
}) {
  const [open, setOpen] = useState(false);
  const current = names(value);
  const changeAll = (checked: boolean) => {
    onAllChange(checked);
    if (checked) onWrite?.([]);
  };
  return (
    <>
      <span className="dependency-widget">
        <label className="check">
          <input
            type="checkbox"
            checked={all}
            disabled={disabled}
            onChange={(event) => changeAll(event.target.checked)}
          />
          <span>All</span>
        </label>
        <button type="button" className="button" disabled={disabled || all} onClick={() => setOpen(true)}>
          Set …
        </button>
      </span>
      {open && (
        <CompatibleDialog
          kind={kind}
          printer={printer}
          current={current}
          onOk={(next) => {
            onAllChange(next.length === 0);
            onWrite?.(next);
          }}
          onClose={() => setOpen(false)}
        />
      )}
    </>
  );
}
