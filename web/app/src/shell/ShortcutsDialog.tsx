import { useEffect, useRef, useState, useSyncExternalStore } from "react";
import { displayChord, displayParts, type KeyChord } from "../shortcuts/chords";
import { browserMayUseChord } from "../shortcuts/browserKeys";
import { IMPLEMENTED_SHORTCUTS } from "../shortcuts/implemented";
import {
  resetShortcutBinding,
  setShortcutBinding,
  shortcutRegistry,
  shortcutVersion,
  subscribeShortcuts,
} from "../shortcuts/registryInstance";
import { SHORTCUT_SECTIONS, SHORTCUT_TABLE } from "../shortcuts/shortcutTable";
import type { ShortcutContext, ShortcutEntry } from "../shortcuts/registry";
import { useApp } from "../state/store";
import { DialogHeader } from "./DialogHeader";
import { ShortcutCaptureDialog } from "./ShortcutCaptureDialog";
import { ShortcutQuestionDialog } from "./ShortcutQuestionDialog";
import "../styles/shortcuts.css";

const PAGES: readonly { context: ShortcutContext; label: string; caption: string }[] = [
  { context: "Global", label: "Global", caption: "Available anywhere in the window." },
  { context: "Plater", label: "Prepare", caption: "Available while the 3D view on the Prepare tab has focus." },
  {
    context: "Painting",
    label: "Painting",
    caption: "Available while a painting gizmo is open: supports, seam, fuzzy skin or color painting.",
  },
  { context: "ObjectList", label: "Objects list", caption: "Available while the object list has focus." },
  { context: "Preview", label: "Preview", caption: "Available while the 3D view on the Preview tab has focus." },
];

interface FixedRow {
  section: string;
  description: string;
  keys: string;
  preference?: string;
}

function fixedRows(
  context: ShortcutContext,
  preferences: ReturnType<typeof useApp.getState>["preferences"],
): FixedRow[] {
  if (context === "Plater") {
    const action = (value: number) => (value === 1 ? "Pan View" : value === 2 ? "Rotate View" : "None");
    return [
      { section: "Selection", description: "Deselect All", keys: "Esc" },
      { section: "Placement", description: "Movement step set to 1mm", keys: "Shift+any key" },
      { section: "Placement", description: "Movement in camera space", keys: "Ctrl/Cmd+any key" },
      {
        section: "Camera",
        description: action(preferences.leftMouseDragAction),
        keys: "Left mouse",
        preference: "left",
      },
      {
        section: "Camera",
        description: action(preferences.middleMouseDragAction),
        keys: "Middle mouse",
        preference: "middle",
      },
      {
        section: "Camera",
        description: action(preferences.rightMouseDragAction),
        keys: "Right mouse",
        preference: "right",
      },
      { section: "Camera", description: "Zoom View", keys: "Mouse wheel" },
    ];
  }
  if (context === "Painting") {
    return [
      { section: "Gizmos", description: "Deselect All", keys: "Esc" },
      { section: "Painting tools", description: "Support/Color Painting: adjust pen radius", keys: "Ctrl/Cmd+wheel" },
    ];
  }
  if (context === "ObjectList") return [{ section: "Selection", description: "Deselect All", keys: "Esc" }];
  if (context === "Preview") {
    return [{ section: "Sliders", description: "Move slider 5x faster", keys: "Shift or Ctrl/Cmd + any key" }];
  }
  return [];
}

const activeIds = new Set<string>(IMPLEMENTED_SHORTCUTS);
const ACTIVE_ROWS = SHORTCUT_TABLE.filter((entry) => activeIds.has(entry.id));
const joinParts = (chord: KeyChord | null, mac: boolean) => displayParts(chord, mac).join(" + ");
const names = (ids: readonly string[]) => ids.map((id) => shortcutRegistry.info(id).name).join(", ");

/** The Keyboard Shortcuts editor (KBShortcutsDialog.cpp:150-432), limited to actions that exist in the browser. */
export function ShortcutsDialog({
  onClose,
  initialPage,
  onPreferences,
}: {
  onClose: () => void;
  initialPage?: ShortcutContext;
  onPreferences?: (tab: "general" | "control" | "graphics") => void;
}) {
  useSyncExternalStore(subscribeShortcuts, shortcutVersion);
  const dialog = useRef<HTMLDialogElement>(null);
  const [page, setPage] = useState<ShortcutContext>(initialPage ?? "Global");
  const [capture, setCapture] = useState<ShortcutEntry | null>(null);
  const [question, setQuestion] = useState<{ title: string; message: string; confirm: () => void } | null>(null);
  const preferences = useApp((state) => state.preferences);
  const mac = shortcutRegistry.platform === "mac";

  useEffect(() => {
    if (dialog.current && !dialog.current.open) dialog.current.showModal();
  }, []);

  const askReplace = (title: string, message: string, apply: () => void) => {
    setQuestion({ title, message, confirm: apply });
  };

  const bindCaptured = (entry: ShortcutEntry, chord: KeyChord | null, conflictIds: string[]) => {
    setCapture(null);
    if (!conflictIds.length) {
      setShortcutBinding(entry.id, chord);
      return;
    }
    const message =
      chord === null
        ? `Unbind ${entry.name}?`
        : `${joinParts(chord, mac)} is assigned to ${names(conflictIds)}. Reassign it to ${entry.name}?`;
    askReplace(entry.name, message, () => {
      for (const id of conflictIds) setShortcutBinding(id, null);
      setShortcutBinding(entry.id, chord);
    });
  };

  const reset = (entry: ShortcutEntry) => {
    const fallback = shortcutRegistry.defaultChord(entry.id);
    const conflictIds = fallback ? shortcutRegistry.conflicts(entry.id, fallback) : [];
    if (!conflictIds.length) {
      resetShortcutBinding(entry.id);
      return;
    }
    const chordText = fallback ? joinParts(fallback, mac) : "";
    askReplace(
      entry.name,
      `The default ${chordText} is assigned to ${names(conflictIds)}. Reassign it to ${entry.name}?`,
      () => {
        for (const id of conflictIds) setShortcutBinding(id, null);
        resetShortcutBinding(entry.id);
      },
    );
  };

  const current = PAGES.find((candidate) => candidate.context === page)!;
  const rows = ACTIVE_ROWS.filter((entry) => (entry.contexts as readonly string[]).includes(page));
  const fixed = fixedRows(page, preferences);
  const sections = SHORTCUT_SECTIONS.filter((section) =>
    [...rows, ...fixed].some((entry) => entry.section === section),
  );

  return (
    <dialog ref={dialog} className="dialog shortcuts-dialog" aria-labelledby="shortcuts-title" onClose={onClose}>
      <DialogHeader id="shortcuts-title" title="Keyboard Shortcuts" close={() => dialog.current!.close()} />
      <div className="dialog-body shortcuts-dialog-body">
        <div role="tablist" aria-label="Keyboard Shortcuts pages" className="shortcuts-tabs">
          {PAGES.map((candidate) => (
            <button
              key={candidate.context}
              type="button"
              id={`shortcuts-${candidate.context}-tab`}
              role="tab"
              aria-selected={page === candidate.context}
              aria-controls={`shortcuts-${candidate.context}-panel`}
              className={page === candidate.context ? "shortcuts-tab active" : "shortcuts-tab"}
              onClick={() => setPage(candidate.context)}
            >
              {candidate.label}
            </button>
          ))}
        </div>
        <div
          role="tabpanel"
          id={`shortcuts-${page}-panel`}
          aria-labelledby={`shortcuts-${page}-tab`}
          className="shortcuts-page"
        >
          <p className="shortcuts-caption">{current.caption}</p>
          {sections.map((section) => (
            <section key={section} className="shortcuts-section">
              <h2>{section}</h2>
              <div className="shortcuts-list">
                {rows
                  .filter((entry) => entry.section === section)
                  .map((entry) => {
                    const binding = shortcutRegistry.binding(entry.id);
                    const customized = shortcutRegistry.isCustomized(entry.id);
                    return (
                      <div key={entry.id} className="shortcut-row" data-shortcut={entry.id}>
                        <div className="shortcut-description">
                          <span>{entry.name}</span>
                          {browserMayUseChord(binding) && (
                            <span className="shortcut-browser-note">The browser may use this key itself</span>
                          )}
                        </div>
                        <div className="shortcut-chord">
                          <kbd>{binding ? displayChord(binding) : "Unbound"}</kbd>
                          <button
                            type="button"
                            className="shortcut-action"
                            aria-label={`Edit ${entry.name}`}
                            title="Edit"
                            onClick={() => setCapture(entry)}
                          >
                            ✎
                          </button>
                          {customized && (
                            <button
                              type="button"
                              className="shortcut-action"
                              aria-label={`Reset ${entry.name}`}
                              title="Reset"
                              onClick={() => reset(entry)}
                            >
                              ↺
                            </button>
                          )}
                        </div>
                      </div>
                    );
                  })}
                {fixed
                  .filter((entry) => entry.section === section)
                  .map((entry) => (
                    <div key={`${entry.description}-${entry.keys}`} className="shortcut-row fixed">
                      <div className="shortcut-description">
                        <span>{entry.description}</span>
                      </div>
                      <div className="shortcut-chord">
                        <kbd>{entry.keys}</kbd>
                        {entry.preference ? (
                          <button
                            type="button"
                            className="shortcut-action"
                            aria-label={`Preferences for ${entry.keys}`}
                            title="Preferences"
                            onClick={() => onPreferences?.("control")}
                          >
                            ⚙
                          </button>
                        ) : (
                          <span className="shortcut-lock" title="Not customizable" aria-label="Not customizable">
                            🔒
                          </span>
                        )}
                      </div>
                    </div>
                  ))}
              </div>
            </section>
          ))}
        </div>
      </div>
      {capture && (
        <ShortcutCaptureDialog
          key={capture.id}
          entry={capture}
          registry={shortcutRegistry}
          onCancel={() => setCapture(null)}
          onDone={(chord, conflictIds) => bindCaptured(capture, chord, conflictIds)}
        />
      )}
      {question && (
        <ShortcutQuestionDialog
          title={question.title}
          message={question.message}
          onCancel={() => setQuestion(null)}
          onConfirm={() => {
            question.confirm();
            setQuestion(null);
          }}
        />
      )}
    </dialog>
  );
}
