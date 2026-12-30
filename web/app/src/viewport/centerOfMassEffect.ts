import type { CenterOfMass, CenterOfMassMarkers, Toolpaths } from "@ares-slicer/wasm";
import { useEffect, useRef, useState } from "react";
import { centerOfMassDensities } from "../state/centerOfMass";
import { useApp } from "../state/store";
import type { CenterOfMassMarker, CenterOfMassSum, CenterOfMassView } from "./centerOfMass";
import type { Viewport } from "./Viewport";

const SUM_STRIDE = 11;
const HEADER_STRIDE = 5;
const NONE = 0xffffffff;

function sumAt(values: ArrayLike<number>, offset: number): CenterOfMassSum {
  const start = offset * SUM_STRIDE;
  return {
    mass: values[start],
    volume: values[start + 1],
    moment: [values[start + 2], values[start + 3], values[start + 4]],
    second: [values[start + 5], values[start + 6], values[start + 7]],
    cross: [values[start + 8], values[start + 9], values[start + 10]],
  };
}

function optional(value: number): number | null {
  return value === NONE ? null : value;
}

function preparedView(markers: CenterOfMassMarkers): CenterOfMassView {
  const { count, headers, boxes, boxFlags, sums, names } = markers;
  const viewMarkers: CenterOfMassMarker[] = [];
  for (let index = 0; index < count; index++) {
    const h = index * HEADER_STRIDE;
    const b = index * 6;
    viewMarkers.push({
      set: 0,
      kind: headers[h],
      assembly: headers[h + 1] !== 0,
      object: optional(headers[h + 2]),
      instance: optional(headers[h + 3]),
      plate: optional(headers[h + 4]),
      name: names[index] ?? "",
      sum: sumAt(sums, index),
      box: {
        min: [boxes[b], boxes[b + 1], boxes[b + 2]],
        max: [boxes[b + 3], boxes[b + 4], boxes[b + 5]],
        defined: boxFlags[index] !== 0,
      },
    });
  }
  return { preview: false, printing: false, topLayer: 0, markers: viewMarkers };
}

/** Preview markers from the retained slice result (`GLCanvas3D.cpp:1177-1189`). */
export function previewView(centerOfMass: CenterOfMass, layerCount: number, topLayer: number): CenterOfMassView {
  const top = Math.max(0, Math.min(topLayer, Math.max(layerCount - 1, 0)));
  const printing = top + 1 < layerCount;
  const { count, headers, boxes, boxFlags, sums, names } = centerOfMass;
  const markers: CenterOfMassMarker[] = [];
  let layersBefore = 0;
  for (let record = 0; record < count; record++) {
    const h = record * 4;
    const kind = headers[h];
    const assembly = headers[h + 1] !== 0;
    const layers = headers[h + 3];
    const b = record * 12;
    const box = {
      min: [boxes[b], boxes[b + 1], boxes[b + 2]] as [number, number, number],
      max: [boxes[b + 3], boxes[b + 4], boxes[b + 5]] as [number, number, number],
      defined: boxFlags[record * 2] !== 0,
    };
    const base = {
      kind,
      assembly,
      name: names[record] ?? "",
      object: null,
      instance: headers[h + 2] | 0,
      plate: null,
      box,
    };
    if (layers > 0) {
      const total = sumAt(sums, layersBefore + layers - 1);
      if (total.mass > 0) markers.push({ ...base, set: 0, sum: total });
      if (printing) {
        const partial = sumAt(sums, layersBefore + Math.min(top, layers - 1));
        if (partial.mass > 0) markers.push({ ...base, set: 1, sum: partial });
      }
    }
    layersBefore += layers;
  }
  return { preview: true, printing, topLayer: top, markers };
}

function sameNumbers(left: readonly number[], right: readonly number[]): boolean {
  return left.length === right.length && left.every((value, index) => value === right[index]);
}

type Drag = { object: number; instance: number; delta: number[] };

/** The center-of-mass request effect (`GLCanvas3D.cpp:1063-1067, 1158-1189`). */
export function useCenterOfMassMarkers(
  viewport: Viewport | null,
  editable: boolean,
  shown: boolean,
  toolpaths: Toolpaths | null,
) {
  const show = useApp((state) => state.showCenterOfMass);
  const sessionChange = useApp((state) => state.sessionChange);
  const scene = useApp((state) => state.scene);
  const presetSelection = useApp((state) => state.presetSelection);
  const overrides = useApp((state) => state.overrides);
  const processDraft = useApp((state) => state.processDraft);
  const plater = useApp((state) => state.plater);
  const topLayer = useApp((state) => state.preview.layers[1]);
  const [densities, setDensities] = useState<number[] | null>(null);
  const requestSeq = useRef(0);
  const baseHandle = useRef<CenterOfMassMarkers | null>(null);
  const baseView = useRef<CenterOfMassView | null>(null);
  const dragTransform = useRef<CenterOfMassMarkers | null>(null);

  // Densities are `filament_density[0]` of each selected filament preset with its unsaved edits.
  useEffect(() => {
    if (!editable || !show || !shown || !scene) {
      let cancelled = false;
      queueMicrotask(() => {
        if (!cancelled) setDensities(null);
      });
      return () => {
        cancelled = true;
      };
    }
    let cancelled = false;
    void centerOfMassDensities({ scene, presetSelection, overrides, processDraft }).then(
      (next) => {
        if (cancelled) return;
        setDensities((previous) => (previous && sameNumbers(previous, next) ? previous : next));
      },
      () => undefined,
    );
    return () => {
      cancelled = true;
    };
  }, [editable, show, shown, scene, presetSelection, overrides, processDraft]);

  // Prepare request effect: one effect on the session's change counter plus the densities.
  useEffect(() => {
    if (!viewport || !editable) return;
    if (!show || !shown || !plater || !scene) {
      requestSeq.current += 1;
      viewport.setCenterOfMassEnabled(false);
      viewport.setCenterOfMass(null);
      baseView.current = null;
      void baseHandle.current?.free();
      baseHandle.current = null;
      void dragTransform.current?.free();
      dragTransform.current = null;
      return;
    }
    viewport.setCenterOfMassEnabled(true);
    if (!densities) return;
    let cancelled = false;
    const request = ++requestSeq.current;
    const revision = sessionChange;
    void (async () => {
      try {
        const markers = await plater.centerOfMassMarkers(densities);
        if (cancelled || request !== requestSeq.current || revision !== sessionChange) {
          await markers.free();
          return;
        }
        const old = baseHandle.current;
        baseHandle.current = markers;
        baseView.current = preparedView(markers);
        if (old) void old.free();
        viewport.setCenterOfMass(baseView.current);
      } catch {
        // A failed marker read leaves the last drawn markers; the next change asks again.
      }
    })();
    return () => {
      cancelled = true;
    };
  }, [viewport, editable, show, shown, plater, scene, sessionChange, densities]);

  // Dragged instances take their markers along through the core delta transform.
  useEffect(() => {
    if (!viewport || !editable) return;
    let dragging = false;
    let pending: Drag | null = null;
    let busy = false;
    let token = 0;
    const run = async () => {
      if (busy) return;
      busy = true;
      while (pending) {
        const drag = pending;
        pending = null;
        const base = baseHandle.current;
        if (!base) break;
        const currentToken = token;
        try {
          const moved = await base.transformedInstance(drag.object, drag.instance, drag.delta);
          if (!dragging || currentToken !== token || pending) {
            void moved.free();
            continue;
          }
          const previous = dragTransform.current;
          dragTransform.current = moved;
          if (previous) void previous.free();
          viewport.setCenterOfMass(preparedView(moved));
        } catch {
          break;
        }
      }
      busy = false;
    };
    viewport.setCenterOfMassDragHandler((drag) => {
      if (!drag) {
        dragging = false;
        token += 1;
        pending = null;
        void dragTransform.current?.free();
        dragTransform.current = null;
        if (baseView.current) viewport.setCenterOfMass(baseView.current);
        return;
      }
      dragging = true;
      pending = { object: drag.object, instance: drag.instance, delta: drag.delta };
      void run();
    });
    return () => {
      viewport.setCenterOfMassDragHandler(undefined);
      dragging = false;
      pending = null;
      token += 1;
      void dragTransform.current?.free();
      dragTransform.current = null;
    };
  }, [viewport, editable]);

  // Preview markers read the retained `toolpaths.centerOfMass`; no engine call on slider moves.
  useEffect(() => {
    if (!viewport || editable) return;
    if (!show || !shown || !toolpaths) {
      viewport.setCenterOfMassEnabled(false);
      viewport.setCenterOfMass(null);
      return;
    }
    viewport.setCenterOfMassEnabled(true);
    viewport.setCenterOfMass(previewView(toolpaths.centerOfMass, toolpaths.layerZs.length, topLayer));
  }, [viewport, editable, shown, show, toolpaths, topLayer]);
}
