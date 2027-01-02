import { type PlateImexMarkerPlan, type Toolpaths, VERTEX_VALUES } from "@ares-slicer/wasm";
import * as THREE from "three";
import { disposeTree } from "./dispose";
import { gouraudLightMaterial, hexToRgba, parseHex } from "./gouraud";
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
  boxOffsetX?: number;
  boxOffsetY?: number;
  priBoxOffsetX?: number;
  priBoxOffsetY?: number;
  boxWx?: number;
  boxWy?: number;
};

export type BoxProbe = {
  role: "primary" | "secondary";
  head: number;
  color: string;
  opacity: number;
  min: [number, number, number];
  max: [number, number, number];
};

type SecondaryMarker = {
  marker: THREE.Group;
  carriage: NonNullable<PlateImexMarkerPlan["carriages"][number]>;
};

type BoxMesh = {
  mesh: THREE.Mesh;
  material: THREE.ShaderMaterial;
  slot: number;
  head: number;
  filament: number | null;
  offsetX: number;
  offsetY: number;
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
  readonly #boxes = new THREE.Group();
  readonly #primary = buildToolMarker();
  #secondary: SecondaryMarker[] = [];
  #boxMeshes: BoxMesh[] = [];
  #boxGeometry: THREE.BoxGeometry | null = null;
  #boxSize: [number, number, number] = [0, 0, 0];
  #showBoxes = true;
  #plan: PlateImexMarkerPlan | null = null;
  #viewType = "FeatureType";
  #colours: readonly string[] = [];
  #translucent = false;
  #toolpaths: Toolpaths | null = null;
  #vertex: number | null = null;
  #origin: readonly [number, number] = [0, 0];

  constructor(scene: THREE.Scene) {
    this.#root.add(this.#primary, this.#boxes);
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
    this.#rebuildBoxes(plan);
  }

  #rebuildBoxes(plan: PlateImexMarkerPlan | null) {
    for (const item of this.#boxMeshes) {
      this.#boxes.remove(item.mesh);
      item.material.dispose();
    }
    this.#boxMeshes = [];
    this.#boxGeometry?.dispose();
    this.#boxGeometry = null;
    this.#boxSize = [0, 0, 0];
    if (!plan || plan.carriages.length === 0) return;
    const [wx, wy] = [plan.boxWx, plan.boxWy];
    if (!(wx > 0 && wy > 0)) return;
    const height = Math.max(wx, wy);
    const geometry = new THREE.BoxGeometry(wx, wy, height);
    geometry.translate(wx / 2, wy / 2, height / 2);
    this.#boxGeometry = geometry;
    this.#boxSize = [wx, wy, height];
    const add = (
      slot: number,
      role: "primary" | "secondary",
      head: number,
      filament: number | null,
      offsetX: number,
      offsetY: number,
    ) => {
      const material = gouraudLightMaterial(hexToRgba(parseHex("#FFFFFF", "#FFFFFF"), IMEX_MARKER_ALPHA));
      material.uniforms.emissionFactor.value = 0;
      material.transparent = true;
      material.blending = THREE.NormalBlending;
      const mesh = new THREE.Mesh(geometry, material);
      mesh.visible = false;
      mesh.userData.imexBox = { role };
      this.#boxes.add(mesh);
      this.#boxMeshes.push({ mesh, material, slot, head, filament, offsetX, offsetY });
    };
    add(0, "primary", plan.priHead, plan.priFilament, plan.priBoxOffsetX, plan.priBoxOffsetY);
    for (const [index, carriage] of plan.carriages.entries()) {
      add(index + 1, "secondary", carriage.physHead, carriage.filament, carriage.boxOffsetX, carriage.boxOffsetY);
    }
  }

  setShowBoxes(show: boolean) {
    this.#showBoxes = show;
  }

  setView(viewType: string, translucent: boolean) {
    this.#viewType = viewType;
    this.#translucent = translucent;
  }

  setColours(colours: readonly string[]): boolean {
    const changed =
      colours.length !== this.#colours.length || colours.some((colour, index) => colour !== this.#colours[index]);
    this.#colours = colours;
    return changed;
  }

  #syncBoxes(positions: readonly [number, number, number][]): BoxProbe[] {
    const probes: BoxProbe[] = [];
    for (const item of this.#boxMeshes) item.mesh.visible = false;
    if (!this.#plan || !this.#showBoxes || this.#boxMeshes.length === 0 || positions.length === 0) return probes;
    const [wx, wy, height] = this.#boxSize;
    for (const item of this.#boxMeshes) {
      const position = positions[item.slot];
      if (!position) continue;
      const colour = markerColour(item.slot, item.filament, this.#viewType, this.#colours);
      item.material.uniforms.uniformColor.value.set(...hexToRgba(parseHex(colour, "#FFFFFF"), IMEX_MARKER_ALPHA));
      const min: [number, number, number] = [position[0] + item.offsetX, position[1] + item.offsetY, position[2]];
      item.mesh.position.set(...min);
      item.mesh.visible = true;
      probes.push({
        role: item.slot === 0 ? "primary" : "secondary",
        head: item.head,
        color: colour,
        opacity: IMEX_MARKER_ALPHA,
        min,
        max: [min[0] + wx, min[1] + wy, min[2] + height],
      });
    }
    return probes;
  }

  /** Updates marker/box visibility, colours, transforms and the E2E probes. */
  sync(container: HTMLElement) {
    const probes: MarkerProbe[] = [];
    const positions: [number, number, number][] = [];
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
        position: [x, y, z],
        ...(active
          ? {
              priBoxOffsetX: this.#plan!.priBoxOffsetX,
              priBoxOffsetY: this.#plan!.priBoxOffsetY,
              boxWx: this.#plan!.boxWx,
              boxWy: this.#plan!.boxWy,
            }
          : {}),
      });
      if (active) {
        positions.push([x, y, z]);
        for (const [index, item] of this.#secondary.entries()) {
          const { carriage, marker } = item;
          const sx = carriage.mirrorX ? carriage.xTerm - x : x + carriage.xTerm;
          const sy = carriage.mirrorY ? carriage.yTerm - y : y + carriage.yTerm;
          const colour = markerColour(index + 1, carriage.filament, this.#viewType, this.#colours);
          setToolMarkerColour(marker, colour, IMEX_MARKER_ALPHA);
          placeToolMarker(marker, sx, sy, z);
          marker.visible = true;
          positions.push([sx, sy, z]);
          probes.push({
            role: "secondary",
            head: carriage.physHead,
            filament: carriage.filament,
            color: colour,
            opacity: IMEX_MARKER_ALPHA,
            position: [sx, sy, z],
            mirrorX: carriage.mirrorX,
            mirrorY: carriage.mirrorY,
            xTerm: carriage.xTerm,
            yTerm: carriage.yTerm,
            boxOffsetX: carriage.boxOffsetX,
            boxOffsetY: carriage.boxOffsetY,
          });
        }
      }
    }
    const boxProbes = this.#syncBoxes(positions);
    container.dataset.imexMarkers = JSON.stringify(probes);
    container.dataset.imexBoxes = JSON.stringify(boxProbes);
  }

  dispose() {
    disposeTree(this.#root);
  }
}
