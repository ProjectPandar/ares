import { isShortcut } from "../shell/keys";
import { selectObject } from "../state/actions";
import { useApp } from "../state/store";
import { chordFromEvent, formatChord } from "./chords";
import { shortcutHost } from "./host";
import type { ShortcutContext, ShortcutMatch } from "./registry";
import { shortcutRegistry } from "./registryInstance";
import { SHORTCUT_ACTIONS } from "./shortcutActions";

const PAINTING_GIZMOS = new Set(["supportPainting", "seamPainting", "fuzzyPainting", "mmuSegmentation"]);
/** ObjectList keys the old window-level listener handled on both tabs; other ObjectList rows stay Prepare-only. */
const PREVIEW_OBJECT_LIST = new Set(["DeleteSelected", "AddInstance", "RemoveInstance"]);
/** Browser compatibility alias kept from the old PreparePage handler (`Redo` source default is Ctrl+Y). */
const REDO_ALIAS = "Ctrl+Shift+Z";

function routePath() {
  return window.location.hash.replace(/^#/, "") || "/prepare";
}

function tryAction(
  context: ShortcutContext,
  chord: NonNullable<ReturnType<typeof chordFromEvent>>,
  event: KeyboardEvent,
) {
  let match: ShortcutMatch | null = shortcutRegistry.match(context, chord);
  if (!match && context === "Plater" && formatChord(chord) === REDO_ALIAS) match = { id: "Redo", stepModifiers: 0 };
  if (!match && context === "ObjectList" && formatChord(chord) === "Backspace")
    match = { id: "DeleteSelected", stepModifiers: 0 };
  if (!match) return false;
  const action = SHORTCUT_ACTIONS[match.id as keyof typeof SHORTCUT_ACTIONS];
  if (!action || !action.available(event, match, context)) return false;
  event.preventDefault();
  if (!event.repeat || shortcutRegistry.info(match.id).repeatable) void action.run(event, match, context);
  return true;
}

/** One keydown dispatcher for Global and canvas shortcuts; returns whether the event was handled. */
export function handleShortcutEvent(event: KeyboardEvent): boolean {
  if (!isShortcut(event) || event.isComposing) return false;
  const chord = chordFromEvent(event, shortcutRegistry.platform === "mac");
  if (!chord) return false;
  if (tryAction("Global", chord, event)) return true;
  const route = routePath();
  const context: ShortcutContext | null = route === "/preview" ? "Preview" : route === "/prepare" ? "Plater" : null;
  if (context) {
    if (useApp.getState().selectedObject !== null) {
      const objectListId =
        shortcutRegistry.lookup("ObjectList", chord) ?? (formatChord(chord) === "Backspace" ? "DeleteSelected" : null);
      if (
        (route === "/prepare" || (objectListId !== null && PREVIEW_OBJECT_LIST.has(objectListId))) &&
        tryAction("ObjectList", chord, event)
      )
        return true;
    }
    const gizmo = shortcutHost().currentGizmo?.() ?? null;
    if (context === "Plater" && gizmo && PAINTING_GIZMOS.has(gizmo) && tryAction("Painting", chord, event)) return true;
    if (tryAction(context, chord, event)) return true;
  }
  if (!chord.ctrl && !chord.shift && !chord.alt && !chord.rawCtrl && chord.key === "Esc") {
    selectObject(null);
    return true;
  }
  return false;
}

export function attachShortcutDispatcher(): () => void {
  const onKey = (event: KeyboardEvent) => {
    handleShortcutEvent(event);
  };
  window.addEventListener("keydown", onKey);
  return () => window.removeEventListener("keydown", onKey);
}
