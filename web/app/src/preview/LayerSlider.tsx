import {
  type KeyboardEvent as ReactKeyboardEvent,
  type MouseEvent,
  type PointerEvent,
  useEffect,
  useMemo,
  useRef,
  useState,
} from "react";
import { moveLayerThumb, setPreview, stepLayers } from "../state/actions";
import { slotColours } from "../state/filamentColours";
import { addCustomGcode, deleteTick, loadPlateTicks } from "../state/layerTicks";
import { type PreviewView, type Thumb, useApp } from "../state/store";
import { layerTimeLabel, layerTimeTable, tickMarkers, tickTooltip } from "./layerTicks";
import { LayerTickMenu } from "./LayerTickMenu";
import { LayerTickDialogs, type LayerTickDialog } from "./LayerTickDialogs";

const STEP_KEYS: Record<string, (value: number, last: number) => number> = {
  ArrowUp: (value) => value + 1,
  ArrowRight: (value) => value + 1,
  ArrowDown: (value) => value - 1,
  ArrowLeft: (value) => value - 1,
  PageUp: (value) => value + 10,
  PageDown: (value) => value - 10,
  Home: () => 0,
  End: (_, last) => last,
};

/**
 * Vertical layer range slider (OrcaSlicer `IMSlider` in the preview): the
 * upper thumb picks the top visible layer, the lower one the bottom layer; in
 * one layer mode a single thumb picks the only visible layer. The current
 * plate's custom G-codes are its ticks, with the menu and delete icon of
 * `draw_ticks` (IMSlider.cpp:728-827).
 */
export function LayerSlider({
  zs,
  layerTimes,
  totalTime,
  view,
}: {
  zs: Float32Array;
  layerTimes: Float32Array;
  totalTime: number;
  view: PreviewView;
}) {
  const root = useRef<HTMLDivElement>(null);
  const track = useRef<HTMLDivElement>(null);
  const dragging = useRef<Thumb | null>(null);
  const [menu, setMenu] = useState<[number, number] | null>(null);
  const [dialog, setDialog] = useState<LayerTickDialog | null>(null);
  const [dialogLayer, setDialogLayer] = useState(0);
  const [hoverLayer, setHoverLayer] = useState<number | null>(null);
  const [hoverTick, setHoverTick] = useState<number | null>(null);
  const [pointer, setPointer] = useState<{ x: number; y: number } | null>(null);
  const plater = useApp((state) => state.plater);
  const scene = useApp((state) => state.scene);
  const currentPlate = useApp((state) => state.currentPlate);
  const processDraft = useApp((state) => state.processDraft);
  const overrides = useApp((state) => state.overrides);
  const ticks = useApp((state) => state.plateTicks?.ticks);
  const pauseGcode = useApp((state) => state.plateTicks?.machinePauseGcode ?? "");
  const templateGcode = useApp((state) => state.plateTicks?.templateCustomGcode ?? "");
  const onlyExtruder = useApp((state) => state.plateTicks?.onlyExtruder ?? -1);
  const selection = useApp((state) => state.presetSelection);
  const { layers: value, oneLayer } = view;
  const last = zs.length - 1;
  const fraction = (layer: number) => (last === 0 ? 0 : layer / last);
  const thumbs: Thumb[] = oneLayer ? [1] : [1, 0];
  // The selected thumb owns the menu and the delete icon (`GetSelection`, IMSlider.cpp:1501-1505).
  const selected: Thumb = oneLayer ? 1 : view.selection;
  const markers = useMemo(() => tickMarkers(ticks ?? [], zs), [ticks, zs]);
  const times = useMemo(
    () => layerTimeTable(layerTimes, zs, totalTime, onlyExtruder >= 0),
    [layerTimes, zs, totalTime, onlyExtruder],
  );
  const swatches = slotColours(selection, scene?.settings ?? null, scene?.filamentSlots);
  const toolChanges = markers.filter((marker) => marker.tick.type === "ToolChange");
  const markerAt = markers.find((marker) => marker.layer === value[selected]);
  const hover = hoverLayer !== null && hoverLayer <= last ? hoverLayer : null;
  const hoverMarker = hoverTick === null ? null : (markers.find((marker) => marker.layer === hoverTick) ?? null);
  const hoverTickTooltip = hoverMarker
    ? tickTooltip(
        hoverMarker,
        pauseGcode,
        templateGcode,
        hoverMarker.layer > 0 ? layerTimeLabel(hoverMarker.layer - 1, times, zs) : "",
      )
    : "";
  const hoverTooltip = hoverMarker ? hoverTickTooltip : hover !== null ? layerTimeLabel(hover, times, zs) : "";

  // The plate's ticks, read for the slider as `SetTicksValues` is given them; a
  // scene change can change the plate's filaments, and with them the mode.
  useEffect(() => {
    if (plater && scene) void loadPlateTicks(currentPlate, { presetSelection: selection, processDraft, overrides });
  }, [plater, scene, currentPlate, selection, processDraft, overrides]);

  // IMSlider::on_mouse_wheel: one layer per notch, x5 with Shift or Ctrl/Cmd.
  // Non-passive so Ctrl+wheel does not zoom the page.
  useEffect(() => {
    const onWheel = (event: WheelEvent) => {
      const notch = -Math.sign(event.deltaY || event.deltaX);
      if (!notch) return;
      event.preventDefault();
      stepLayers(notch * (event.shiftKey || event.ctrlKey || event.metaKey ? 5 : 1), true);
    };
    const element = root.current!;
    element.addEventListener("wheel", onWheel, { passive: false });
    return () => element.removeEventListener("wheel", onWheel);
  }, []);

  // Native dialogs return focus to the previously focused element, which the closing menu already removed.
  useEffect(() => {
    if (!dialog) return;
    const element = root.current;
    return () => {
      if (!element?.isConnected) return;
      const label = selected === 1 ? "Top layer" : "Bottom layer";
      element.querySelector<HTMLElement>(`[role="slider"][aria-label="${label}"]`)?.focus();
    };
  }, [dialog, selected]);

  // GLCanvas3D Shift+G opens Jump to layer (Shortcuts.cpp:124,207, GLCanvas3D.cpp:4291-4296).
  useEffect(() => {
    const onKey = (event: KeyboardEvent) => {
      if (!event.shiftKey || event.key.toLowerCase() !== "g") return;
      const target = event.target as HTMLElement | null;
      if (target && (target.isContentEditable || ["INPUT", "TEXTAREA", "SELECT"].includes(target.tagName))) return;
      event.preventDefault();
      setMenu(null);
      setDialogLayer(value[selected]);
      setDialog({ kind: "jump" });
    };
    document.addEventListener("keydown", onKey);
    return () => document.removeEventListener("keydown", onKey);
  }, [selected, value]);

  const layerAt = (clientY: number) => {
    const rect = track.current!.getBoundingClientRect();
    return ((rect.bottom - clientY) / rect.height) * last;
  };
  // get_tick_near_point (IMSlider.cpp:875-889): nearest slider value to the pointer.
  const hoverAt = (clientY: number) => {
    const rect = track.current!.getBoundingClientRect();
    const ratio = Math.min(1, Math.max(0, (rect.bottom - clientY) / rect.height));
    return Math.trunc(Math.fround(Math.fround(last * ratio) + 0.5));
  };
  // `draw_ticks`'s tick hover box (`IMSlider.cpp:759-775`) and `slider_hovered` excluding it
  // (`:1047`): a pointer in the tick box shows the tick, not the grey mouse-position tick.
  const tickAt = (clientX: number, clientY: number) => {
    const rect = track.current!.getBoundingClientRect();
    const center = rect.left + rect.width / 2;
    let hit: (typeof markers)[number] | null = null;
    for (const marker of markers) {
      if (
        Math.abs(clientX - center) <= 26 &&
        Math.abs(clientY - (rect.bottom - fraction(marker.layer) * rect.height)) <= 8
      )
        hit = marker;
    }
    return hit;
  };
  const updateHover = (clientX: number, clientY: number) => {
    const marker = tickAt(clientX, clientY);
    if (marker) {
      setHoverTick(marker.layer);
      setHoverLayer(null);
    } else {
      setHoverTick(null);
      setHoverLayer(hoverAt(clientY));
    }
    setPointer({ x: clientX, y: clientY });
  };
  const onPointerDown = (event: PointerEvent<HTMLDivElement>) => {
    // Only the left button drags; the right one opens the menu of the selected thumb.
    if (event.button !== 0) return;
    const layer = layerAt(event.clientY);
    const thumb: Thumb = oneLayer || Math.abs(layer - value[1]) <= Math.abs(layer - value[0]) ? 1 : 0;
    dragging.current = thumb;
    setHoverLayer(null);
    setHoverTick(null);
    setPointer(null);
    event.currentTarget.setPointerCapture(event.pointerId);
    moveLayerThumb(thumb, layer);
  };
  const onPointerMove = (event: PointerEvent<HTMLDivElement>) => {
    if (dragging.current !== null) moveLayerThumb(dragging.current, layerAt(event.clientY));
    else updateHover(event.clientX, event.clientY);
  };
  const onPointerUp = (event: PointerEvent<HTMLDivElement>) => {
    if (dragging.current === null) return;
    dragging.current = null;
    updateHover(event.clientX, event.clientY);
  };
  const onKeyDown = (thumb: Thumb) => (event: ReactKeyboardEvent) => {
    const step = STEP_KEYS[event.key];
    if (!step) return;
    event.preventDefault();
    moveLayerThumb(thumb, step(value[thumb], last));
  };
  /**
   * A right click or the context-menu key on a thumb opens its layer's menu
   * (`:1155-1158`, `:1222-1225`), for the ticks of that moment: the plate's set
   * is read first where the slider has not been given it yet.
   */
  const onContextMenu = (thumb: Thumb) => (event: MouseEvent<HTMLDivElement>) => {
    event.preventDefault();
    if (thumb !== selected) setPreview({ selection: thumb });
    const at: [number, number] = [event.clientX, event.clientY];
    if (useApp.getState().plateTicks) setMenu(at);
    else void loadPlateTicks(currentPlate).then(() => useApp.getState().plateTicks && setMenu(at));
  };

  return (
    <div className="layer-slider" data-testid="layer-slider" ref={root}>
      <div className="layer-slider-label top">
        <span>{value[1] + 1}</span>
        <span className="layer-slider-z">{zs[value[1]].toFixed(2)}</span>
      </div>
      <div
        className="layer-slider-track"
        ref={track}
        onPointerDown={onPointerDown}
        onPointerMove={onPointerMove}
        onPointerUp={onPointerUp}
        onPointerLeave={() => {
          setHoverLayer(null);
          setHoverTick(null);
          setPointer(null);
        }}
      >
        {toolChanges.length > 0 && (
          <div
            className="layer-slider-band"
            data-testid="layer-slider-band"
            style={{ background: swatches[Math.max(0, onlyExtruder - 1)]?.primary ?? "transparent" }}
          >
            {toolChanges.map((marker) => (
              <div
                key={marker.layer}
                className="layer-slider-band-segment"
                style={{
                  bottom: `${fraction(marker.layer) * 100}%`,
                  background: swatches[marker.tick.extruder - 1]?.primary ?? "transparent",
                }}
              />
            ))}
          </div>
        )}
        <div
          className="layer-slider-fill"
          style={{ bottom: `${fraction(value[0]) * 100}%`, top: `${(1 - fraction(value[1])) * 100}%` }}
        />
        {markers.map((marker) => {
          const { layer, label } = marker;
          const previous = layer > 0 ? layerTimeLabel(layer - 1, times, zs) : "";
          const tooltip = tickTooltip(marker, pauseGcode, templateGcode, previous);
          return (
            <div
              key={layer}
              className="layer-slider-tick"
              role="img"
              aria-label={`${label} at layer ${layer + 1}`}
              data-tick-type={marker.tick.type}
              title={tooltip || undefined}
              style={{ bottom: `${fraction(layer) * 100}%` }}
            >
              <span className="layer-slider-tick-label" aria-hidden="true">
                {label === "Unknown" ? "" : label}
              </span>
              {(marker.tick.type === "PausePrint" ||
                marker.tick.type === "Custom" ||
                marker.tick.type === "Template") && (
                <span className="layer-slider-tick-icon" aria-hidden="true">
                  {marker.tick.type === "PausePrint" ? "⏸" : "✎"}
                </span>
              )}
              <span className="layer-slider-tick-line" aria-hidden="true" />
            </div>
          );
        })}
        {markerAt && (
          <button
            type="button"
            className="layer-slider-delete"
            aria-label="Delete tick"
            title="Delete tick"
            style={{ bottom: `${fraction(markerAt.layer) * 100}%` }}
            onPointerDown={(event) => event.stopPropagation()}
            onClick={() => void deleteTick(zs, markerAt.layer)}
          >
            <span aria-hidden="true">✕</span>
          </button>
        )}
        {thumbs.map((thumb) => (
          <div
            key={thumb}
            className="layer-slider-thumb"
            role="slider"
            tabIndex={0}
            aria-label={thumb === 1 ? "Top layer" : "Bottom layer"}
            aria-orientation="vertical"
            aria-valuemin={1}
            aria-valuemax={last + 1}
            aria-valuenow={value[thumb] + 1}
            aria-valuetext={`Layer ${value[thumb] + 1}, ${zs[value[thumb]].toFixed(2)} mm`}
            style={{ bottom: `${fraction(value[thumb]) * 100}%` }}
            onFocus={() => setPreview({ selection: thumb })}
            onKeyDown={onKeyDown(thumb)}
            onContextMenu={onContextMenu(thumb)}
          />
        ))}
        {hoverMarker && (
          <div
            className="layer-slider-tick-hover"
            aria-hidden="true"
            style={{ bottom: `${fraction(hoverMarker.layer) * 100}%` }}
          >
            <span className="left" />
            <span className="right" />
          </div>
        )}
        {hover !== null && (
          <div
            className="layer-slider-hover-tick"
            data-testid="layer-slider-hover-tick"
            title={layerTimeLabel(hover, times, zs) || undefined}
            style={{ bottom: `${fraction(hover) * 100}%` }}
          >
            <span className="layer-slider-hover-line left" aria-hidden="true" />
            <span className="layer-slider-hover-line right" aria-hidden="true" />
          </div>
        )}
        {hoverTooltip && pointer && (
          <div className="layer-slider-tooltip" role="tooltip" style={{ left: pointer.x + 12, top: pointer.y + 16 }}>
            {hoverTooltip}
          </div>
        )}
      </div>
      {!oneLayer && (
        <div className="layer-slider-label bottom">
          <span>{value[0] + 1}</span>
          <span className="layer-slider-z">{zs[value[0]].toFixed(2)}</span>
        </div>
      )}
      {menu && (
        <LayerTickMenu
          zs={zs}
          layer={value[selected]}
          marker={markerAt}
          position={menu}
          onClose={() => setMenu(null)}
          onCustom={(text) => {
            setDialogLayer(value[selected]);
            setMenu(null);
            setDialog({ kind: "custom", text });
          }}
          onJump={() => {
            setDialogLayer(value[selected]);
            setMenu(null);
            setDialog({ kind: "jump" });
          }}
        />
      )}
      {dialog && (
        <LayerTickDialogs
          key={dialog.kind}
          zs={zs}
          dialog={dialog}
          onCustom={(text) => void addCustomGcode(zs, dialogLayer, text)}
          onJump={(layer) => moveLayerThumb(selected, layer)}
          onClose={() => setDialog(null)}
        />
      )}
    </div>
  );
}
