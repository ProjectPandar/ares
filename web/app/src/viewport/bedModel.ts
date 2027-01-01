import * as THREE from "three";
import { STLLoader } from "three/addons/loaders/STLLoader.js";

/** One loaded bed STL: the file key, its name and the parsed mesh. */
export type BedModelAsset = {
  key: string;
  file: string;
  geometry: THREE.BufferGeometry;
};

/**
 * `Bed3D::update_model_offset` (`3DBed.cpp:645-658`): centre of the bed's
 * bounding box, the `bbl-3dp-` half-bed correction, and z = -0.41 + GROUND_Z.
 */
export function bedModelOffset(polygon: readonly (readonly [number, number])[], file: string) {
  const xs = polygon.map(([x]) => x);
  const ys = polygon.map(([, y]) => y);
  let x = (Math.min(...xs) + Math.max(...xs)) / 2;
  let y = (Math.min(...ys) + Math.max(...ys)) / 2;
  if (file.includes("bbl-3dp-") && polygon.length > 2) {
    x -= polygon[2][0] / 2;
    y -= polygon[2][1] / 2;
  }
  return [x, y, -0.41 - 0.04] as const;
}

/** Parses an STL for the bed; a broken or empty mesh returns null (flat default bed). */
export function parseBedModel(bytes: Uint8Array, file: string, key: string): BedModelAsset | null {
  try {
    const buffer = bytes.buffer.slice(bytes.byteOffset, bytes.byteOffset + bytes.byteLength) as ArrayBuffer;
    const geometry = new STLLoader().parse(buffer);
    const position = geometry.getAttribute("position");
    if (!position || position.count === 0) {
      geometry.dispose();
      return null;
    }
    if (!geometry.getAttribute("normal")) geometry.computeVertexNormals();
    geometry.computeBoundingBox();
    if (!geometry.boundingBox || geometry.boundingBox.isEmpty()) {
      geometry.dispose();
      return null;
    }
    return { key, file, geometry };
  } catch {
    return null;
  }
}

/** `hotbed.vs` / `hotbed.fs` (`resources/shaders/110`), emission_factor = 0 and no print-volume tint. */
export function bedModelMaterial(): THREE.ShaderMaterial {
  return new THREE.ShaderMaterial({
    uniforms: {
      uniform_color: { value: new THREE.Vector4(0, 0, 0, 1) },
      emission_factor: { value: 0 },
    },
    vertexShader: `
      #define INTENSITY_CORRECTION 0.6
      const vec3 LIGHT_TOP_DIR = vec3(-0.4574957, 0.4574957, 0.7624929);
      const float LIGHT_TOP_DIFFUSE = 0.8 * INTENSITY_CORRECTION;
      const float LIGHT_TOP_SPECULAR = 0.125 * INTENSITY_CORRECTION;
      const float LIGHT_TOP_SHININESS = 20.0;
      const vec3 LIGHT_FRONT_DIR = vec3(0.6985074, 0.1397015, 0.6985074);
      const float LIGHT_FRONT_DIFFUSE = 0.3 * INTENSITY_CORRECTION;
      const float INTENSITY_AMBIENT = 0.3;
      varying vec2 intensity;
      void main() {
        vec3 normal = normalize(normalMatrix * normal);
        float NdotL = max(dot(normal, LIGHT_TOP_DIR), 0.0);
        intensity.x = INTENSITY_AMBIENT + NdotL * LIGHT_TOP_DIFFUSE;
        vec4 view_pos = modelViewMatrix * vec4(position, 1.0);
        intensity.y = LIGHT_TOP_SPECULAR * pow(max(dot(-normalize(view_pos.xyz), reflect(-LIGHT_TOP_DIR, normal)), 0.0), LIGHT_TOP_SHININESS);
        NdotL = max(dot(normal, LIGHT_FRONT_DIR), 0.0);
        intensity.x += NdotL * LIGHT_FRONT_DIFFUSE;
        gl_Position = projectionMatrix * view_pos;
      }
    `,
    fragmentShader: `
      uniform vec4 uniform_color;
      uniform float emission_factor;
      varying vec2 intensity;
      void main() {
        gl_FragColor = vec4(vec3(intensity.y) + uniform_color.rgb * (intensity.x + emission_factor), uniform_color.a);
      }
    `,
    side: THREE.DoubleSide,
  });
}
