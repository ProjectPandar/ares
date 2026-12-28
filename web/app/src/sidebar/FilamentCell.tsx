import type { FilamentTarget } from "@ares-slicer/wasm";
import { activeFilamentNames, assignFilament } from "../state/filamentAssignment";
import { slotColours, swatchStyle } from "../state/filamentColours";
import { useApp } from "../state/store";
import { FilamentMenu } from "./FilamentMenu";

import "./filamentAssignment.css";

const slotLabel = (slot: number) => (slot ? `Filament ${slot}` : "Default");

/** ObjectList's Fila. column editor (GUI_ObjectList.cpp:459–482). */
export function FilamentCell({
  name,
  target,
  slot,
  modifier = false,
}: {
  name: string;
  target: FilamentTarget;
  slot: number;
  modifier?: boolean;
}) {
  const scene = useApp((state) => state.scene);
  const selection = useApp((state) => state.presetSelection);
  const available = useApp((state) => Boolean(state.plater) && !state.arranging && state.slice.status !== "slicing");
  const count = activeFilamentNames(selection, scene).length;
  if (count < 2) return null;
  const swatches = slotColours(selection, scene?.settings ?? null, scene?.filamentSlots);
  const choices = Array.from({ length: count + Number(modifier) }, (_, index) => index + Number(!modifier));
  const background = (value: number) => swatchStyle(swatches[value - 1]);
  const options = choices.map((value) => ({
    value,
    label: slotLabel(value),
    swatch: background(value),
  }));
  return (
    <FilamentMenu
      menuLabel={`Filament for ${name}`}
      triggerLabel={`Edit filament for ${name}`}
      triggerClassName="filament-cell"
      triggerContent={
        <span
          className="filament-swatch"
          role="img"
          aria-label={slotLabel(slot)}
          title={slotLabel(slot)}
          style={background(slot)}
        >
          {slot || "–"}
        </span>
      }
      options={options}
      selected={slot}
      disabled={!available}
      onSelect={(value) => void assignFilament({ cell: target }, value)}
    />
  );
}
