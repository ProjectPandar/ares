import { expect, test } from "bun:test";
import * as THREE from "three";
import { buildPlates } from "../app/src/viewport/bed.ts";

/** `Bed3D::set_shape` (`3DBed.cpp:348-352` at v2.5.5): 0.1 times the short plate edge. */
test("bed axes use 0.1 times the short plate edge, not the longest edge or height", () => {
  const materials = {
    bed: new THREE.MeshBasicMaterial(),
    gridMinor: new THREE.LineBasicMaterial(),
    gridMajor: new THREE.LineBasicMaterial(),
    outline: new THREE.LineBasicMaterial(),
    current: new THREE.LineBasicMaterial(),
    axes: [new THREE.MeshBasicMaterial(), new THREE.MeshBasicMaterial(), new THREE.MeshBasicMaterial()],
  };
  const shape = {
    polygon: [
      [0, 0],
      [300, 0],
      [300, 200],
      [0, 200],
    ],
    height: 350,
  };
  const plates = buildPlates(shape, [[0, 0]], 0, materials);
  const axes = plates.children.at(-1);
  const stem = axes.children[0];
  expect(stem.geometry.parameters.height).toBeCloseTo(20, 9);
});
