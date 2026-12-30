import { expect, test } from "bun:test";
import * as THREE from "three";
import { LayerRangeHints } from "../app/src/viewport/layerRangeHints.ts";

const SOLID = [0, 174 / 255, 66 / 255];
const TRANSPARENT = [0.8, 0.8, 0.8];
const box = new THREE.Box3(new THREE.Vector3(0, 0, 0), new THREE.Vector3(10, 10, 20));

function camera(z) {
  const value = new THREE.PerspectiveCamera();
  value.position.set(0, 0, z);
  value.lookAt(0, 0, 0);
  value.updateMatrixWorld();
  return value;
}

function expectColor(actual, expected) {
  for (let index = 0; index < 3; index++) expect(actual[index]).toBeCloseTo(expected[index], 6);
}

for (const [view, z, order] of [
  ["above", 100, [5, 15]],
  ["below", -100, [15, 5]],
]) {
  for (const type of ["min", "max", "none"]) {
    test(`${type} hint from ${view}: solid bound colour and camera draw order`, () => {
      const scene = new THREE.Scene();
      const hints = new LayerRangeHints(scene);
      hints.set({ min: 5, max: 15, type }, box);
      hints.updateCamera(camera(z));
      const planes = hints.planes();
      expect(planes.map((plane) => plane.z)).toEqual([5, 15]);
      const min = planes.find((plane) => plane.z === 5);
      const max = planes.find((plane) => plane.z === 15);
      expectColor(min.color, type === "min" ? SOLID : TRANSPARENT);
      expectColor(max.color, type === "max" ? SOLID : TRANSPARENT);
      expect(min.transparent).toBe(type !== "min");
      expect(max.transparent).toBe(type !== "max");
      expect(min.opacity).toBe(type === "min" ? 1 : 0.5);
      expect(max.opacity).toBe(type === "max" ? 1 : 0.5);
      expect(planes.toSorted((left, right) => left.renderOrder - right.renderOrder).map((plane) => plane.z)).toEqual(
        order,
      );
      hints.dispose();
    });
  }
}
