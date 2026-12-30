import { useRouterState } from "@tanstack/react-router";
import { useRef, useState } from "react";
import { canCloneObjects, canDeleteSelection, deleteSelection, selectedInstanceKeys } from "../state/clipboard";
import {
  canCopySelection,
  canPasteSelection,
  copySelection,
  cutSelection,
  pasteSelection,
} from "../state/clipboardActions";
import { deleteLayerRangeSelection } from "../state/layerRanges";
import { deleteAllObjects, duplicatePlate } from "../state/plates";
import { canDeselect, canSelectAll, deselectAll, selectCurrentPlateAll } from "../state/selection";
import { useApp } from "../state/store";
import { canRedo, canUndo, redo, undo } from "../state/undoRedo";
import { ctrlLabel } from "./keys";
import { useMenuDismiss } from "./useMenuDismiss";

interface Row {
  label: string;
  key?: string;
  shortcut?: string;
  enabled: boolean;
  run: () => void;
}

/**
 * MainFrame's Edit menu (`MainFrame.cpp:3188-3395`), the rows the web can run: Undo, Redo,
 * Cut, Copy, Paste, Delete Selected, Delete All, Clone Selected, Duplicate Current Plate,
 * Select All and Deselect All.
 */
export function EditMenu() {
  const [open, setOpen] = useState(false);
  const root = useRef<HTMLDivElement>(null);
  const button = useRef<HTMLButtonElement>(null);
  const close = () => setOpen(false);
  useMenuDismiss(open, root, button, close);
  return (
    <div ref={root} className="file-menu">
      <button
        ref={button}
        className="bar-button"
        aria-haspopup="menu"
        aria-expanded={open}
        onClick={() => setOpen(!open)}
      >
        Edit
      </button>
      {open && <EditMenuRows onClose={close} />}
    </div>
  );
}

/** The menu rows, mounted only while the menu is open so the title bar ignores store changes. */
function EditMenuRows({ onClose }: { onClose: () => void }) {
  const pathname = useRouterState({ select: (state) => state.location.pathname });
  const state = useApp();
  const one = (label: string, run: () => void, enabled: boolean, key?: string, shortcut?: string): Row => ({
    label,
    run,
    enabled,
    key,
    shortcut,
  });
  const prepare = pathname === "/prepare";
  const slicing = state.slice.status === "slicing";
  const rows: (Row | "-")[] = [
    one("Undo", () => void undo(), prepare && canUndo(), "Z"),
    one("Redo", () => void redo(), prepare && canRedo(), "Y"),
    "-",
    one("Cut", () => void cutSelection(), prepare && canCopySelection(state), "X"),
    one("Copy", () => void copySelection(), prepare && canCopySelection(state), "C"),
    one("Paste", () => void pasteSelection(), prepare && canPasteSelection(state), "V"),
    one(
      "Delete Selected",
      () => void (state.layerRangeSelection ? deleteLayerRangeSelection() : deleteSelection()),
      prepare && (state.layerRangeSelection ? true : canDeleteSelection(state)),
    ),
    one(
      "Delete All",
      () => void deleteAllObjects(),
      prepare && !!state.plater && (state.scene?.objects.length ?? 0) > 0 && !slicing,
      "D",
    ),
    "-",
    one(
      "Clone Selected",
      () => {
        const selection = selectedInstanceKeys();
        if (selection.length > 0) useApp.setState({ cloneDialog: selection });
      },
      prepare && canCloneObjects(state),
      "K",
    ),
    "-",
    one("Duplicate Current Plate", () => void duplicatePlate(), true),
    "-",
    one("Select All", () => selectCurrentPlateAll(), prepare && canSelectAll(state), "A"),
    one("Deselect All", () => deselectAll(), prepare && canDeselect(state), undefined, "Esc"),
  ];
  const pick = (row: Row) => () => {
    onClose();
    row.run();
  };
  return (
    <div className="context-menu" role="menu" aria-label="Edit">
      {rows.map((row, index) =>
        row === "-" ? (
          <div key={`-${index}`} role="separator" className="menu-separator" />
        ) : (
          <button
            key={row.label}
            type="button"
            role="menuitem"
            aria-label={row.label}
            disabled={!row.enabled}
            onClick={row.enabled ? pick(row) : undefined}
          >
            <span className="menu-label">{row.label}</span>
            {(row.shortcut || row.key) && (
              <span className="menu-shortcut">{row.shortcut ?? `${ctrlLabel}${row.key}`}</span>
            )}
          </button>
        ),
      )}
    </div>
  );
}
