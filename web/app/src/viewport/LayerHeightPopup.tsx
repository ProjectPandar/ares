import { type Dispatch, type RefObject, type SetStateAction, useId, useLayoutEffect, useRef, useState } from "react";
import { type LayerHeightReset, editLayerHeightProfile } from "../state/layerHeight";
import { ShortcutHelp, type Shortcut } from "./ShortcutHelp";
import { LayerHeightBrush } from "./LayerHeightBrush";
import "../styles/layerHeight.css";

type LayerHeightSettings = { quality: number; radius: number; keepMin: boolean };
export type LayerHeightControls = [LayerHeightSettings, Dispatch<SetStateAction<LayerHeightSettings>>];
const MIN_RADIUS = 1;
const MAX_RADIUS = 10;
const SHORTCUTS: readonly Shortcut[] = [
  ["Left mouse button", "Add detail"],
  ["Right mouse button", "Remove detail"],
  ["Shift + Left mouse button", "Reset to base"],
  ["Shift + Right mouse button", "Smoothing"],
  ["Mouse wheel", "Increase/decrease edit area"],
];

function focusSliderInput(input: HTMLInputElement | null) {
  input?.focus();
  input?.select();
}

export function LayerHeightPopup({
  onClose,
  brushWidth,
  controls,
}: {
  onClose: () => void;
  brushWidth: RefObject<number>;
  controls: LayerHeightControls;
}) {
  const [{ quality, radius, keepMin }, setControls] = controls;
  const qualitySliderId = useId();
  const [qualityText, setQualityText] = useState<string>();
  const commitQuality = (value: number) => {
    if (Number.isFinite(value)) {
      setControls((current) => ({ ...current, quality: Math.min(1, Math.max(0, value)) }));
    }
  };
  const sliderId = useId();
  const [radiusText, setRadiusText] = useState<string>();
  const [editingSlider, setEditingSlider] = useState(false);
  const commitRadius = (value: number) => {
    if (Number.isFinite(value)) {
      setControls((current) => ({ ...current, radius: Math.max(MIN_RADIUS, Math.min(MAX_RADIUS, Math.trunc(value))) }));
    }
  };
  const [busy, setBusy] = useState(false);
  const [revision, setRevision] = useState(0);
  const [error, setError] = useState<string>();
  const [reset, setReset] = useState<LayerHeightReset>();
  const panel = useRef<HTMLElement>(null);
  const [position, setPosition] = useState<{ left: number; top: number }>();
  const apply = async (run: () => Promise<void>) => {
    setBusy(true);
    setError(undefined);
    try {
      await run();
      setReset(undefined);
      setRevision((value) => value + 1);
    } catch (failure) {
      setError(String(failure));
    } finally {
      setBusy(false);
    }
  };

  useLayoutEffect(() => {
    const place = () => {
      const element = panel.current;
      const canvas = [...document.querySelectorAll<HTMLElement>(".viewport-canvas")].find(
        (node) => node.getBoundingClientRect().width > 0,
      );
      const icon = document.querySelector<HTMLElement>('button[aria-label="Variable layer height"]');
      if (!element || !canvas) return;
      const canvasRect = canvas.getBoundingClientRect();
      const iconRect = icon?.getBoundingClientRect();
      const width = element.getBoundingClientRect().width;
      const wanted = (iconRect?.left ?? canvasRect.left + 16) - canvasRect.left;
      const left = Math.max(0, Math.min(wanted, canvasRect.width - width));
      setPosition({ left: canvasRect.left + left, top: canvasRect.top + 44 });
    };
    place();
    window.addEventListener("resize", place);
    const observer = new ResizeObserver(place);
    const canvas = [...document.querySelectorAll<HTMLElement>(".viewport-canvas")].find(
      (node) => node.getBoundingClientRect().width > 0,
    );
    if (canvas) observer.observe(canvas);
    return () => {
      window.removeEventListener("resize", place);
      observer.disconnect();
    };
  }, []);

  return (
    <section
      ref={panel}
      className="popup layer-height-panel"
      role="dialog"
      aria-label="Variable layer height"
      style={position ? { left: position.left, top: position.top } : undefined}
    >
      <div className="dialog-body">
        <div className="layer-height-row">
          <button
            className="button layer-height-action"
            type="button"
            disabled={busy}
            onClick={() => void apply(() => editLayerHeightProfile({ op: "adaptive", quality }))}
          >
            Adaptive
          </button>
          <label className="layer-height-label" htmlFor={qualitySliderId}>
            Quality / Speed
          </label>
          <input
            id={qualitySliderId}
            className="layer-height-slider"
            type="range"
            aria-label="Quality / Speed"
            min={0}
            max={1}
            step={0.01}
            value={quality}
            disabled={busy}
            onChange={(event) => commitQuality(event.currentTarget.valueAsNumber)}
          />
          <input
            className="layer-height-number"
            type="number"
            aria-label="Quality / Speed value"
            min={0}
            max={1}
            step={0.01}
            value={qualityText ?? quality.toFixed(2)}
            disabled={busy}
            onChange={(event) => setQualityText(event.currentTarget.value)}
            onBlur={(event) => {
              commitQuality(event.currentTarget.valueAsNumber);
              setQualityText(undefined);
            }}
            onKeyDown={(event) => {
              if (event.key === "Enter") event.currentTarget.blur();
            }}
          />
        </div>
        <div className="layer-height-row">
          <button
            className="button layer-height-action"
            type="button"
            disabled={busy}
            onClick={() => void apply(() => editLayerHeightProfile({ op: "smooth", radius, keepMin }))}
          >
            Smooth
          </button>
          <label className="layer-height-label" htmlFor={sliderId}>
            Radius
          </label>
          {editingSlider ? (
            <input
              id={sliderId}
              className="layer-height-slider"
              type="number"
              aria-label="Radius"
              min={MIN_RADIUS}
              max={MAX_RADIUS}
              step={1}
              defaultValue={radius}
              ref={focusSliderInput}
              onBlur={(event) => {
                commitRadius(event.currentTarget.valueAsNumber);
                setEditingSlider(false);
              }}
              onKeyDown={(event) => {
                if (event.key === "Enter") event.currentTarget.blur();
              }}
            />
          ) : (
            <input
              id={sliderId}
              className="layer-height-slider"
              type="range"
              aria-label="Radius"
              min={MIN_RADIUS}
              max={MAX_RADIUS}
              step={1}
              value={radius}
              disabled={busy}
              onChange={(event) => commitRadius(event.currentTarget.valueAsNumber)}
              onPointerDown={(event) => {
                if (event.button === 0 && event.ctrlKey) {
                  event.preventDefault();
                  setEditingSlider(true);
                }
              }}
            />
          )}
          <input
            className="layer-height-number"
            type="number"
            aria-label="Radius value"
            min={MIN_RADIUS}
            max={MAX_RADIUS}
            step={1}
            value={radiusText ?? radius}
            disabled={busy}
            onChange={(event) => setRadiusText(event.currentTarget.value)}
            onBlur={() => setRadiusText(undefined)}
            onKeyDown={(event) => {
              if (event.key === "Enter") event.currentTarget.blur();
            }}
          />
        </div>
        <label className="check layer-height-keep">
          <input
            type="checkbox"
            checked={keepMin}
            disabled={busy}
            onChange={(event) => {
              const checked = event.currentTarget.checked;
              setControls((current) => ({ ...current, keepMin: checked }));
            }}
          />
          <span>Keep min</span>
        </label>
        <div className="layer-height-footer">
          <ShortcutHelp shortcuts={SHORTCUTS} />
          <button
            className="button layer-height-reset"
            type="button"
            disabled={busy || !reset}
            onClick={() => reset && void apply(reset.run)}
          >
            Reset
          </button>
          <button className="button primary layer-height-done" type="button" disabled={busy} onClick={onClose}>
            Done
          </button>
        </div>
        {error && <span role="alert">{error}</span>}
      </div>
      <LayerHeightBrush revision={revision} disabled={busy} onResetChange={setReset} width={brushWidth} />
    </section>
  );
}
