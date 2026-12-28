import { useEffect, useRef, useState } from "react";
import { activeFilamentNames } from "../state/filamentAssignment";
import { slotColours, swatchStyle } from "../state/filamentColours";
import { addCodeAsTick, addCustomGcode, deleteTick, switchFilamentChange } from "../state/layerTicks";
import { useApp } from "../state/store";
import type { TickMarker } from "./layerTicks";

/** The slider menu is enabled whenever the plate has a slider; only an exported G-code view has none. */
export function hasTickMenu(_filaments: number, _marker: TickMarker | undefined) {
  return true;
}

/**
 * The layer slider's right-click menu for the selected thumb's layer (`render_menu`,
 * IMSlider.cpp:1494-1519): the add menu (`render_add_menu`, :1521-1576) or the tick's edit menu
 * (`render_edit_menu`, :1578-1634). Closes on a pick, Escape or a click elsewhere.
 */
export function LayerTickMenu({
  zs,
  layer,
  marker,
  position,
  onClose,
  onCustom,
  onJump,
}: {
  zs: Float32Array;
  /** 0-based layer of the selected thumb. */
  layer: number;
  /** The tick on that layer, if any. */
  marker?: TickMarker;
  position: [number, number];
  onClose: () => void;
  onCustom: (text: string) => void;
  onJump: () => void;
}) {
  const menu = useRef<HTMLDivElement>(null);
  const [open, setOpen] = useState(false);
  const scene = useApp((state) => state.scene);
  const selection = useApp((state) => state.presetSelection);
  const ticks = useApp((state) => state.plateTicks);
  const canChange = ticks?.canChangeColour ?? false;
  const onlyExtruder = ticks?.onlyExtruder ?? -1;
  const sequential = ticks?.sequential ?? false;
  const template = ticks?.templateCustomGcode ?? "";
  const pause = ticks?.machinePauseGcode ?? "";
  const slicing = useApp((state) => state.slice.status === "slicing");
  const names = activeFilamentNames(selection, scene);
  const swatches = slotColours(selection, scene?.settings ?? null, scene?.filamentSlots);
  const templateColour = swatches[Math.max(0, onlyExtruder - 1)]?.primary ?? "";
  useEffect(() => {
    const close = (event: Event) => {
      if (event instanceof KeyboardEvent ? event.key === "Escape" : !menu.current?.contains(event.target as Node))
        onClose();
    };
    document.addEventListener("pointerdown", close);
    document.addEventListener("keydown", close);
    return () => {
      document.removeEventListener("pointerdown", close);
      document.removeEventListener("keydown", close);
    };
  }, [onClose]);
  const add = (type: "PausePrint" | "Template", colour = "") => {
    onClose();
    void addCodeAsTick(zs, layer, type, { color: colour });
  };
  const filamentChoices = (switchTick: boolean) => (
    <div className="layer-tick-choices" role="menu" aria-label="Change Filament">
      {names.map((_, index) => (
        <button
          key={index}
          type="button"
          role="menuitem"
          title="Change filament at the beginning of this layer."
          onClick={() => {
            onClose();
            void (switchTick
              ? switchFilamentChange(zs, layer, index + 1, swatches[index]?.primary ?? "")
              : addCodeAsTick(zs, layer, "ToolChange", {
                  extruder: index + 1,
                  color: swatches[index]?.primary ?? "",
                }));
          }}
        >
          <span className="filament-swatch" aria-hidden="true" style={swatchStyle(swatches[index])}>
            {index + 1}
          </span>
          {`Filament ${index + 1}`}
        </button>
      ))}
    </div>
  );
  const changeFilament = (switchTick: boolean) => (
    <div className="layer-tick-filaments" role="presentation">
      <button
        type="button"
        role="menuitem"
        title="Change filament at the beginning of this layer."
        aria-haspopup="menu"
        aria-expanded={open}
        aria-disabled={canChange && !slicing ? undefined : true}
        onClick={() => canChange && !slicing && setOpen(!open)}
        onKeyDown={(event) => {
          if (event.key !== "ArrowRight" || !canChange || slicing) return;
          event.preventDefault();
          setOpen(true);
        }}
      >
        Change Filament
        <span aria-hidden="true">›</span>
      </button>
      {open && filamentChoices(switchTick)}
    </div>
  );
  const row = (label: string, title: string, action: () => void, disabled = false) => (
    <button
      type="button"
      role="menuitem"
      title={title}
      disabled={disabled}
      aria-disabled={disabled ? true : undefined}
      onClick={() => !disabled && action()}
    >
      {label}
    </button>
  );
  const edit = marker?.tick.type;
  return (
    <div
      ref={menu}
      className="context-menu"
      role="menu"
      aria-label="Layer tick menu"
      style={{ left: position[0], top: position[1] }}
    >
      {marker ? (
        <>
          {edit === "PausePrint" &&
            row("Delete Pause", `Pause: "${pause}"`, () => {
              onClose();
              void deleteTick(zs, layer);
            })}
          {edit === "Template" &&
            template.length > 0 &&
            row("Delete Custom Template", `Custom Template: "${template}"`, () => {
              onClose();
              void deleteTick(zs, layer);
            })}
          {edit === "Custom" && (
            <>
              {row("Edit Custom G-code", `Custom G-code: "${marker.tick.extra}"`, () => onCustom(marker.tick.extra))}
              {row("Delete Custom G-code", `Custom G-code: "${marker.tick.extra}"`, () => {
                onClose();
                void deleteTick(zs, layer);
              })}
            </>
          )}
          {edit === "ToolChange" && names.length > 1 && (
            <>
              {changeFilament(true)}
              {row("Delete Filament Change", "Change Filament", () => {
                onClose();
                void deleteTick(zs, layer);
              })}
            </>
          )}
        </>
      ) : (
        <>
          {row(
            "Add Pause",
            "Insert a pause command at the beginning of this layer.",
            () => add("PausePrint"),
            sequential || slicing,
          )}
          {row(
            "Add Custom G-code",
            "Insert custom G-code at the beginning of this layer.",
            () => onCustom(""),
            sequential || slicing,
          )}
          {template.length > 0 &&
            row(
              "Add Custom Template",
              "Insert template custom G-code at the beginning of this layer.",
              () => add("Template", templateColour),
              sequential || slicing,
            )}
          {row("Jump to layer", "Jump to layer", onJump)}
          {names.length > 1 && changeFilament(false)}
        </>
      )}
    </div>
  );
}

/** Kept for the add-menu path's explicit custom commit when the dialog belongs to the slider. */
export async function commitCustomGcode(zs: Float32Array, layer: number, text: string) {
  await addCustomGcode(zs, layer, text);
}
