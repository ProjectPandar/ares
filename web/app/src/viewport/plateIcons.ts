import * as THREE from "three";
import { loadBedTypeAsset } from "@ares-slicer/profiles";
import { loadBedTexture } from "./bedTexture";
import { plateNameMetrics } from "./bed";
import type { BedShape } from "./bedShape";

/** The plate icon actions; the original `Plater::select_plate_by_hover_id` ids are in the table. */
export type PlateIconAction =
  "delete" | "orient" | "arrange" | "lock" | "settings" | "rename" | "moveFront" | "filamentMap" | "imexMode";

export const PLATE_ACTION_IDS: Record<PlateIconAction, number> = {
  delete: 1,
  orient: 2,
  arrange: 3,
  lock: 4,
  settings: 5,
  rename: 6,
  moveFront: 7,
  filamentMap: 8,
  imexMode: 9,
};

const ICON_SIZE = 16;
const ICON_GAP_TOP = 3;
const ICON_GAP_LEFT = 3;
const ICON_GAP_Y = 5;
const EDIT_ICON_SIZE = 9;
const TEXT_OFFSET_Y = 1;

const ICON_STEMS: Record<PlateIconAction, string> = {
  delete: "plate_close",
  orient: "plate_orient",
  arrange: "plate_arrange",
  lock: "plate_unlocked",
  settings: "plate_settings",
  rename: "plate_name_edit",
  moveFront: "plate_move_front",
  filamentMap: "plate_set_filament_map",
  imexMode: "plate_imex_normal_mode",
};

const TOOLTIPS: Record<PlateIconAction, string> = {
  delete: "Remove current plate (if not last one)",
  orient: "Auto orient objects on current plate",
  arrange: "Arrange objects on current plate",
  lock: "Lock current plate",
  settings: "Customize current plate",
  rename: "Edit current plate name",
  moveFront: "Move plate to the front",
  filamentMap: "Filament grouping",
  imexMode: "IDEX/IQEX mode",
};

export type PlateIconHover = { plate: number; action: PlateIconAction } | null;
export type PlateImexState = { stored: string; effective: string; kind: string; conflict: boolean };
export type PlateIconInput = {
  shape: BedShape;
  origins: readonly (readonly [number, number])[];
  names: readonly string[];
  locked: readonly boolean[];
  changed: readonly boolean[];
  imex?: readonly PlateImexState[];
  showImex?: boolean;
  current: number;
  dualBbl: boolean;
  dark: boolean;
};

export function plateIconSlots(dualBbl: boolean, showImex = false): PlateIconAction[] {
  const slots: PlateIconAction[] = dualBbl
    ? ["delete", "orient", "arrange", "lock", "settings", "filamentMap", "moveFront"]
    : ["delete", "orient", "arrange", "lock", "settings", "moveFront"];
  if (showImex) slots.push("imexMode");
  return slots;
}

export function plateIconTooltip(action: PlateIconAction, locked: boolean) {
  if (action === "lock") return locked ? "Unlock current plate" : "Lock current plate";
  return TOOLTIPS[action];
}

function imexKindFile(kind: string) {
  return kind === "copy" || kind === "mirror" || kind === "custom" ? kind : "normal";
}

function iconFile(
  action: PlateIconAction,
  hover: boolean,
  dark: boolean,
  flags: { locked: boolean; changed: boolean; imexKind: string },
) {
  let stem = ICON_STEMS[action];
  if (action === "lock") stem = flags.locked ? "plate_locked" : "plate_unlocked";
  if (action === "settings") stem = flags.changed ? "plate_settings_changed" : "plate_settings";
  if (action === "imexMode") stem = `plate_imex_${imexKindFile(flags.imexKind)}_mode`;
  return `${stem}${hover ? "_hover" : ""}${dark ? "_dark" : ""}.svg`;
}

const IMEX_WARNING =
  "Warning: this plate uses a parallel IDEX/IQEX mode with multi-material objects. Proceed with caution — verify your G-code handles this combination correctly.";

function imexTooltip(state: PlateImexState | undefined) {
  const stored = state?.stored || "primary";
  const effective = state?.effective || "primary";
  const mode = stored === "primary" ? "Primary" : stored;
  const inherited = effective !== stored ? ` (process preset: ${effective})` : "";
  const tip = `IDEX/IQEX mode: ${mode}${inherited} (left-click to cycle, right-click for menu)`;
  return state?.conflict ? `${tip}\n\n${IMEX_WARNING}` : tip;
}

class PlateIconCache {
  readonly #textures = new Map<string, Promise<THREE.Texture | null>>();
  readonly #loaded = new Map<string, THREE.Texture>();

  get(file: string) {
    let pending = this.#textures.get(file);
    if (!pending) {
      pending = loadBedTypeAsset(file)
        .then((bytes) => loadBedTexture(bytes, file))
        .catch(() => null);
      this.#textures.set(file, pending);
      void pending.then((texture) => {
        if (texture && this.#textures.has(file)) this.#loaded.set(file, texture);
      });
    }
    return pending;
  }

  loaded(file: string) {
    return this.#loaded.get(file) ?? null;
  }

  retain(files: Set<string>) {
    for (const [file, texture] of this.#loaded) {
      if (files.has(file)) continue;
      texture.dispose();
      this.#loaded.delete(file);
      this.#textures.delete(file);
    }
  }

  dispose() {
    for (const texture of this.#loaded.values()) texture.dispose();
    this.#loaded.clear();
    this.#textures.clear();
  }
}

/** The plate icon column and name edit icon (`PartPlate::render_icons`, `PartPlate.cpp:2586-2755`). */
export class PlateIcons {
  readonly group = new THREE.Group();
  readonly #cache = new PlateIconCache();
  #state: PlateIconInput | null = null;
  #hover: PlateIconHover = null;
  #token = 0;
  onChanged?: () => void;

  set(input: PlateIconInput | null) {
    this.#state = input;
    this.#hover = null;
    const token = ++this.#token;
    this.#clear();
    if (!input) return;
    const xs = input.shape.polygon.map(([x]) => x);
    const ys = input.shape.polygon.map(([, y]) => y);
    const minX = Math.min(...xs);
    const maxX = Math.max(...xs);
    const minY = Math.min(...ys);
    const maxY = Math.max(...ys);
    const width = maxX - minX;
    const depth = maxY - minY;
    const factor = Math.min(depth / 200, (width * 0.2) / (ICON_SIZE + 2 * ICON_GAP_LEFT));
    if (!(factor > 0)) return;
    const size = ICON_SIZE * factor;
    const gapLeft = ICON_GAP_LEFT * factor;
    const gapTop = ICON_GAP_TOP * factor;
    const gapY = ICON_GAP_Y * factor;
    const editSize = EDIT_ICON_SIZE * factor;
    const offsetY = TEXT_OFFSET_Y * factor;
    const slots = plateIconSlots(input.dualBbl, input.showImex === true);
    const files = new Set<string>();
    input.origins.forEach(([ox, oy], plate) => {
      const locked = input.locked[plate] === true;
      const changed = input.changed[plate] === true;
      const imex = input.imex?.[plate];
      const flags = { locked, changed, imexKind: imex?.kind ?? "primary" };
      slots.forEach((action, index) => {
        const normal = iconFile(action, false, input.dark, flags);
        const hover = iconFile(action, true, input.dark, flags);
        files.add(normal);
        files.add(hover);
        const x = ox + maxX + gapLeft + size / 2;
        const y = oy + maxY - gapTop - index * (size + gapY) - size / 2;
        this.#add(action, plate, x, y, size, normal, hover);
      });
      if (input.showImex && imex?.conflict) {
        const index = slots.indexOf("imexMode");
        const badge = size * 0.55;
        const top = oy + maxY - gapTop - index * (size + gapY);
        const badgeX = ox + maxX + gapLeft + size - badge / 2;
        const badgeY = top - size + badge / 2;
        files.add("obj_warning.svg");
        this.#addBadge(plate, badgeX, badgeY, badge, "obj_warning.svg");
      }
      const name = input.names[plate] || "Untitled";
      const metrics = plateNameMetrics(name, xs, ys);
      const nameWidth = metrics?.quadWidth ?? 0;
      const normal = iconFile("rename", false, input.dark, flags);
      const hover = iconFile("rename", true, input.dark, flags);
      files.add(normal);
      files.add(hover);
      this.#add(
        "rename",
        plate,
        ox + minX + nameWidth + editSize / 2,
        oy + maxY + offsetY + editSize / 2,
        editSize,
        normal,
        hover,
      );
    });
    this.#cache.retain(files);
    for (const file of files) {
      void this.#cache.get(file).then((texture) => {
        if (!texture || token !== this.#token) return;
        this.#applyTextures();
        this.onChanged?.();
      });
    }
    this.#applyTextures();
  }

  #add(action: PlateIconAction, plate: number, x: number, y: number, size: number, normal: string, hover: string) {
    const mesh = new THREE.Mesh(
      new THREE.PlaneGeometry(size, size),
      new THREE.MeshBasicMaterial({ transparent: true, depthWrite: false, side: THREE.DoubleSide }),
    );
    mesh.position.set(x, y, -0.04);
    mesh.renderOrder = -0.6;
    mesh.visible = false;
    mesh.userData.plateIndex = plate;
    mesh.userData.plateIcon = action;
    mesh.userData.iconFiles = { normal, hover };
    this.group.add(mesh);
  }

  #addBadge(plate: number, x: number, y: number, size: number, file: string) {
    const mesh = new THREE.Mesh(
      new THREE.PlaneGeometry(size, size),
      new THREE.MeshBasicMaterial({ transparent: true, depthWrite: false, side: THREE.DoubleSide }),
    );
    mesh.position.set(x, y, -0.039);
    mesh.renderOrder = -0.59;
    mesh.visible = false;
    mesh.userData.plateBadge = plate;
    mesh.userData.iconFiles = { normal: file, hover: file };
    this.group.add(mesh);
  }

  setHover(hover: PlateIconHover) {
    if (hover?.plate === this.#hover?.plate && hover?.action === this.#hover?.action) return false;
    this.#hover = hover;
    this.#applyTextures();
    return true;
  }

  tooltip(plate: number, action: PlateIconAction) {
    if (action === "imexMode") return imexTooltip(this.#state?.imex?.[plate]);
    return plateIconTooltip(action, this.#state?.locked[plate] === true);
  }

  #applyTextures() {
    for (const child of this.group.children) {
      if (!(child instanceof THREE.Mesh)) continue;
      const files = child.userData.iconFiles as { normal: string; hover: string };
      const badge = child.userData.plateBadge !== undefined;
      const hovered =
        !badge && this.#hover?.plate === child.userData.plateIndex && this.#hover?.action === child.userData.plateIcon;
      const texture = (hovered ? this.#cache.loaded(files.hover) : null) ?? this.#cache.loaded(files.normal);
      const material = child.material as THREE.MeshBasicMaterial;
      if (material.map !== texture) {
        material.map = texture;
        material.needsUpdate = true;
      }
      child.visible = texture !== null;
    }
  }

  #clear() {
    for (const child of [...this.group.children]) {
      if (child instanceof THREE.Mesh) {
        child.geometry.dispose();
        (child.material as THREE.Material).dispose();
      }
    }
    this.group.clear();
  }

  probe(camera: THREE.Camera, width: number, height: number) {
    camera.updateMatrixWorld();
    const out: { plate: number; action: PlateIconAction; id: number; x: number; y: number; tooltip: string }[] = [];
    for (const child of this.group.children) {
      if (!(child instanceof THREE.Mesh) || child.userData.plateIcon === undefined) continue;
      const plate = child.userData.plateIndex as number;
      const action = child.userData.plateIcon as PlateIconAction;
      const point = child.position.clone().project(camera);
      out.push({
        plate,
        action,
        id: PLATE_ACTION_IDS[action],
        x: Math.round(((point.x + 1) / 2) * width),
        y: Math.round(((1 - point.y) / 2) * height),
        tooltip: this.tooltip(plate, action),
      });
    }
    return out;
  }

  dispose() {
    this.#clear();
    this.#cache.dispose();
  }
}
