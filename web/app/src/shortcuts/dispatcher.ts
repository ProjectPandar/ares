import { pressFilamentDigit } from "./filamentDigits";
import { selectObject } from "../state/actions";
import { useApp } from "../state/store";
import { chordFromEvent, editsText, formatChord } from "./chords";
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
  beforeRun?: () => void,
) {
  let match: ShortcutMatch | null = shortcutRegistry.match(context, chord);
  if (!match && context === "Plater" && formatChord(chord) === REDO_ALIAS) match = { id: "Redo", stepModifiers: 0 };
  if (!match && context === "ObjectList" && formatChord(chord) === "Backspace")
    match = { id: "DeleteSelected", stepModifiers: 0 };
  if (!match) return false;
  const action = SHORTCUT_ACTIONS[match.id as keyof typeof SHORTCUT_ACTIONS];
  if (!action || !action.available(event, match, context)) return false;
  event.preventDefault();
  if (!event.repeat || shortcutRegistry.info(match.id).repeatable) {
    beforeRun?.();
    void action.run(event, match, context);
  }
  return true;
}

const FIELD_SELECTOR = "input, textarea, select, [contenteditable]";

function fieldFocused(event: KeyboardEvent): boolean {
  const target = event.target;
  return target instanceof Element && target.closest(FIELD_SELECTOR) !== null;
}

function commitFocusedField(event: KeyboardEvent) {
  const target = event.target;
  const field =
    target instanceof HTMLElement && target.matches(FIELD_SELECTOR)
      ? target
      : document.activeElement instanceof HTMLElement && document.activeElement.matches(FIELD_SELECTOR)
        ? document.activeElement
        : null;
  field?.blur();
}

/** One keydown dispatcher for Global and canvas shortcuts; returns whether the event was handled. */
export function handleShortcutEvent(event: KeyboardEvent): boolean {
  if (event.defaultPrevented || event.isComposing || document.querySelector("dialog[open]")) return false;
  const chord = chordFromEvent(event, shortcutRegistry.platform === "mac");
  if (!chord) return false;
  if (fieldFocused(event)) {
    if (editsText(chord, shortcutRegistry.platform === "mac")) return false;
    return tryAction("Global", chord, event, () => commitFocusedField(event));
  }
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
  // wxKeyboardState::HasModifiers() excludes Shift (wx/kbdstate.h:62-65): Shift+Esc deselects too.
  if (!chord.ctrl && !chord.alt && !chord.rawCtrl && chord.key === "Esc") {
    selectObject(null);
    return true;
  }
  if (
    route === "/prepare" &&
    !chord.ctrl &&
    !chord.alt &&
    !chord.rawCtrl &&
    /^[0-9]$/.test(chord.key) &&
    shortcutHost().currentGizmo?.() !== "mmuSegmentation"
  ) {
    pressFilamentDigit(chord.key);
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
