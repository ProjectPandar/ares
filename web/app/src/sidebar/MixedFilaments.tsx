import type { FilamentSlotEdit, FilamentSlots } from "@ares-slicer/wasm";
import { Fragment, lazy, Suspense, useState } from "react";
import { type SlotColours, swatchStyle } from "../state/filamentColours";

const MixedFilamentDialog = lazy(() =>
  import("./MixedFilamentDialog").then((module) => ({ default: module.MixedFilamentDialog })),
);

/**
 * Under the filament rows, `update_mixed_filament_list` (Plater.cpp:4358-4391) shows the "Add Mixed Filament"
 * button with two or more physical filaments, no mixed one and fewer than 64, else the "Mixed Filament" panel: one
 * row per mixed slot, its number on its colour, then each component's number and percentage (:4454-4660).
 */
export function MixedFilaments({
  view,
  names,
  swatches,
  disabled,
  edit,
}: {
  view: FilamentSlots;
  names: string[];
  swatches: SlotColours[];
  disabled: boolean;
  edit: (edit: FilamentSlotEdit) => void;
}) {
  const [adding, setAdding] = useState(false);
  const physical = view.slots.flatMap(({ isMixed }, index) =>
    isMixed ? [] : [{ slot: index + 1, name: names[index] ?? "", swatch: swatchStyle(swatches[index]) }],
  );
  const mixed = view.slots.flatMap((slot, index) => (slot.isMixed ? [{ ...slot, index }] : []));
  if (physical.length < 2) return null;
  return (
    <>
      {mixed.length === 0 ? (
        view.canAddMixed && (
          <button type="button" className="button" disabled={disabled} onClick={() => setAdding(true)}>
            Add Mixed Filament
          </button>
        )
      ) : (
        <section className="mixed-filaments" aria-labelledby="mixed-filaments-title">
          <h3 id="mixed-filaments-title">Mixed Filament</h3>
          {mixed.map(({ index, components, percentages }) => (
            <div className="filament-row" key={index}>
              <span
                className="filament-swatch"
                data-testid={`filament-swatch-${index + 1}`}
                style={swatchStyle(swatches[index])}
              >
                {index + 1}
              </span>
              <span className="mixed-filament-components">
                {components.map((component, position) => (
                  <Fragment key={position}>
                    {position > 0 && " + "}
                    <span className="filament-swatch" style={swatchStyle(swatches[component - 1])}>
                      {component}
                    </span>
                    {` ${percentages[position] ?? 0}%`}
                  </Fragment>
                ))}
              </span>
            </div>
          ))}
        </section>
      )}
      {adding && (
        <Suspense>
          <MixedFilamentDialog
            physical={physical}
            onAdd={(components, ratios) => edit({ kind: "add_mixed", components, ratios })}
            onClose={() => setAdding(false)}
          />
        </Suspense>
      )}
    </>
  );
}
