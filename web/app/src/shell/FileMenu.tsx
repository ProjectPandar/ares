import { useRouter, useRouterState } from "@tanstack/react-router";
import { type RefObject, useRef, useState } from "react";
import { flushSync } from "react-dom";
import { exportGcode } from "../state/actions";
import { newProjectWithConfirm, openRecentProject } from "../state/projectClose";
import { canExportSlicedFile, exportDrc, exportGeneric3mf, exportSlicedFile, exportStl } from "../state/exports";
import { clearRecentProjects } from "../state/recentFiles";
import { promptSaveProjectAs, saveProject, saveProjectBlocker } from "../state/saveProject";
import { canExportToolpaths, exportToolpathsObj } from "../state/toolpathExport";
import { useApp } from "../state/store";
import { OrcaIcon } from "./icons";
import { MenuRows, type MenuRow } from "./MenuRows";
import { useMenuDismiss } from "./useMenuDismiss";

const focusFirst = (menu: HTMLElement) => {
  const all = [...menu.querySelectorAll<HTMLElement>(":scope > [role=menuitem], :scope > [role=menuitemcheckbox]")];
  (all.find((item) => item.getAttribute("aria-disabled") !== "true") ?? all[0])?.focus();
};

/**
 * MainFrame::init_menubar_as_editor's File menu (MainFrame.cpp:3030-3183, :3741-3779 on macOS), shown by
 * BBLTopbar's File tool (BBLTopbar.cpp:290-292, :647-659). Items the web cannot perform yet are disabled
 * with their reason.
 */
export function FileMenu({
  importInput,
  zipInput,
  projectInput,
  presetInput,
}: {
  importInput: RefObject<HTMLInputElement | null>;
  zipInput: RefObject<HTMLInputElement | null>;
  projectInput: RefObject<HTMLInputElement | null>;
  presetInput: RefObject<HTMLInputElement | null>;
}) {
  const state = useApp();
  const { engine, loadingFile, slice, projectDirty, recentFiles } = state;
  const router = useRouter();
  const previewShown = useRouterState({ select: (route) => route.location.pathname === "/preview" });
  const [toolpathsExportable, setToolpathsExportable] = useState(false);
  const [open, setOpen] = useState(false);
  const root = useRef<HTMLDivElement>(null);
  const button = useRef<HTMLButtonElement>(null);
  const ready = engine === "ready";
  const slicing = slice.status === "slicing";
  const saveReason = saveProjectBlocker(state);
  const save = saveReason || !projectDirty ? undefined : () => void saveProject();
  const saveAs = saveReason ? undefined : () => void promptSaveProjectAs();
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
  };
  const startNewProject = () => {
    void newProjectWithConfirm().then((proceed) => {
      if (proceed) void router.navigate({ to: "/prepare" });
    });
  };
  const rows: MenuRow[] = [
    { label: "New Window", run: () => window.open(location.origin + location.pathname, "_blank", "noopener") },
    { label: "New Project", run: slicing ? undefined : startNewProject },
    {
      label: "Open Project…",
      shortcut: "OpenProject",
      run: ready && !loadingFile && !slicing ? () => projectInput.current!.click() : undefined,
    },
    {
      label: "Recent files",
      reason: recentFiles.length ? undefined : "No recent files.",
      submenu: [
        ...recentFiles.map((entry) => ({
          label: entry.filename,
          run: () => void openRecentProject(entry),
        })),
        ...(recentFiles.length ? ["-" as const] : []),
        {
          label: "Clear Recent Files",
          run: recentFiles.length ? () => void clearRecentProjects() : undefined,
        },
      ],
    },
    {
      label: "Save Project",
      shortcut: "SaveProject",
      run: save,
      reason: saveReason ?? (projectDirty ? undefined : "No unsaved changes."),
    },
    { label: "Save Project as…", shortcut: "SaveProjectAs", run: saveAs, reason: saveReason },
    "-",
    {
      label: "Import",
      submenu: [
        {
          label: "Import 3MF/STL…",
          shortcut: "ImportModel",
          run: ready && !loadingFile ? () => importInput.current!.click() : undefined,
        },
        {
          label: "Import ZIP Archive…",
          run: ready && !loadingFile ? () => zipInput.current!.click() : undefined,
        },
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
        {
          label: "Export all objects as one DRC…",
          run: canExportModel ? () => void exportDrc(null, false, state.filamentSelection) : undefined,
        },
        {
          label: "Export all objects as DRCs…",
          run: canExportModel ? () => void exportDrc(null, true, state.filamentSelection) : undefined,
        },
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
        {
          label: "Export Preset Bundle…",
          run: ready ? () => useApp.setState({ presetExportOpen: true }) : undefined,
        },
      ],
    },
    "-",
    { label: "Sync Presets", reason: "Cloud preset sync is not available in the browser." },
    "-",
    { label: "Preset Bundle", reason: "The preset bundle dialog is not available yet." },
  ];

  useMenuDismiss(open, root, button, close);

  const openMenu = () => {
    refreshToolpathsExportable();
    flushSync(() => setOpen(true));
    requestAnimationFrame(() => {
      const menu = root.current?.querySelector<HTMLElement>("[role=menu]");
      if (menu) focusFirst(menu);
    });
  };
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
        <MenuRows
          rows={rows}
          label="File"
          onClose={() => {
            close();
            button.current?.focus();
          }}
        />
      )}
    </div>
  );
}
