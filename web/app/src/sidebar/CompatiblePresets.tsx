import type { OptionValue } from "@ares-slicer/wasm";
import { useEffect, useMemo, useRef, useState } from "react";
import { DialogHeader } from "../shell/DialogHeader";
import { presetCatalog } from "../state/presets";
import "./presetDependencies.css";

type DependencyKind = "printers" | "prints";

const COPY = {
  printers: { title: "Compatible printers", label: "Select printers", profileKind: "machine" as const },
  prints: { title: "Compatible process profiles", label: "Select profiles", profileKind: "process" as const },
};

function names(value: unknown): string[] {
  return Array.isArray(value) ? value.map(String).filter(Boolean) : [];
}

/** The `Set...` list of `MultiChoiceDialog` + `CheckList` (`Tab.cpp:8658-8720`, `CheckList.cpp:20-160`). */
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
  const copy = COPY[kind];
  const [choices, setChoices] = useState<string[] | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [selected, setSelected] = useState<ReadonlySet<string>>(() => new Set(current));
  const [filter, setFilter] = useState("");
  useEffect(() => {
    dialog.current?.showModal();
  }, []);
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
  const shown = useMemo(
    () => (choices ?? []).filter((name) => name.toLowerCase().includes(filter.toLowerCase())),
    [choices, filter],
  );
  const toggle = (name: string, checked: boolean) =>
    setSelected((previous) => {
      const next = new Set(previous);
      if (checked) next.add(name);
      else next.delete(name);
      return next;
    });
  const ok = () => {
    const picked = (choices ?? []).filter((name) => selected.has(name));
    onOk(picked.length === 0 || picked.length === (choices ?? []).length ? [] : picked);
    dialog.current?.close();
  };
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
            onChange={(event) => setFilter(event.target.value)}
          />
          <button type="button" className="dependency-link" onClick={() => setSelected(new Set(choices ?? []))}>
            All
          </button>
          <button type="button" className="dependency-link" onClick={() => setSelected(new Set())}>
            None
          </button>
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
          {choices !== null && shown.length === 0 && <p className="side-empty">No matching items...</p>}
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

/** `Tab::compatible_widget_create` (`Tab.cpp:8593-8720`): the All box and Set... button. */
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
          Set...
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
