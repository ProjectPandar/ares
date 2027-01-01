import type { MenuRow } from "../../shell/MenuRows";
import type { ProcessSettingsTarget } from "../../state/processSettings";
import { copyProcessSettings, pasteProcessSettings, processSettingsKind } from "../../state/processSettings";
import { openObjectProcessSettings } from "../../state/objectProcessScope";
import { flushChecked, flushEnabled, toggleFlushOption } from "../objectMenuState";
import { objectIndex, targetsOf, type MenuContext } from "./context";

function processTargets(ctx: MenuContext): ProcessSettingsTarget[] {
  const result: ProcessSettingsTarget[] = [];
  for (const target of targetsOf(ctx)) {
    const object = objectIndex(ctx.scene, target.object);
    if (object < 0) continue;
    if (target.volume === undefined) result.push({ object });
    else {
      const volume = ctx.scene.objects[object].volumes.findIndex(({ id }) => id === target.volume);
      if (volume >= 0) result.push({ object, volume });
    }
  }
  return result;
}

export function processRows(ctx: MenuContext): MenuRow[] {
  const targets = processTargets(ctx);
  if (!targets.length) return [];
  const canPaste = ctx.clipboard !== null && ctx.clipboard.kind === processSettingsKind(targets[0]!);
  return [
    {
      label: "Edit Process Settings",
      title: "Edit Process Settings",
      disabled: ctx.busy,
      run: openObjectProcessSettings,
    },
    {
      label: "Copy Process Settings",
      title: "Copy Process Settings",
      disabled: ctx.busy || targets.length !== 1,
      run: () => void copyProcessSettings(targets),
    },
    {
      label: "Paste Process Settings",
      title: "Paste Process Settings",
      disabled: ctx.busy || !canPaste,
      run: () => void pasteProcessSettings(targets),
    },
  ];
}

export function flushRows(ctx: MenuContext): MenuRow[] {
  const flush = ctx.flush;
  if (!flush) return [];
  const items = [
    ["flush_into_infill", "Flush into objects' infill"],
    ["flush_into_objects", "Flush into this object"],
    ["flush_into_support", "Flush into objects' support"],
  ] as const;
  return [
    {
      label: "Flush Options",
      title: "Flush Options",
      disabled: ctx.busy,
      submenu: items.map(([key, label]) => {
        const checked = flushChecked(flush, key);
        return {
          label,
          title: label,
          checked,
          disabled: ctx.busy || !flushEnabled(flush),
          run: () => void toggleFlushOption(ctx.objectIndex, key, checked),
        };
      }),
    },
  ];
}
