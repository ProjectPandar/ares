import type { MenuRow } from "../../shell/MenuRows";
import { activeFilamentNames, assignFilament } from "../../state/filamentAssignment";
import { slotColours, swatchStyle } from "../../state/filamentColours";
import { useApp } from "../../state/store";
import { selectedObject, targetsOf, targetVolume, type MenuContext } from "./context";

export function filamentRows(ctx: MenuContext): MenuRow[] {
  const state = useApp.getState();
  const names = activeFilamentNames(state.presetSelection, ctx.scene);
  if (!state.plater || names.length < 2) return [];
  const targets = targetsOf(ctx);
  if (
    targets.every(
      ({ instance, object, volume }) => instance !== undefined && volume === undefined && object === targets[0]!.object,
    )
  )
    return [];
  const volumes = targets.map(({ object, volume }) => targetVolume(selectedObject(ctx.scene, object), volume));
  const modifier = volumes.some((volume) => volume?.type === "ParameterModifier");
  if (
    !targets.some(
      ({ volume }, i) =>
        volume === undefined || volumes[i]?.type === "ModelPart" || volumes[i]?.type === "ParameterModifier",
    )
  )
    return [];
  const swatches = slotColours(state.presetSelection, ctx.scene.settings ?? null, ctx.scene.filamentSlots);
  const label = targets.length === 1 ? "Change Filament" : "Set Filament for selected items";
  return [
    {
      label,
      title: label,
      disabled: ctx.busy,
      submenu: [
        ...(modifier
          ? [{ label: "Default", title: "Default", disabled: ctx.busy, run: () => void assignFilament({ targets }, 0) }]
          : []),
        ...names.map((name, index) => ({
          label: name || `Filament ${index + 1}`,
          ariaLabel: name ? `Filament ${index + 1}: ${name}` : `Filament ${index + 1}`,
          title: name || `Filament ${index + 1}`,
          disabled: ctx.busy,
          swatch: swatchStyle(swatches[index]),
          swatchText: String(index + 1),
          run: () => void assignFilament({ targets }, index + 1),
        })),
      ],
    },
  ];
}
