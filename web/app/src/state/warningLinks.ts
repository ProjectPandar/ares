import type { WarningTarget } from "@ares-slicer/wasm";
import { chooseFilamentTarget } from "./filamentAssignment";
import type { LayoutPage } from "../sidebar/layoutTypes";
import { FILAMENT_PAGES, PRINTER_PAGES } from "../sidebar/presetLayout";
import { type OptionJump, useApp } from "./store";

let jumpToken = 0;

const rowKeys = (row: LayoutPage["groups"][number]["rows"][number]): string[] =>
  row.kind === "line" ? row.options.map((option) => option.key) : row.kind === "separator" ? [] : [row.key];

/** Tab.cpp:8786-8790: the bed texture/model search entries jump to the printable_area row. */
export function optionFocusKey(optionKey: string): string {
  return optionKey === "bed_custom_texture" || optionKey === "bed_custom_model" ? "printable_area" : optionKey;
}

/** The settings page holding `optionKey`, or undefined when no page shows it. */
export function optionPage(pages: readonly LayoutPage[], optionKey: string): LayoutPage | undefined {
  const key = optionFocusKey(optionKey);
  return pages.find((page) => page.groups.some((group) => group.rows.some((row) => rowKeys(row).includes(key))));
}

function scopeOf(optionKey: string): OptionJump["scope"] {
  if (optionPage(PRINTER_PAGES, optionKey)) return "printer";
  if (optionPage(FILAMENT_PAGES, optionKey)) return "filament";
  return "process";
}

/** Jumps to an option from settings search (Sidebar::jump_to_option). */
export function jumpToSetting(optionKey: string, scope: NonNullable<OptionJump["scope"]>, page?: string) {
  useApp.setState({
    optionJump: {
      optionKey,
      scope,
      ...(page ? { page } : {}),
      token: ++jumpToken,
    },
  });
}

/** Clears a consumed jump when it is still the current one. */
export function clearOptionJump(token?: number) {
  const current = useApp.getState().optionJump;
  if (!current || (token !== undefined && current.token !== token)) return;
  useApp.setState({ optionJump: null });
}

/** Native `Jump to [object] (option_key)` link text (`Plater.cpp:11315-11318`). */
export function warningLinkText(target: WarningTarget): string | null {
  if (!target.objectName && !target.optionKey) return null;
  let text = "Jump to";
  if (target.objectName) text += ` [${target.objectName}]`;
  if (target.optionKey) text += ` (${target.optionKey})`;
  return text;
}

/**
 * Selects the link's object/instance and sets the option jump for the settings panels.
 * Validation warnings always target the process tab (`Plater.cpp:11311`); errors resolve
 * printer/filament/process by the option's settings page (`NotificationManager.cpp:148-160`).
 */
export function jumpToWarning(target: WarningTarget, resolveOptionScope = false) {
  const scene = useApp.getState().scene;
  if (target.objectId !== undefined) {
    const object = scene?.objects.find(({ id }) => id === target.objectId);
    if (object) {
      const instance =
        target.instanceId === undefined
          ? -1
          : object.instances.findIndex((candidate) => candidate.id[1] === target.instanceId);
      chooseFilamentTarget({ object: object.id, ...(instance >= 0 ? { instance } : {}) }, "select");
    }
  }
  if (!target.optionKey) {
    clearOptionJump();
    return;
  }
  const scope = resolveOptionScope ? scopeOf(target.optionKey) : "process";
  const selected = useApp.getState().scene?.objects.find(({ id }) => id === target.objectId);
  useApp.setState({
    optionJump: {
      optionKey: target.optionKey,
      scope,
      ...(scope === "process" && selected ? { objectId: selected.id } : {}),
      ...(selected && target.instanceId !== undefined ? { instanceId: target.instanceId } : {}),
      token: ++jumpToken,
    },
  });
}
