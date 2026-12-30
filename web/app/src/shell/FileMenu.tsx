import { useRouter, useRouterState } from "@tanstack/react-router";
import { type KeyboardEvent, type MouseEvent, type RefObject, useEffect, useId, useRef, useState } from "react";
import { flushSync } from "react-dom";
import { exportGcode, newProject } from "../state/actions";
import { canExportSlicedFile, exportGeneric3mf, exportSlicedFile, exportStl } from "../state/exports";
import { saveProject, saveProjectBlocker } from "../state/saveProject";
import { canExportToolpaths, exportToolpathsObj } from "../state/toolpathExport";
import { useApp } from "../state/store";
import { DialogHeader } from "./DialogHeader";
import { OrcaIcon } from "./icons";
import { shortcutAria, shortcutDisplay } from "../shortcuts/labels";
import { useMenuDismiss } from "./useMenuDismiss";

/** A row: runs `run` when enabled, or shows why the web cannot perform it yet. */
interface Item {
  label: string;
  run?: () => void;
  reason?: string;
  /** The registry shortcut bound to `run`. */
  shortcut?: string;
  submenu?: Row[];
}
type Row = Item | "-";

const DRC = "DRC export is not available yet.";

const items = (menu: HTMLElement) => [
  ...menu.querySelectorAll<HTMLElement>(":scope > [role=menuitem], :scope > [role=none] > [role=menuitem]"),
];
const focusFirst = (menu: HTMLElement) => {
  const all = items(menu);
  (all.find((item) => item.getAttribute("aria-disabled") !== "true") ?? all[0]).focus();
};

/**
 * MainFrame::init_menubar_as_editor's File menu (MainFrame.cpp:3030-3183, :3741-3779 on macOS), shown by
 * BBLTopbar's File tool (BBLTopbar.cpp:290-292, :647-659). Items the web cannot perform yet are disabled
 * with their reason.
 */
export function FileMenu({
  importInput,
  projectInput,
  presetInput,
}: {
  importInput: RefObject<HTMLInputElement | null>;
  projectInput: RefObject<HTMLInputElement | null>;
  presetInput: RefObject<HTMLInputElement | null>;
}) {
  const state = useApp();
  const { engine, file, loadingFile, slice } = state;
  const router = useRouter();
  const previewShown = useRouterState({ select: (route) => route.location.pathname === "/preview" });
  const [toolpathsExportable, setToolpathsExportable] = useState(false);
  const [open, setOpen] = useState(false);
  const [submenu, setSubmenu] = useState<string | null>(null);
  const [confirming, setConfirming] = useState(false);
  const root = useRef<HTMLDivElement>(null);
  const button = useRef<HTMLButtonElement>(null);
  const menuId = useId();
  const ready = engine === "ready";
  const slicing = slice.status === "slicing";
  const saveReason = saveProjectBlocker(state);
  const save = saveReason ? undefined : () => void saveProject();
  const canExportModel = !!state.plater && !!state.scene?.objects.length;
  const canExportSliced = canExportSlicedFile(state, false);
  const canExportAllSliced = canExportSlicedFile(state, true);

  const exportQuery = useRef(0);
  const refreshToolpathsExportable = () => {
    const request = ++exportQuery.current;
    setToolpathsExportable(false);
    void canExportToolpaths().then(
      (value) => {
        if (request === exportQuery.current) setToolpathsExportable(value);
      },
      () => {
        if (request === exportQuery.current) setToolpathsExportable(false);
      },
    );
  };
  const close = () => {
    exportQuery.current++;
    setOpen(false);
    setSubmenu(null);
  };
  const startNewProject = () => {
    void newProject();
    void router.navigate({ to: "/prepare" });
  };
  const rows: Row[] = [
    { label: "New Window", run: () => window.open(location.origin + location.pathname, "_blank", "noopener") },
    { label: "New Project", run: slicing ? undefined : () => (file ? setConfirming(true) : startNewProject()) },
    {
      label: "Open Project…",
      shortcut: "OpenProject",
      run: ready && !loadingFile && !slicing ? () => projectInput.current!.click() : undefined,
    },
    { label: "Recent files", reason: "Recent files are not kept in the browser yet.", submenu: [] },
    { label: "Save Project", shortcut: "SaveProject", run: save, reason: saveReason },
    { label: "Save Project as…", shortcut: "SaveProjectAs", run: save, reason: saveReason },
    "-",
    {
      label: "Import",
      submenu: [
        {
          label: "Import 3MF/STL…",
          shortcut: "ImportModel",
          run: ready && !loadingFile ? () => importInput.current!.click() : undefined,
        },
        { label: "Import ZIP Archive…", reason: "ZIP archives cannot be imported yet." },
        { label: "Import Configs…", run: ready ? () => presetInput.current!.click() : undefined },
      ],
    },
    {
      label: "Export",
      submenu: [
        {
          label: "Export all objects as one STL...",
          run: canExportModel ? () => void exportStl(null, false, state.filamentSelection) : undefined,
        },
        {
          label: "Export all objects as STLs...",
          run: canExportModel ? () => void exportStl(null, true, state.filamentSelection) : undefined,
        },
        { label: "Export all objects as one DRC…", reason: DRC },
        { label: "Export all objects as DRCs…", reason: DRC },
        {
          label: "Export Generic 3MF...",
          run: canExportModel ? () => void exportGeneric3mf() : undefined,
        },
        {
          label: "Export plate sliced file...",
          shortcut: "ExportSlicedFile",
          run: canExportSliced ? () => void exportSlicedFile(false) : undefined,
        },
        {
          label: "Export all plate sliced file...",
          run: canExportAllSliced ? () => void exportSlicedFile(true) : undefined,
        },
        { label: "Export G-code...", run: canExportSliced ? exportGcode : undefined },
        {
          label: "Export toolpaths as OBJ…",
          run:
            previewShown && slice.status === "done" && toolpathsExportable
              ? () => void exportToolpathsObj()
              : undefined,
          reason:
            previewShown && slice.status === "done" && toolpathsExportable ? undefined : "No toolpaths in the preview.",
        },
        { label: "Export Preset Bundle…", reason: "Preset bundle export is not available yet." },
      ],
    },
    "-",
    { label: "Sync Presets", reason: "Cloud preset sync is not available in the browser." },
    "-",
    { label: "Preset Bundle", reason: "The preset bundle dialog is not available yet." },
  ];

  useMenuDismiss(open, root, button, close, () => {
    const parent = submenu && root.current!.querySelector<HTMLElement>(`[aria-expanded=true][role=menuitem]`);
    if (!parent) return false;
    setSubmenu(null);
    if (root.current!.contains(document.activeElement)) parent.focus();
    return true;
  });

  const openMenu = () => {
    refreshToolpathsExportable();
    flushSync(() => setOpen(true));
    focusFirst(root.current!.querySelector<HTMLElement>("[role=menu]")!);
  };
  const openSubmenu = (label: string, parent: HTMLElement) => {
    flushSync(() => setSubmenu(label));
    focusFirst(parent.nextElementSibling as HTMLElement);
  };
  // Arrow keys move within the focused item's own menu; ArrowRight enters a submenu, ArrowLeft leaves it.
  const onKeyDown = (event: KeyboardEvent<HTMLDivElement>) => {
    const menu = event.currentTarget;
    const current = event.target as HTMLElement;
    const all = items(menu);
    const index = all.indexOf(current);
    if (index < 0) return;
    if (event.key === "ArrowDown" || event.key === "ArrowUp") {
      all[(index + (event.key === "ArrowDown" ? 1 : all.length - 1)) % all.length].focus();
    } else if (
      event.key === "ArrowRight" &&
      current.getAttribute("aria-haspopup") &&
      current.getAttribute("aria-disabled") !== "true"
    ) {
      openSubmenu(current.getAttribute("aria-label")!, current);
    } else if (event.key === "ArrowLeft" && menu.dataset.submenu) {
      setSubmenu(null);
      (menu.previousElementSibling as HTMLElement).focus();
    } else {
      if (event.key === "Tab") close();
      return;
    }
    event.preventDefault();
    event.stopPropagation();
  };

  const renderRows = (list: Row[], nested: boolean) =>
    list.map((row, index) => {
      if (row === "-") return <div key={`-${index}`} role="separator" className="menu-separator" />;
      const enabled = row.run !== undefined || (row.submenu !== undefined && row.reason === undefined);
      const expanded = submenu === row.label;
      const reasonId = row.reason && `${menuId}-${row.label.replace(/\W/g, "")}`;
      const onClick = (event: MouseEvent<HTMLButtonElement>) => {
        if (!enabled) return;
        if (row.submenu) {
          // Opens, never toggles: a mouse hover has already opened it. A keyboard click (Enter or Space)
          // focuses its first item.
          if (event.detail === 0) openSubmenu(row.label, event.currentTarget);
          else setSubmenu(row.label);
          return;
        }
        close();
        // A keyboard pick returns the focus to the File button.
        if (event.detail === 0) button.current!.focus();
        row.run!();
      };
      const control = (
        <button
          key={row.label}
          type="button"
          role="menuitem"
          aria-label={row.label}
          aria-disabled={enabled ? undefined : true}
          aria-describedby={reasonId}
          aria-haspopup={row.submenu ? "menu" : undefined}
          aria-expanded={row.submenu ? expanded : undefined}
          aria-keyshortcuts={row.shortcut ? shortcutAria(row.shortcut) : undefined}
          onClick={onClick}
          onPointerEnter={(event) => {
            if (!nested && event.pointerType === "mouse") setSubmenu(row.submenu && enabled ? row.label : null);
          }}
        >
          <span className="menu-label">{row.label}</span>
          {row.shortcut && <span className="menu-shortcut">{shortcutDisplay(row.shortcut)}</span>}
          {row.submenu && (
            <span className="menu-arrow" aria-hidden>
              ›
            </span>
          )}
          {row.reason && (
            <span className="menu-reason" id={reasonId}>
              {row.reason}
            </span>
          )}
        </button>
      );
      if (!row.submenu) return control;
      return (
        <div key={row.label} role="none" className="file-submenu">
          {control}
          {expanded && (
            <div className="context-menu" role="menu" aria-label={row.label} data-submenu="true" onKeyDown={onKeyDown}>
              {renderRows(row.submenu, true)}
            </div>
          )}
        </div>
      );
    });

  return (
    <div ref={root} className="file-menu">
      <button
        ref={button}
        className="bar-button"
        aria-haspopup="menu"
        aria-expanded={open}
        onClick={(event) => {
          if (open) close();
          else if (event.detail === 0) openMenu();
          else {
            refreshToolpathsExportable();
            setOpen(true);
          }
        }}
        onKeyDown={(event) => {
          if (event.key !== "ArrowDown" || open) return;
          event.preventDefault();
          openMenu();
        }}
      >
        <OrcaIcon name="topbar_file" /> <span>File</span>
      </button>
      {open && (
        <div className="context-menu" role="menu" aria-label="File" onKeyDown={onKeyDown}>
          {renderRows(rows, false)}
        </div>
      )}
      {confirming && (
        <NewProjectDialog
          onClose={(discard) => {
            setConfirming(false);
            if (discard) startNewProject();
          }}
        />
      )}
    </div>
  );
}

/** Plater::close_with_confirm before `new_project` (Plater.cpp:16064), without Save until there is a project writer. */
function NewProjectDialog({ onClose }: { onClose: (discard: boolean) => void }) {
  const dialog = useRef<HTMLDialogElement>(null);
  const discard = useRef(false);
  useEffect(() => dialog.current!.showModal(), []);
  const answer = (value: boolean) => {
    discard.current = value;
    dialog.current!.close();
  };
  return (
    <dialog
      ref={dialog}
      className="dialog"
      role="alertdialog"
      aria-labelledby="new-project-title"
      onClose={() => onClose(discard.current)}
    >
      <DialogHeader id="new-project-title" title="Discard the current project?" />
      <div className="dialog-body">
        <p>The model, its plates and slice results are closed. The selected presets stay.</p>
      </div>
      <footer className="dialog-footer">
        <button className="button" onClick={() => answer(false)}>
          Cancel
        </button>
        <button className="button danger" onClick={() => answer(true)}>
          Discard
        </button>
      </footer>
    </dialog>
  );
}
