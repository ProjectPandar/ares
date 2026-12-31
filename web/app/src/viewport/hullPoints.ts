import * as THREE from "three";
import { ConvexHull } from "three/addons/math/ConvexHull.js";

const cache = new WeakMap<THREE.BufferGeometry, THREE.Vector3[]>();

/**
 * Convex hull vertices of a mesh in its local frame (`GLVolume::convex_hull`,
 * `GLVolume::transformed_convex_hull_bounding_box`, `3DScene.cpp:488-493`), computed once per
 * geometry; selection boxes and drag previews transform these instead of every mesh vertex.
 */
export function hullVertices(mesh: THREE.Mesh): readonly THREE.Vector3[] {
  const geometry = mesh.geometry as THREE.BufferGeometry;
  const cached = cache.get(geometry);
  if (cached) return cached;
  const positions = geometry.getAttribute("position") as THREE.BufferAttribute | undefined;
  if (!positions) return [];
  const points: THREE.Vector3[] = [];
  for (let index = 0; index < positions.count; index++)
    points.push(new THREE.Vector3().fromBufferAttribute(positions, index));
  const hull = points.length >= 4 ? new ConvexHull().setFromPoints(points) : null;
  if (!hull || hull.faces.length === 0) {
    cache.set(geometry, points);
    return points;
  }
  const vertices = new Set<THREE.Vector3>();
  for (const face of hull.faces) {
    let edge = face.edge;
    do {
      vertices.add(edge.head().point);
      edge = edge.next;
    } while (edge !== face.edge);
  }
  const result = [...vertices];
  cache.set(geometry, result);
  return result;
}

/** Hull vertices transformed by the mesh's current world matrix. */
export function hullWorldPoints(mesh: THREE.Mesh): THREE.Vector3[] {
  mesh.updateWorldMatrix(true, false);
  return hullVertices(mesh).map((point) => point.clone().applyMatrix4(mesh.matrixWorld));
}

/** Model-part hull vertices in `group`'s local frame, from the cached per-geometry hulls. */
export function groupModelPartHull(group: THREE.Object3D): THREE.Vector3[] {
  const points: THREE.Vector3[] = [];
  const toGroup = new THREE.Matrix4().copy(group.matrixWorld).invert();
  const local = new THREE.Matrix4();
  group.traverse((node) => {
    if (!(node instanceof THREE.Mesh) || node.userData.volumeType !== "ModelPart") return;
    local.multiplyMatrices(toGroup, node.matrixWorld);
    for (const vertex of hullVertices(node)) points.push(vertex.clone().applyMatrix4(local));
  });
  return points;
}

/** Lowest and highest world z of the group's model parts from the cached hulls. */
export function groupModelPartRange(group: THREE.Object3D): [number, number] {
  let min = Infinity;
  let max = -Infinity;
  group.updateWorldMatrix(true, true);
  const point = new THREE.Vector3();
  group.traverse((node) => {
    if (!(node instanceof THREE.Mesh) || node.userData.volumeType !== "ModelPart") return;
    for (const vertex of hullVertices(node)) {
      point.copy(vertex).applyMatrix4(node.matrixWorld);
      min = Math.min(min, point.z);
      max = Math.max(max, point.z);
    }
  });
  if (!Number.isFinite(min)) {
    const z = group.matrix.elements[14];
    return [z, z];
  }
  return [min, max];
}
