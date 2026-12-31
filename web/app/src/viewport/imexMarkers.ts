import { type PlateImexMarkerPlan, type Toolpaths, VERTEX_VALUES } from "@ares-slicer/wasm";
import * as THREE from "three";
import { disposeTree } from "./dispose";
import { buildToolMarker, placeToolMarker, setToolMarkerColour } from "./toolMarker";

/** `s_carriage_colors` (`GCodeViewer.cpp:2210-2220`): primary and three secondaries, alpha 0.65. */
export const IMEX_MARKER_ALPHA = 0.65;
const CARRIAGE_PALETTE = ["#FFFFFF", "#F0E442", "#D55E00", "#CC79A7"] as const;
const PRIMARY_DEFAULT_OPACITY = 0.5;

export type MarkerProbe = {
  role: "primary" | "secondary";
  head: number;
  filament: number | null;
  color: string;
  opacity: number;
  position: [number, number, number];
  mirrorX?: boolean;
  mirrorY?: boolean;
  xTerm?: number;
  yTerm?: number;
};

type SecondaryMarker = {
  marker: THREE.Group;
  carriage: NonNullable<PlateImexMarkerPlan["carriages"][number]>;
};

function rgbHex(color: string): string {
  const rgb = color.startsWith("#") && color.length >= 7 ? color.slice(0, 7) : color;
  return rgb.toUpperCase();
}

/**
 * `render_markers` colour rule (`GCodeViewer.cpp:2297-2359`): only ColorPrint takes the
 * head's filament colour; a head with no filament (or no colour entry) falls back to the
 * palette, never to the unprintable colour.
 */
function markerColour(index: number, filament: number | null, viewType: string, colours: readonly string[]): string {
  if (viewType === "ColorPrint" && filament !== null) {
    const colour = colours[filament - 1];
    if (colour) return rgbHex(colour);
  }
  return CARRIAGE_PALETTE[index % CARRIAGE_PALETTE.length];
}

/** The preview marker set: primary marker, one secondary per carriage and the E2E probe. */
export class PreviewMarkers {
  readonly #root = new THREE.Group();
  readonly #primary = buildToolMarker();
  #secondary: SecondaryMarker[] = [];
  #plan: PlateImexMarkerPlan | null = null;
  #viewType = "FeatureType";
  #colours: readonly string[] = [];
  #translucent = false;
  #toolpaths: Toolpaths | null = null;
  #vertex: number | null = null;
  #origin: readonly [number, number] = [0, 0];

  constructor(scene: THREE.Scene) {
    this.#root.add(this.#primary);
    scene.add(this.#root);
  }

  setToolpaths(toolpaths: Toolpaths | null, origin: readonly [number, number]) {
    this.#toolpaths = toolpaths;
    this.#origin = origin;
    if (!toolpaths) this.#vertex = null;
  }

  setOrigin(origin: readonly [number, number]) {
    this.#origin = origin;
  }

  setVertex(toolpaths: Toolpaths, vertex: number | null, origin: readonly [number, number]) {
    this.#toolpaths = toolpaths;
    this.#vertex = vertex;
    this.#origin = origin;
  }

  setPlan(plan: PlateImexMarkerPlan | null) {
    if (plan === this.#plan) return;
    this.#plan = plan;
    for (const item of this.#secondary) {
      this.#root.remove(item.marker);
      disposeTree(item.marker);
    }
    this.#secondary = (plan?.carriages ?? []).map((carriage) => {
      const marker = buildToolMarker();
      this.#root.add(marker);
      return { marker, carriage };
    });
  }

  setView(viewType: string, translucent: boolean) {
    this.#viewType = viewType;
    this.#translucent = translucent;
  }

  setColours(colours: readonly string[]) {
    this.#colours = colours;
  }

  /** Updates marker visibility, colours, transforms and the `data-imex-markers` probe. */
  sync(container: HTMLElement) {
    const probes: MarkerProbe[] = [];
    const visible = this.#toolpaths !== null && this.#vertex !== null && !this.#translucent;
    this.#primary.visible = visible;
    for (const item of this.#secondary) item.marker.visible = false;
    const active = this.#plan !== null && this.#plan.carriages.length > 0;
    if (visible && this.#toolpaths && this.#vertex !== null) {
      const [lx, ly, z] = this.#toolpaths.values.subarray(this.#vertex * VERTEX_VALUES.length);
      const x = lx + this.#origin[0];
      const y = ly + this.#origin[1];
      const primaryColour = active
        ? markerColour(0, this.#plan!.priFilament, this.#viewType, this.#colours)
        : "#FFFFFF";
      const primaryOpacity = active ? IMEX_MARKER_ALPHA : PRIMARY_DEFAULT_OPACITY;
      setToolMarkerColour(this.#primary, primaryColour, primaryOpacity);
      placeToolMarker(this.#primary, x, y, z);
      probes.push({
        role: "primary",
        head: active ? this.#plan!.priHead : -1,
        filament: active ? this.#plan!.priFilament : null,
        color: primaryColour,
        opacity: primaryOpacity,
        position: [x, y, z + 0.5],
      });
      if (active) {
        for (const [index, item] of this.#secondary.entries()) {
          const { carriage, marker } = item;
          const sx = carriage.mirrorX ? carriage.xTerm - x : x + carriage.xTerm;
          const sy = carriage.mirrorY ? carriage.yTerm - y : y + carriage.yTerm;
          const colour = markerColour(index + 1, carriage.filament, this.#viewType, this.#colours);
          setToolMarkerColour(marker, colour, IMEX_MARKER_ALPHA);
          placeToolMarker(marker, sx, sy, z);
          marker.visible = true;
          probes.push({
            role: "secondary",
            head: carriage.physHead,
            filament: carriage.filament,
            color: colour,
            opacity: IMEX_MARKER_ALPHA,
            position: [sx, sy, z + 0.5],
            mirrorX: carriage.mirrorX,
            mirrorY: carriage.mirrorY,
            xTerm: carriage.xTerm,
            yTerm: carriage.yTerm,
          });
        }
      }
    }
    container.dataset.imexMarkers = JSON.stringify(probes);
  }

  dispose() {
    disposeTree(this.#root);
  }
}
