import * as THREE from "three";
import type { BedShape } from "./bedShape";
import { bedModelMaterial } from "./bedModel";
import type { ViewportColors } from "./Viewport";

/**
 * Every plate of the plate list at its grid origin (PartPlateList::render): the bed with its grid,
 * the current plate's outline in the accent colour, and each plate's index above its top-left
 * corner (`m_plate_idx_icon`, PartPlate::render_icons, PartPlate.cpp:1106-1207). The Bed3D origin axes stay at the first plate's origin.
 */
export type BedBuildOptions = {
  names?: readonly string[];
  excludeAreas?: readonly (readonly (readonly [number, number])[])[];
  showGrid?: boolean;
  showAxes?: boolean;
  texts?: PlateTextCache;
};

export function buildPlates(
  shape: BedShape,
  origins: readonly (readonly [number, number])[],
  current: number,
  materials: PlateMaterials,
  options: BedBuildOptions = {},
): THREE.Group {
  const group = new THREE.Group();
  const texts = options.texts;
  texts?.begin();
  const xs = shape.polygon.map(([x]) => x);
  const ys = shape.polygon.map(([, y]) => y);
  origins.forEach(([x, y], index) => {
    const outline = origins.length > 1 && index === current ? materials.current : materials.outline;
    const plate = buildBed(
      shape,
      materials,
      outline,
      index,
      index === current,
      options.excludeAreas ?? [],
      options.showGrid ?? true,
    );
    if (texts) {
      if (origins.length > 1) {
        const number = buildPlateNumber(index + 1, xs, ys, outline.color.getHex(), texts);
        if (number) plate.add(number);
      }
      const name = options.names?.[index] || "Untitled";
      const nameMesh = buildPlateName(name, xs, ys, texts);
      if (nameMesh) plate.add(nameMesh);
    }
    plate.position.set(x, y, 0);
    group.add(plate);
  });
  if (options.showAxes ?? true) {
    const axes = buildAxes(
      0.1 * Math.min(Math.max(...xs) - Math.min(...xs), Math.max(...ys) - Math.min(...ys)),
      materials.axes,
    );
    axes.userData.axes = true;
    group.add(axes);
  }
  texts?.end();
  return group;
}

/** The materials every plate draws with. */
export interface PlateMaterials {
  bed: THREE.MeshBasicMaterial;
  gridMinor: THREE.LineBasicMaterial;
  gridMajor: THREE.LineBasicMaterial;
  outline: THREE.LineBasicMaterial;
  current: THREE.LineBasicMaterial;
  axes: THREE.MeshBasicMaterial[];
  model: THREE.ShaderMaterial;
  excludeSelected: THREE.MeshBasicMaterial;
  excludeUnselected: THREE.MeshBasicMaterial;
  colors: ViewportColors;
}

/**
 * Built once per context (`sharedGl`) and kept across plate rebuilds, as the bed and plates draw with the shader they
 * look up by name (Bed3D::render_default, 3DBed.cpp:820; PartPlate::render, PartPlate.cpp:5334) and
 * GLShadersManager::init compiles once (GLShadersManager.cpp:22); a new shape resets geometry only.
 */
export function plateMaterials(colors: ViewportColors): PlateMaterials {
  return {
    bed: new THREE.MeshBasicMaterial({ color: colors.bed, side: THREE.DoubleSide, depthWrite: false }),
    gridMinor: new THREE.LineBasicMaterial({ color: colors.gridMinor }),
    gridMajor: new THREE.LineBasicMaterial({ color: colors.gridMajor }),
    outline: new THREE.LineBasicMaterial({ color: colors.outline }),
    current: new THREE.LineBasicMaterial({ color: colors.current }),
    axes: AXIS_COLORS.map((color) => new THREE.MeshBasicMaterial({ color })),
    model: bedModelMaterial(),
    excludeSelected: new THREE.MeshBasicMaterial({
      color: 0xe6dbd1,
      transparent: true,
      opacity: 0.7,
      depthWrite: false,
      side: THREE.DoubleSide,
    }),
    excludeUnselected: new THREE.MeshBasicMaterial({
      color: 0x999999,
      transparent: true,
      opacity: 0.3,
      depthWrite: false,
      side: THREE.DoubleSide,
    }),
    colors,
  };
}

/** PartPlate::render and PartPlate.cpp:167,2472-2474,5420-5424: the surface only from above, the grid in the bottom colour from below. */
const BOTTOM_LINE = 0xcccccc;

export function setBedView(group: THREE.Group, materials: PlateMaterials, lookingDown: boolean, hasModel = false) {
  const colors = materials.colors;
  const line = (material: THREE.LineBasicMaterial, top: number) => {
    material.color.setHex(lookingDown ? top : BOTTOM_LINE);
    material.transparent = !lookingDown;
    material.depthTest = true;
    material.depthWrite = !lookingDown;
    material.opacity = lookingDown ? 1 : 0.4;
    material.blending = THREE.NormalBlending;
  };
  line(materials.gridMinor, colors.gridMinor);
  line(materials.gridMajor, colors.gridMajor);
  line(materials.outline, colors.outline);
  line(materials.current, colors.current);
  group.traverse((object) => {
    if (object.userData.bedSurface === true)
      object.visible = lookingDown && !(hasModel && object.userData.selected === true);
    if (object.userData.bedExclude === true) object.visible = lookingDown;
  });
}

/**
 * The theme colours, set on the plate materials and the label canvases of the plates `buildPlates` built. A
 * colour-mode change keeps the bed and plate models and only stores `m_is_dark` (GLCanvas3D::on_change_color_mode,
 * GLCanvas3D.cpp:1787; Bed3D, 3DBed.cpp:387-390; PartPlateList, PartPlate.hpp:1059), so no shader compiles.
 */
export function recolorPlates(group: THREE.Group, current: number, materials: PlateMaterials, colors: ViewportColors) {
  materials.bed.color.setHex(colors.bed);
  materials.gridMinor.color.setHex(colors.gridMinor);
  materials.gridMajor.color.setHex(colors.gridMajor);
  materials.outline.color.setHex(colors.outline);
  materials.current.color.setHex(colors.current);
  materials.model.uniforms.uniform_color.value.set(...colors.model, 1);
  materials.colors = colors;
  // Plate numbers follow the theme colour; their alpha-mask texture is kept per plate.
  group.children.slice(0, -1).forEach((plate, index) => {
    const number = plate.children.find((child) => child.userData.plateNumber === true);
    if (number instanceof THREE.Mesh) {
      (number.material as THREE.MeshBasicMaterial).color.setHex(index === current ? colors.current : colors.outline);
    }
  });
}

type TextEntry = { texture: THREE.CanvasTexture; material: THREE.MeshBasicMaterial };

/** Keeps each plate's flat text mask texture and material; rebuilds/disposes only when text or size changes. */
export class PlateTextCache {
  readonly #entries = new Map<string, TextEntry>();
  readonly #used = new Set<string>();

  begin() {
    this.#used.clear();
  }

  end() {
    for (const [key, entry] of this.#entries) {
      if (this.#used.has(key)) continue;
      entry.texture.dispose();
      entry.material.dispose();
      this.#entries.delete(key);
    }
  }

  get(key: string, text: string, width: number, height: number, centered: boolean): TextEntry {
    this.#used.add(key);
    const existing = this.#entries.get(key);
    if (existing) return existing;
    const canvas = document.createElement("canvas");
    canvas.width = width;
    canvas.height = height;
    const context = canvas.getContext("2d")!;
    context.fillStyle = "#000000";
    context.fillRect(0, 0, width, height);
    context.fillStyle = "#ffffff";
    context.font = "bold 64px sans-serif";
    context.textAlign = centered ? "center" : "left";
    context.textBaseline = "middle";
    context.fillText(text, centered ? width / 2 : 8, height / 2);
    const image = context.getImageData(0, 0, width, height);
    for (let index = 0; index < image.data.length; index += 4) {
      const alpha = Math.round((image.data[index] + image.data[index + 1] + image.data[index + 2]) / 3);
      image.data[index] = 255;
      image.data[index + 1] = 255;
      image.data[index + 2] = 255;
      image.data[index + 3] = alpha;
    }
    context.putImageData(image, 0, 0);
    const texture = new THREE.CanvasTexture(canvas);
    texture.colorSpace = THREE.SRGBColorSpace;
    const material = new THREE.MeshBasicMaterial({
      map: texture,
      color: 0xffffff,
      transparent: true,
      depthWrite: false,
      side: THREE.DoubleSide,
    });
    const entry = { texture, material };
    this.#entries.set(key, entry);
    return entry;
  }

  dispose() {
    for (const entry of this.#entries.values()) {
      entry.texture.dispose();
      entry.material.dispose();
    }
    this.#entries.clear();
  }
}

/** Plate surface, 10 mm grid with 50 mm major lines and outline. */
function buildBed(
  { polygon }: BedShape,
  materials: PlateMaterials,
  outlineMaterial: THREE.LineBasicMaterial,
  plateIndex: number,
  selected: boolean,
  excludeAreas: readonly (readonly (readonly [number, number])[])[],
  showGrid: boolean,
): THREE.Group {
  const group = new THREE.Group();
  const shape = new THREE.Shape(polygon.map(([x, y]) => new THREE.Vector2(x, y)));
  const surface = new THREE.Mesh(new THREE.ShapeGeometry(shape), materials.bed);
  surface.position.z = -0.03;
  surface.userData.plateIndex = plateIndex;
  surface.userData.bedSurface = true;
  surface.userData.selected = selected;
  surface.renderOrder = -2;
  group.add(surface);
  for (const area of excludeAreas) {
    if (area.length < 3) continue;
    const exclude = new THREE.Mesh(
      new THREE.ShapeGeometry(new THREE.Shape(area.map(([x, y]) => new THREE.Vector2(x, y)))),
      selected ? materials.excludeSelected : materials.excludeUnselected,
    );
    exclude.position.z = -0.02;
    exclude.renderOrder = -1.5;
    exclude.userData.bedExclude = true;
    group.add(exclude);
  }

  const xs = polygon.map(([x]) => x);
  const ys = polygon.map(([, y]) => y);
  const [minX, maxX, minY, maxY] = [Math.min(...xs), Math.max(...xs), Math.min(...ys), Math.max(...ys)];
  const minor: number[] = [];
  const major: number[] = [];
  for (let x = Math.ceil(minX / 10) * 10; x <= maxX; x += 10) {
    (x % 50 === 0 ? major : minor).push(x, minY, -0.26, x, maxY, -0.26);
  }
  for (let y = Math.ceil(minY / 10) * 10; y <= maxY; y += 10) {
    (y % 50 === 0 ? major : minor).push(minX, y, -0.26, maxX, y, -0.26);
  }
  const lines = (points: number[], material: THREE.LineBasicMaterial) => {
    const geometry = new THREE.BufferGeometry();
    geometry.setAttribute("position", new THREE.Float32BufferAttribute(points, 3));
    return new THREE.LineSegments(geometry, material);
  };
  if (showGrid) {
    const minorLines = lines(minor, materials.gridMinor);
    const majorLines = lines(major, materials.gridMajor);
    minorLines.renderOrder = -100;
    majorLines.renderOrder = -100;
    group.add(minorLines, majorLines);

    const outline = new THREE.LineLoop(
      new THREE.BufferGeometry().setFromPoints(polygon.map(([x, y]) => new THREE.Vector3(x, y, -0.26))),
      outlineMaterial,
    );
    outline.renderOrder = -100;
    group.add(outline);
  }
  return group;
}

/** `PartPlate::generate_plate_name_texture`: flat #f2754e alpha-mask text above the top-left corner. */
function buildPlateName(text: string, xs: number[], ys: number[], texts: PlateTextCache) {
  const width = Math.max(...xs) - Math.min(...xs);
  const depth = Math.max(...ys) - Math.min(...ys);
  const factor = Math.min(depth / 200, (width * 0.2) / (16 + 2 * 3));
  if (!(factor > 0)) return null;
  const iconSize = factor * 9;
  const probe = document.createElement("canvas").getContext("2d")!;
  probe.font = "bold 64px sans-serif";
  const canvasWidth = Math.max(1, Math.ceil(probe.measureText(text).width + 16));
  const height = iconSize;
  const quadWidth = (height * canvasWidth) / 84;
  const entry = texts.get(`name:${text}:${canvasWidth}:${height.toFixed(3)}`, text, canvasWidth, 84, false);
  entry.material.color.setHex(0xf2754e);
  const mesh = new THREE.Mesh(new THREE.PlaneGeometry(quadWidth - 2 * factor, height - 2 * factor), entry.material);
  mesh.position.set(Math.min(...xs) + quadWidth / 2, Math.max(...ys) + factor + height / 2, -0.04);
  mesh.renderOrder = -0.5;
  mesh.userData.plateName = true;
  return mesh;
}

/** `PartPlate::calc_vertex_for_number`: flat number at the bottom-left corner, inside the bed. */
function buildPlateNumber(number: number, xs: number[], ys: number[], color: number, texts: PlateTextCache) {
  const width = Math.max(...xs) - Math.min(...xs);
  const depth = Math.max(...ys) - Math.min(...ys);
  const factor = Math.min(depth / 200, (width * 0.2) / (16 + 2 * 3));
  if (!(factor > 0)) return null;
  const size = 16 * factor;
  const offsetX = factor;
  const offsetY = factor;
  const gapLeft = 3 * factor;
  const text = String(number);
  const entry = texts.get(`number:${text}:${size.toFixed(3)}`, text, 64, 64, true);
  entry.material.color.setHex(color);
  const mesh = new THREE.Mesh(new THREE.PlaneGeometry(size - 2 * offsetX, size - 2 * offsetY), entry.material);
  mesh.position.set(Math.min(...xs) + gapLeft + size / 2, Math.min(...ys) + size / 2, -0.04);
  mesh.renderOrder = -0.75;
  mesh.userData.plateNumber = true;
  return mesh;
}

/** ColorRGB::X/Y/Z, the Bed3D::AXIS_*_COLOR defaults. */
const AXIS_COLORS = [0xff3c5b, 0x64c818, 0x2f88e9];

/** Bed3D::Axes::render: flat-shaded cylinders (radius length / 75) at the bed origin. */
function buildAxes(length: number, materials: THREE.MeshBasicMaterial[]) {
  const axes = new THREE.Group();
  const stem = new THREE.CylinderGeometry(length / 75, length / 75, length, 16).translate(0, length / 2, 0);
  // Cylinder runs along +Y; rotate it onto +X, +Y and +Z.
  const rotations = [new THREE.Euler(0, 0, -Math.PI / 2), new THREE.Euler(), new THREE.Euler(Math.PI / 2, 0, 0)];
  rotations.forEach((rotation, axis) => {
    const mesh = new THREE.Mesh(stem, materials[axis]);
    mesh.rotation.copy(rotation);
    axes.add(mesh);
  });
  return axes;
}
