import * as THREE from "three";
import { THUMB_VERTEX, thumbFragment } from "./platePictureShaders";

/** `smooth_sphere(32, 1)` (`GLModel.cpp:1293-1348`) split by the sign of x*y*z of each triangle's centre. */
function sphereOctants(): [THREE.BufferGeometry, THREE.BufferGeometry] {
  const resolution = 32;
  const sectorStep = (2 * Math.PI) / resolution;
  const stackStep = Math.PI / resolution;
  const vertices: [number, number, number, number, number, number][] = [];
  for (let i = 0; i <= resolution; i++) {
    const stackAngle = 0.5 * Math.PI - stackStep * i;
    const xy = Math.cos(stackAngle);
    const z = Math.sin(stackAngle);
    if (i === 0 || i === resolution) {
      const length = Math.hypot(xy, 0, z);
      vertices.push([xy, 0, z, xy / length, 0, z / length]);
    } else {
      for (let j = 0; j < resolution; j++) {
        const sectorAngle = sectorStep * j;
        const x = xy * Math.cos(sectorAngle);
        const y = xy * Math.sin(sectorAngle);
        const length = Math.hypot(x, y, z);
        vertices.push([x, y, z, x / length, y / length, z / length]);
      }
    }
  }
  const triangles: [number, number, number][] = [];
  for (let i = 0; i < resolution; i++) {
    let k1 = i === 0 ? 0 : 1 + (i - 1) * resolution;
    const k1First = k1;
    let k2 = i === 0 ? 1 : k1 + resolution;
    const k2First = k2;
    for (let j = 0; j < resolution; j++) {
      let k1Next = k1;
      let k2Next = k2;
      if (i !== 0) {
        k1Next = j + 1 === resolution ? k1First : k1 + 1;
        triangles.push([k1, k2, k1Next]);
      }
      if (i + 1 !== resolution) {
        k2Next = j + 1 === resolution ? k2First : k2 + 1;
        triangles.push([k1Next, k2, k2Next]);
      }
      k1 = k1Next;
      k2 = k2Next;
    }
  }
  const split: [number[], number[]] = [[], []];
  for (const [a, b, c] of triangles) {
    const sum = [0, 1, 2].map((axis) => vertices[a][axis] + vertices[b][axis] + vertices[c][axis]);
    split[sum[0] * sum[1] * sum[2] > 0 ? 0 : 1].push(a, b, c);
  }
  const build = (indices: number[]) => {
    const positions = new Float32Array(vertices.length * 3);
    const normals = new Float32Array(vertices.length * 3);
    vertices.forEach(([x, y, z, nx, ny, nz], index) => {
      positions.set([x, y, z], index * 3);
      normals.set([nx, ny, nz], index * 3);
    });
    const geometry = new THREE.BufferGeometry();
    geometry.setAttribute("position", new THREE.BufferAttribute(positions, 3));
    geometry.setAttribute("normal", new THREE.BufferAttribute(normals, 3));
    geometry.setIndex(indices);
    return geometry;
  };
  return [build(split[0]), build(split[1])];
}

export type OctantSpheres = [THREE.BufferGeometry, THREE.BufferGeometry];

export function buildOctantSpheres(): OctantSpheres {
  return sphereOctants();
}

/** `gouraud_light` material for one octant colour and set alpha (`GLCanvas3D.cpp:1228-1234`). */
export function markerMaterial(color: readonly [number, number, number], alpha: number): THREE.ShaderMaterial {
  return new THREE.ShaderMaterial({
    vertexShader: THUMB_VERTEX,
    fragmentShader: thumbFragment(false),
    uniforms: {
      volumeWorldMatrix: { value: new THREE.Matrix4() },
      uniformColor: { value: new THREE.Vector4(color[0], color[1], color[2], alpha) },
      banLight: { value: false },
      emissionFactor: { value: 0.1 },
    },
    side: THREE.FrontSide,
    transparent: true,
    depthTest: false,
    depthWrite: false,
  });
}

/** Marker kind colours (`GLCanvas3D.cpp:1229-1234`). */
export const MARKER_COLORS: readonly (readonly [
  readonly [number, number, number],
  readonly [number, number, number],
])[] = [
  [
    [0.1, 0.1, 0.1],
    [1, 1, 1],
  ],
  [
    [0x5a / 255, 0x9b / 255, 0xd4 / 255],
    [1, 1, 1],
  ],
  [
    [0, 0.6, 0],
    [0.1, 0.1, 0.1],
  ],
  [
    [0.7, 0, 0],
    [1, 1, 0],
  ],
];
