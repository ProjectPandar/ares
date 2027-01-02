import { type RefObject, useCallback, useEffect, useRef, useState } from "react";
import { createPortal } from "react-dom";
import { type LayerHeightBrushStamp, type LayerHeightReset, openLayerHeightBrush } from "../state/layerHeight";
import { useApp } from "../state/store";
import { decodeLayerHeightTexture, drawThicknessStrip } from "./layerHeightTexture";

type Draft = NonNullable<Awaited<ReturnType<typeof openLayerHeightBrush>>>;
type Stroke = {
  pointer: number;
  action: LayerHeightBrushStamp["action"];
  z: number;
  failed: boolean;
};
type BarPosition = { left: number; top: number; height: number };

function brushZ(clientY: number, bounds: DOMRect, top: number) {
  return Math.fround(Math.fround(Math.fround(top) * Math.fround(bounds.bottom - clientY - 1)) / bounds.height);
}

function thicknessAt(profile: Draft["profile"], z: number) {
  for (let end = profile.length - 2; end >= 2; end -= 2) {
    const from = Math.fround(profile[end - 2]);
    const to = Math.fround(profile[end]);
    if (from <= z && z <= to) {
      if (from === to) return Math.fround(profile[end + 1]);
      const fraction = Math.fround(Math.fround(z - from) / Math.fround(to - from));
      return Math.fround(Math.fround(1 - fraction) * profile[end - 1] + fraction * profile[end + 1]);
    }
  }
  return 0;
}

function brushAction(shift: boolean, right: boolean): Stroke["action"] {
  if (shift) return right ? "smooth" : "reduce";
  return right ? "increase" : "decrease";
}

function placeBar(): BarPosition | null {
  const canvas = [...document.querySelectorAll<HTMLElement>(".viewport-canvas")].find(
    (node) => node.getBoundingClientRect().width > 0,
  );
  if (!canvas) return null;
  const rect = canvas.getBoundingClientRect();
  return { left: rect.right - 70, top: rect.top, height: rect.height };
}

export function LayerHeightBrush({
  revision,
  disabled,
  onResetChange,
  width,
}: {
  revision: number;
  width: RefObject<number>;
  disabled: boolean;
  onResetChange: (reset: LayerHeightReset | undefined) => void;
}) {
  const bar = useRef<HTMLDivElement>(null);
  const strip = useRef<HTMLCanvasElement>(null);
  const [position, setPosition] = useState<BarPosition | null>(() => placeBar());
  const [texture, setTexture] = useState<ReturnType<typeof decodeLayerHeightTexture>>();
  const active = useRef<Stroke>(null);
  const timer = useRef<ReturnType<typeof setTimeout>>(undefined);
  const [band, setBand] = useState(width.current);
  const [hoverZ, setHoverZ] = useState<number>();
  const [pointer, setPointer] = useState<{ x: number; y: number }>();
  const [error, setError] = useState<string>();
  const [view, setView] = useState<{ draft: Draft; revision: number }>();
  const plot = view?.revision === revision ? view.draft : undefined;
  const [profile, setProfile] = useState<Draft["profile"]>();
  const [finishing, setFinishing] = useState(false);
  const draft = useRef<Draft>(null);
  const requests = useRef(Promise.resolve());

  useEffect(() => {
    const place = () => setPosition(placeBar());
    place();
    window.addEventListener("resize", place);
    const observer = new ResizeObserver(place);
    for (const canvas of document.querySelectorAll<HTMLElement>(".viewport-canvas")) observer.observe(canvas);
    return () => {
      window.removeEventListener("resize", place);
      observer.disconnect();
    };
  }, []);

  const enqueue = useCallback((run: () => Promise<void>) => {
    requests.current = requests.current.then(run).catch((failure: unknown) => setError(String(failure)));
  }, []);

  useEffect(() => {
    let generation = 0;
    const cancel = () => {
      generation += 1;
      clearTimeout(timer.current);
      active.current = null;
      const previous = draft.current;
      draft.current = null;
      useApp.setState({ layerHeightOverlay: undefined });
      if (previous) enqueue(() => previous.discard());
    };
    const load = () => {
      cancel();
      const id = generation;
      enqueue(async () => {
        if (id !== generation) return;
        setView(undefined);
        setProfile(undefined);
        setTexture(undefined);
        setHoverZ(undefined);
        setPointer(undefined);
        setError(undefined);
        const opened = await openLayerHeightBrush();
        if (!opened) return;
        if (id !== generation) {
          await opened.discard();
          return;
        }
        draft.current = opened;
        const pixels = decodeLayerHeightTexture(await opened.texture());
        if (id !== generation) return;
        setView({ draft: opened, revision });
        setProfile(opened.profile);
        setTexture(pixels);
      });
    };
    const unsubscribe = useApp.subscribe((current, previous) => {
      if (
        current.scene !== previous.scene ||
        current.selectedObject !== previous.selectedObject ||
        current.plater !== previous.plater ||
        current.presetSelection !== previous.presetSelection ||
        current.overrides !== previous.overrides ||
        current.processDraft !== previous.processDraft
      ) {
        load();
      }
    });
    load();
    return () => {
      unsubscribe();
      cancel();
    };
  }, [enqueue, revision]);

  useEffect(() => {
    const element = bar.current;
    if (!element || !plot || disabled || finishing) return;
    const wheel = (event: WheelEvent) => {
      const unit =
        event.deltaMode === WheelEvent.DOM_DELTA_PIXEL ? 100 : event.deltaMode === WheelEvent.DOM_DELTA_LINE ? 3 : 1;
      const rotation = Math.fround(-event.deltaY);
      if (event.ctrlKey || !Number.isFinite(rotation) || rotation === 0) return;
      event.preventDefault();
      const scaled = Math.fround(Math.fround(0.1) * rotation);
      const change = Math.fround(1 + Math.fround(scaled / unit));
      width.current = Math.max(1.5, Math.min(10, Math.fround(width.current * change)));
      setBand(width.current);
    };
    element.addEventListener("wheel", wheel, { passive: false });
    return () => element.removeEventListener("wheel", wheel);
  }, [disabled, finishing, plot, width]);

  useEffect(() => {
    const reset = plot?.reset;
    onResetChange(
      reset && !finishing
        ? {
            async run() {
              if (plot === draft.current && !active.current) await reset();
            },
          }
        : undefined,
    );
  }, [plot, finishing, onResetChange]);

  useEffect(() => {
    if (plot && strip.current && texture) drawThicknessStrip(strip.current, texture);
  }, [texture, plot]);

  useEffect(() => {
    if (plot && plot === draft.current && texture) {
      useApp.setState({ layerHeightOverlay: { object: plot.object, texture, top: plot.top, hoverZ, band } });
    }
  }, [plot, texture, hoverZ, band]);

  const stamp = (stroke: Stroke) => {
    const current = draft.current;
    const edit: LayerHeightBrushStamp = {
      op: "brushStamp",
      action: stroke.action,
      z: stroke.z,
      bandWidth: width.current,
    };
    enqueue(async () => {
      if (!current || current !== draft.current || stroke.failed) return;
      try {
        const latest = await current.stamp(edit);
        if (current !== draft.current) return;
        const pixels = decodeLayerHeightTexture(await current.texture());
        if (current !== draft.current) return;
        setProfile(latest);
        setTexture(pixels);
      } catch (failure) {
        stroke.failed = true;
        throw failure;
      }
    });
  };

  const apply = (stroke: Stroke) => {
    clearTimeout(timer.current);
    stamp(stroke);
    timer.current = setTimeout(() => {
      if (active.current === stroke && !stroke.failed) apply(stroke);
    }, 100);
  };

  const finish = (pointerId: number, accept: boolean) => {
    const stroke = active.current;
    const current = draft.current;
    if (!stroke || pointerId !== stroke.pointer || !current) return;
    clearTimeout(timer.current);
    active.current = null;
    setFinishing(true);
    enqueue(async () => {
      try {
        if (current !== draft.current) return;
        if (accept && !stroke.failed) await current.accept();
        else await current.discard();
        if (current !== draft.current) return;
        const opened = await openLayerHeightBrush();
        if (!opened) return;
        if (current !== draft.current) {
          await opened.discard();
          return;
        }
        draft.current = opened;
        const pixels = decodeLayerHeightTexture(await opened.texture());
        if (opened !== draft.current) return;
        setView({ draft: opened, revision });
        setProfile(opened.profile);
        setTexture(pixels);
      } finally {
        setFinishing(false);
      }
    });
  };

  const points = [];
  if (plot && profile) {
    for (let i = 0; i < profile.length; i += 2) {
      points.push(`${(100 * profile[i + 1]) / (1.12 * plot.maximum)},${100 * (1 - profile[i] / plot.top)}`);
    }
  }
  const bandStart = plot && hoverZ !== undefined ? Math.max(0, 100 * (1 - (hoverZ + band / 2) / plot.top)) : 0;
  const bandEnd = plot && hoverZ !== undefined ? Math.min(100, 100 * (1 - (hoverZ - band / 2) / plot.top)) : 0;
  const thickness = plot && profile && hoverZ !== undefined ? thicknessAt(profile, hoverZ) : 0;
  const tooltip =
    hoverZ !== undefined && pointer && thickness > 0 ? (
      <div className="layer-height-tooltip" role="tooltip" style={{ left: pointer.x + 12, top: pointer.y - 12 }}>
        {thickness.toFixed(3)}
      </div>
    ) : null;
  const content = (
    <>
      <div
        ref={bar}
        className="layer-height-bar"
        role="group"
        aria-label="Layer height brush"
        aria-busy={!plot || finishing}
        data-band-width={band.toFixed(1)}
        style={position ? { left: position.left, top: position.top, width: 70, height: position.height } : undefined}
        onContextMenu={(event) => event.preventDefault()}
        onPointerDown={(event) => {
          if (disabled || finishing || !plot || active.current || (event.button !== 0 && event.button !== 2)) return;
          event.preventDefault();
          event.currentTarget.setPointerCapture(event.pointerId);
          setError(undefined);
          setPointer({ x: event.clientX, y: event.clientY });
          const z = brushZ(event.clientY, event.currentTarget.getBoundingClientRect(), plot.top);
          const stroke = {
            pointer: event.pointerId,
            z,
            action: brushAction(event.shiftKey, event.button === 2),
            failed: false,
          };
          active.current = stroke;
          setHoverZ(z);
          apply(stroke);
        }}
        onPointerMove={(event) => {
          if (!plot) return;
          const bounds = event.currentTarget.getBoundingClientRect();
          const { clientX, clientY } = event;
          const z = brushZ(clientY, bounds, plot.top);
          const inside =
            bounds.left <= clientX && clientX <= bounds.right && bounds.top <= clientY && clientY <= bounds.bottom;
          setHoverZ(inside ? z : undefined);
          setPointer({ x: clientX, y: clientY });
          const stroke = active.current;
          if (stroke?.pointer !== event.pointerId) return;
          stroke.z = z;
          stroke.action = brushAction(event.shiftKey, (event.buttons & 2) !== 0);
          apply(stroke);
        }}
        onPointerUp={(event) => finish(event.pointerId, true)}
        onPointerCancel={(event) => finish(event.pointerId, false)}
        onLostPointerCapture={(event) => finish(event.pointerId, false)}
        onPointerLeave={() => {
          setHoverZ(undefined);
          setPointer(undefined);
        }}
      >
        {plot && texture && (
          <canvas ref={strip} role="img" aria-label="Layer thickness texture" width={1} height={256} />
        )}
        {plot && points.length > 0 && (
          <svg viewBox="0 0 100 100" preserveAspectRatio="none" aria-hidden="true">
            {bandEnd > bandStart && (
              <rect y={bandStart} width={100} height={bandEnd - bandStart} className="brush-band" />
            )}
            <line
              x1={(100 * plot.nominal) / (1.12 * plot.maximum)}
              x2={(100 * plot.nominal) / (1.12 * plot.maximum)}
              y1={0}
              y2={100}
            />
            <polyline points={points.join(" ")} />
          </svg>
        )}
        {error && <span role="alert">{error}</span>}
      </div>
      {tooltip && createPortal(tooltip, document.body)}
    </>
  );
  return createPortal(content, document.body);
}
