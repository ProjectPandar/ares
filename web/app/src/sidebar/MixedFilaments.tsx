import type { FilamentSlotEdit, FilamentSlots } from "@ares-slicer/wasm";
import { Fragment, lazy, Suspense, useEffect, useRef, useState } from "react";
import { type SlotColours, swatchStyle } from "../state/filamentColours";
import type { MixedRecipe } from "./MixedFilamentDialog";
import "./mixedFilaments.css";

const MixedFilamentDialog = lazy(() =>
  import("./MixedFilamentDialog").then((module) => ({ default: module.MixedFilamentDialog })),
);

/** The row's "Edit / Delete / Merge" menu (Plater.cpp:4723-4777); Merge with and Delete are not ported yet. */
function RowMenu({ disabled, onEdit }: { disabled: boolean; onEdit: () => void }) {
  const [open, setOpen] = useState(false);
  const root = useRef<HTMLDivElement>(null);
  useEffect(() => {
    if (!open) return;
    const close = (event: Event) => {
      if (event instanceof KeyboardEvent ? event.key === "Escape" : !root.current?.contains(event.target as Node))
        setOpen(false);
    };
    document.addEventListener("pointerdown", close);
    document.addEventListener("keydown", close);
    return () => {
      document.removeEventListener("pointerdown", close);
      document.removeEventListener("keydown", close);
    };
  }, [open]);
  return (
    <div ref={root} className="mixed-filament-menu">
      <button
        type="button"
        className="mixed-filament-menu-button"
        title="Edit / Delete / Merge"
        aria-label="Edit / Delete / Merge"
        aria-haspopup="menu"
        aria-expanded={open}
        disabled={disabled}
        onClick={() => setOpen(!open)}
      >
        ⋯
      </button>
      {open && (
        <div className="context-menu" role="menu" aria-label="Mixed filament">
          <button
            type="button"
            role="menuitem"
            onClick={() => {
              setOpen(false);
              onEdit();
            }}
          >
            Edit
          </button>
        </div>
      )}
    </div>
  );
}

/**
 * Under the filament rows, `update_mixed_filament_list` (Plater.cpp:4358-4391) shows the "Add Mixed Filament"
 * button with two or more physical filaments, no mixed one and fewer than 64, else the "Mixed Filament" panel: one
 * row per mixed slot, its number on its colour, then each component's number and percentage, then its menu
 * (:4454-4777). The swatch, the components and the menu's Edit open `edit_mixed_filament` (:5188-5343) on a
 * two-component slot without a gradient.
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
  const [dialog, setDialog] = useState<{ slot: number; initial: MixedRecipe } | "add" | null>(null);
  const physical = view.slots.flatMap(({ isMixed }, index) =>
    isMixed ? [] : [{ slot: index + 1, name: names[index] ?? "", swatch: swatchStyle(swatches[index]) }],
  );
  const mixed = view.slots.flatMap((slot, index) => (slot.isMixed ? [{ ...slot, index }] : []));
  if (physical.length < 2) return null;
  return (
    <>
      {mixed.length === 0 ? (
        view.canAddMixed && (
          <button type="button" className="button" disabled={disabled} onClick={() => setDialog("add")}>
            Add Mixed Filament
          </button>
        )
      ) : (
        <section className="mixed-filaments" aria-labelledby="mixed-filaments-title">
          <h3 id="mixed-filaments-title">Mixed Filament</h3>
          {mixed.map(({ index, components, percentages, mixedGradient, mixedGradientReversed }) => {
            const editable = !disabled && !mixedGradient && components.length === 2;
            // A gradient row draws [from] → [to] in the range's direction (`Plater.cpp:4596-4720`).
            const reversed = mixedGradient && mixedGradientReversed && components.length === 2;
            const shownComponents = reversed ? [components[1]!, components[0]!] : components;
            const shownPercentages = reversed ? [percentages[1], percentages[0]] : percentages;
            const separator = mixedGradient ? " → " : " + ";
            // A ratio count other than the components' resets to an even split (Plater.cpp:5228-5238).
            const ratios = percentages.length === 2 ? percentages : [50, 50];
            const open = () =>
              setDialog({
                slot: index + 1,
                initial: { components: [components[0]!, components[1]!], ratios: [ratios[0]!, ratios[1]!] },
              });
            return (
              <div className="filament-row" key={index}>
                <button
                  type="button"
                  className="filament-swatch"
                  data-testid={`filament-swatch-${index + 1}`}
                  disabled={!editable}
                  style={swatchStyle(swatches[index])}
                  onClick={open}
                >
                  {index + 1}
                </button>
                <button
                  type="button"
                  className="mixed-filament-components"
                  title={shownComponents
                    .map((component, position) => `${component} (${shownPercentages[position] ?? 0}%)`)
                    .join(separator)}
                  disabled={!editable}
                  onClick={open}
                >
                  {shownComponents.map((component, position) => (
                    <Fragment key={position}>
                      {position > 0 && separator}
                      <span className="filament-swatch" style={swatchStyle(swatches[component - 1])}>
                        {component}
                      </span>
                      {!mixedGradient && ` ${shownPercentages[position] ?? 0}%`}
                    </Fragment>
                  ))}
                </button>
                <RowMenu disabled={!editable} onEdit={open} />
              </div>
            );
          })}
        </section>
      )}
      {dialog && (
        <Suspense>
          <MixedFilamentDialog
            title={dialog === "add" ? "Add Mixed Filament" : "Edit Mixed Filament"}
            physical={physical}
            initial={dialog === "add" ? undefined : dialog.initial}
            preview={dialog === "add" ? undefined : swatches[dialog.slot - 1]}
            onOk={({ components, ratios }) =>
              edit(
                dialog === "add"
                  ? { kind: "add_mixed", components, ratios }
                  : { kind: "edit_mixed", slot: dialog.slot, components, ratios },
              )
            }
            onClose={() => setDialog(null)}
          />
        </Suspense>
      )}
    </>
  );
}
