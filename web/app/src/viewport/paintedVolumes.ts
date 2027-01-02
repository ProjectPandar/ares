import type { PaintToolChannel, PaintedFacets } from "@ares-slicer/wasm";
import * as THREE from "three";

/** One sampled ray hit along a drag (`ProjectedMousePosition`, GLGizmoPainterBase.hpp:282-287). */
export interface PaintSample {
  volume: number;
  triangle: number;
  hit: [number, number, number];
}

/** A painting press on mesh triangle `triangle` of a model part at `hit` in the part's mesh coordinates. */
export interface PaintPressTarget {
  object: number;
  volume: number;
  instance: number;
  triangle: number;
  hit: [number, number, number];
  world: [number, number, number];
  /** Shift was held: the press paints state NONE (GLGizmoPainterBase.cpp:905-925). */
  erase: boolean;
  /** 0 left, 2 right. */
  button: number;
  /** World camera position (Circle/Sphere/Capsule cursors). */
  camera: [number, number, number];
  /** Rays sampled from the current screen position back to the last one (drag steps). */
  samples?: PaintSample[];
}

const PICK_MATERIAL = new THREE.MeshBasicMaterial({ side: THREE.DoubleSide });

const key = (channel: PaintToolChannel, object: number, volume: number) => `${channel}:${object}:${volume}`;

type ScreenPoint = { x: number; y: number };

interface Stroke {
  pointerId: number;
  button: number;
  /** The newest position the engine has not seen. */
  latest?: { screen: ScreenPoint; shift: boolean };
  lastProcessedScreen?: ScreenPoint;
  touched: Map<string, PaintPressTarget>;
  pumping: boolean;
}

/** The model parts' painting as GLVolume::simple_render draws it (3DScene.cpp:708-790). */
export class PaintedVolumes {
  readonly #painted = new Map<string, { timestamp: number; geometry?: THREE.BufferGeometry }>();
  #onPress?: (target: PaintPressTarget) => Promise<void> | void;
  #onRelease?: (targets: PaintPressTarget[]) => Promise<void> | void;
  #onHover?: (target: PaintPressTarget | null) => void;
  #active: PaintToolChannel = "color";
  constructor(readonly changed: () => void) {}

  /** Triangles of the painted ENFORCER overlay of the active channel. */
  triangleCount() {
    let triangles = 0;
    for (const [id, entry] of this.#painted) {
      if (!id.startsWith(`${this.#active}:`) || !entry.geometry) continue;
      for (const group of entry.geometry.groups) {
        if (group.materialIndex === 1) triangles += group.count / 3;
      }
    }
    return triangles;
  }

  get active() {
    return this.#active;
  }

  setActive(channel: PaintToolChannel) {
    if (this.#active === channel) return;
    this.#active = channel;
    this.changed();
  }

  /** Sends the presses to `handler` until the returned call. */
  handlePress(handler: (target: PaintPressTarget) => Promise<void> | void) {
    this.#onPress = handler;
    return () => {
      if (this.#onPress === handler) this.#onPress = undefined;
    };
  }

  /** Sends the stroke releases to `handler` until the returned call. */
  handleRelease(handler: (targets: PaintPressTarget[]) => Promise<void> | void) {
    this.#onRelease = handler;
    return () => {
      if (this.#onRelease === handler) this.#onRelease = undefined;
    };
  }

  /** Sends hover hits to `handler` (the brush cursor's point) until the returned call. */
  handleHover(handler: (target: PaintPressTarget | null) => void) {
    this.#onHover = handler;
    return () => {
      if (this.#onHover === handler) this.#onHover = undefined;
    };
  }

  /** The timestamp of the drawn painting of volume `volume` of object `object` on `channel`, 0 when none is drawn. */
  timestamp(object: number, volume: number, channel: PaintToolChannel) {
    return this.#painted.get(key(channel, object, volume))?.timestamp ?? 0;
  }

  /** Draws `facets` on volume `volume` of object `object` for `channel`; its own mesh draws when they have no leaves or are `null`. */
  set(object: number, volume: number, channel: PaintToolChannel, facets: PaintedFacets | null) {
    const id = key(channel, object, volume);
    this.#painted.get(id)?.geometry?.dispose();
    if (facets) {
      const geometry = facets.positions.length ? new THREE.BufferGeometry() : undefined;
      geometry?.setAttribute("position", new THREE.BufferAttribute(facets.positions, 3));
      geometry?.computeVertexNormals();
      let start = 0;
      facets.counts.forEach((count, state) => {
        if (count) geometry?.addGroup(start * 3, count * 3, state);
        start += count;
      });
      this.#painted.set(id, { timestamp: facets.timestamp, geometry });
    } else {
      this.#painted.delete(id);
    }
    this.changed();
  }

  /** The painted geometry of the model mesh `mesh` on the active channel. */
  geometry(mesh: THREE.Mesh) {
    return this.#painted.get(key(this.#active, mesh.userData.objectId as number, mesh.userData.volumeId as number))
      ?.geometry;
  }

  attach(
    canvas: HTMLCanvasElement,
    camera: THREE.Camera,
    selected: () => THREE.Object3D | undefined,
    signal: AbortSignal,
    constrain?: (event: PointerEvent, start: ScreenPoint) => ScreenPoint,
  ) {
    const raycaster = new THREE.Raycaster();
    const picks = (group: THREE.Object3D) =>
      group.children
        .filter((node): node is THREE.Mesh => node instanceof THREE.Mesh && node.userData.volumeType === "ModelPart")
        .map((part) => {
          const mesh = new THREE.Mesh(part.userData.baseGeometry as THREE.BufferGeometry, PICK_MATERIAL);
          mesh.matrixWorld.copy(part.matrixWorld);
          mesh.userData.part = part;
          return mesh;
        });
    const ray = (screen: ScreenPoint) => {
      const rect = canvas.getBoundingClientRect();
      raycaster.setFromCamera(
        new THREE.Vector2(
          ((screen.x - rect.left) / rect.width) * 2 - 1,
          -((screen.y - rect.top) / rect.height) * 2 + 1,
        ),
        camera,
      );
      return raycaster;
    };
    const hitAt = (partPicks: THREE.Mesh[], screen: ScreenPoint) => {
      const hit = ray(screen).intersectObjects(partPicks, false)[0];
      if (!hit) return undefined;
      const part = hit.object.userData.part as THREE.Mesh;
      const local = hit.point.applyMatrix4(part.matrixWorld.clone().invert());
      return {
        part,
        volume: part.userData.volumeId as number,
        triangle: hit.faceIndex!,
        hit: local.toArray() as [number, number, number],
        world: hit.point.toArray() as [number, number, number],
      };
    };
    const targetAt = (
      group: THREE.Object3D,
      partPicks: THREE.Mesh[],
      screen: ScreenPoint,
      button: number,
      shift: boolean,
      samples?: PaintSample[],
    ): PaintPressTarget | undefined => {
      const found = hitAt(partPicks, screen);
      if (!found) return undefined;
      const worldCamera = camera.getWorldPosition(new THREE.Vector3()).toArray() as [number, number, number];
      return {
        object: found.part.userData.objectId as number,
        volume: found.volume,
        instance: (group.userData.ref as { instance?: number } | undefined)?.instance ?? 0,
        triangle: found.triangle,
        hit: found.hit,
        world: found.world,
        erase: shift,
        button,
        camera: worldCamera,
        samples,
      };
    };
    let stroke: Stroke | undefined;
    const sampleScreens = (from: ScreenPoint | undefined, to: ScreenPoint): ScreenPoint[] => {
      const positions: ScreenPoint[] = [to];
      if (!from) return positions;
      const distance = Math.hypot(to.x - from.x, to.y - from.y);
      const count = Math.floor(distance / 1.0);
      if (count > 0) {
        const dx = (from.x - to.x) / (count + 1);
        const dy = (from.y - to.y) / (count + 1);
        for (let index = 1; index <= count; index += 1) {
          positions.push({ x: to.x + index * dx, y: to.y + index * dy });
        }
        positions.push(from);
      }
      return positions;
    };
    /** Sends the newest position of `active` to the engine. */
    const step = async (active: Stroke) => {
      const next = active.latest;
      active.latest = undefined;
      const group = selected();
      if (!next || !group) return;
      const partPicks = picks(group);
      const hits: PaintSample[] = [];
      for (const screen of sampleScreens(active.lastProcessedScreen, next.screen)) {
        const found = hitAt(partPicks, screen);
        if (!found) break;
        hits.push({ volume: found.volume, triangle: found.triangle, hit: found.hit });
      }
      active.lastProcessedScreen = hits.length > 0 ? next.screen : undefined;
      if (hits.length === 0) return;
      const target = targetAt(group, partPicks, next.screen, active.button, next.shift, hits)!;
      active.touched.set(`${target.object}:${target.volume}`, target);
      await this.#onPress?.(target);
    };
    /** While the engine works on one position, only the newest of the later ones is kept. */
    const pump = async (active: Stroke) => {
      if (active.pumping) return;
      active.pumping = true;
      while (active.latest) await step(active);
      active.pumping = false;
    };
    canvas.addEventListener(
      "pointerdown",
      (event) => {
        if (!this.#onPress || (event.button !== 0 && event.button !== 2)) return;
        // Color Painting's right button passes through (`get_right_button_state_type() == -1`).
        if (event.button === 2 && this.#active === "color") return;
        const group = selected();
        if (!group) return;
        if (!hitAt(picks(group), { x: event.clientX, y: event.clientY })) return;
        event.preventDefault();
        event.stopImmediatePropagation();
        stroke = {
          pointerId: event.pointerId,
          button: event.button,
          latest: { screen: { x: event.clientX, y: event.clientY }, shift: event.shiftKey },
          touched: new Map(),
          pumping: false,
        };
        void pump(stroke);
      },
      { capture: true, signal },
    );
    const move = (event: PointerEvent) => {
      if (stroke && event.pointerId === stroke.pointerId) {
        if ((stroke.button === 0 && !(event.buttons & 1)) || (stroke.button === 2 && !(event.buttons & 2))) return;
        const group = selected();
        if (!group) return;
        const at = constrain?.(event, { x: event.clientX, y: event.clientY }) ?? {
          x: event.clientX,
          y: event.clientY,
        };
        stroke.latest = { screen: at, shift: event.shiftKey };
        void pump(stroke);
        return;
      }
      if (!stroke && this.#onHover) {
        const group = selected();
        if (!group) return;
        const target = targetAt(group, picks(group), { x: event.clientX, y: event.clientY }, 0, event.shiftKey);
        this.#onHover(target ?? null);
      }
    };
    const stop = (event: PointerEvent) => {
      if (!stroke || stroke.pointerId !== event.pointerId) return;
      const active = stroke;
      stroke = undefined;
      // The original ends a stroke inside its mouse event (`GLGizmoPainterBase.cpp:603-860`). The last position and the
      // release are sent at once, so the engine gets them before anything the user does next.
      void step(active);
      const targets = [...active.touched.values()].map((target) => ({
        ...target,
        button: active.button,
        erase: event.shiftKey,
      }));
      if (targets.length > 0) void this.#onRelease?.(targets);
    };
    const leave = () => {
      if (stroke) {
        stroke.lastProcessedScreen = undefined;
        stroke.latest = undefined;
      }
      this.#onHover?.(null);
    };
    canvas.addEventListener("pointerleave", leave, { signal });
    window.addEventListener("pointermove", move, { signal });
    window.addEventListener("pointerup", stop, { signal });
    window.addEventListener("pointercancel", stop, { signal });
    signal.addEventListener("abort", () => {
      stroke = undefined;
      this.#onHover?.(null);
    });
  }
}
