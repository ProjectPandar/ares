import type { TextureLayerJson } from "@ares-slicer/wasm";
import * as THREE from "three";

export interface TextureFastHeight {
  width: number;
  height: number;
  data: Uint8Array;
  center?: [number, number, number];
  axis?: [number, number, number];
}

/** The active layer's Fast-preview parameters and its height upload. */
export interface TextureFastLayer {
  layer: TextureLayerJson;
  height: TextureFastHeight | null;
}

export interface TextureFastMaterial {
  material: THREE.MeshStandardMaterial;
  texture: THREE.DataTexture;
  update(mesh: THREE.Mesh): void;
  dispose(): void;
}

const PARALLAX_STEPS = 24;

const COMMON = /* glsl */ `
uniform sampler2D uHeightMap;
uniform vec2 uHeightTexel;
uniform float uDepthMm;
uniform float uTilingScale;
uniform float uTexAspect;
uniform float uRotationRad;
uniform vec2 uUvOffset;
uniform float uInvert;
uniform float uMidlevel;
uniform float uTileEnabled;
uniform float uMirrored;
uniform int uProjectionMode;
uniform vec3 uPatchCenter;
uniform vec3 uPatchAxis;
uniform vec3 uAnchor;
varying vec3 vTextureWorldPos;
varying float vTextureWeight;

float boxFaceSign(float n) { return n >= 0.0 ? 1.0 : -1.0; }

void cylinderFrame(out vec3 up, out vec3 right, out vec3 fwd) {
  up = (length(uPatchAxis) > 1e-8) ? normalize(uPatchAxis) : vec3(0.0, 0.0, 1.0);
  vec3 arbitrary = (abs(up.z) < 0.9) ? vec3(0.0, 0.0, 1.0) : vec3(1.0, 0.0, 0.0);
  right = normalize(cross(up, arbitrary));
  fwd = normalize(cross(up, right));
}

vec2 projectionRaw(vec3 p, vec3 n) {
  if (uProjectionMode == 1) {
    vec3 up, right, fwd;
    cylinderFrame(up, right, fwd);
    vec3 rel = p - uPatchCenter;
    float x = dot(rel, right);
    float y = dot(rel, fwd);
    return vec2(atan(y, x) * sqrt(x * x + y * y), -dot(rel, up));
  }
  if (uProjectionMode == 2) {
    vec3 rel = p - uPatchCenter;
    float radius = length(rel);
    if (radius < 1e-8) return vec2(0.0);
    vec3 dir = rel / radius;
    return vec2(atan(dir.y, dir.x), -asin(clamp(dir.z, -1.0, 1.0))) * radius;
  }
  vec3 an = abs(n);
  if (an.x >= an.y && an.x >= an.z) return vec2(boxFaceSign(n.x) * p.y, -p.z);
  if (an.y >= an.x && an.y >= an.z) return vec2(-boxFaceSign(n.y) * p.x, -p.z);
  return vec2(boxFaceSign(n.z) * p.x, -p.y);
}

void projectionAxes(vec3 p, vec3 n, out vec3 t, out vec3 b, out vec2 unitsPerMm) {
  unitsPerMm = vec2(1.0, 1.0);
  if (uProjectionMode == 1) {
    vec3 up, right, fwd;
    cylinderFrame(up, right, fwd);
    vec3 rel = p - uPatchCenter;
    vec2 xy = vec2(dot(rel, right), dot(rel, fwd));
    float r = length(xy);
    t = (r > 1e-6) ? (fwd * xy.x - right * xy.y) / r : right;
    b = -up;
    return;
  }
  if (uProjectionMode == 2) {
    vec3 rel = p - uPatchCenter;
    float r = length(rel);
    vec3 dir = (r > 1e-8) ? rel / r : vec3(0.0, 0.0, 1.0);
    float c = length(dir.xy);
    t = (c > 1e-6) ? vec3(-dir.y, dir.x, 0.0) / c : vec3(1.0, 0.0, 0.0);
    b = -cross(dir, t);
    unitsPerMm = vec2(1.0 / max(c, 1e-3), 1.0);
    return;
  }
  vec3 an = abs(n);
  if (an.x >= an.y && an.x >= an.z) {
    t = vec3(0.0, boxFaceSign(n.x), 0.0);
    b = vec3(0.0, 0.0, -1.0);
  } else if (an.y >= an.x && an.y >= an.z) {
    t = vec3(-boxFaceSign(n.y), 0.0, 0.0);
    b = vec3(0.0, 0.0, -1.0);
  } else {
    t = vec3(boxFaceSign(n.z), 0.0, 0.0);
    b = vec3(0.0, -1.0, 0.0);
  }
}

vec2 projectUv(vec3 p, vec3 n) {
  vec2 planar = projectionRaw(p, n);
  planar *= (uTilingScale > 1e-6) ? (1.0 / uTilingScale) : 1.0;
  float cs = cos(uRotationRad);
  float sn = sin(uRotationRad);
  vec2 r = vec2(planar.x * cs - planar.y * sn, planar.x * sn + planar.y * cs);
  r.y *= uTexAspect;
  return r + uUvOffset;
}

float sampleHeight(vec2 uv) {
  if (uTileEnabled < 0.5 && (uv.x < 0.0 || uv.x >= 1.0 || uv.y < 0.0 || uv.y >= 1.0)) return 0.0;
  return textureLod(uHeightMap, uv, 0.0).r;
}
`;

const PERTURB = /* glsl */ `
  {
    vec3 textureNormal = normalize(cross(dFdx(vTextureWorldPos), dFdy(vTextureWorldPos)));
    if (uMirrored > 0.5) textureNormal = -textureNormal;
    if (vTextureWeight > 0.0) {
      vec3 texPos = vTextureWorldPos - uAnchor;
      vec3 t, b;
      vec2 unitsPerMm;
      projectionAxes(texPos, textureNormal, t, b, unitsPerMm);
      float weight = clamp(vTextureWeight, 0.0, 1.0);
      float amp = (uInvert > 0.5 ? -1.0 : 1.0) * uDepthMm * weight;
      vec3 viewDir = normalize(cameraPosition - vTextureWorldPos);
      float vDotN = dot(viewDir, textureNormal);
      vec2 uv = projectUv(texPos, textureNormal);
      float hEndA = amp * (0.0 - uMidlevel);
      float hEndB = amp * (1.0 - uMidlevel);
      float hHi = max(hEndA, hEndB);
      float hLo = min(hEndA, hEndB);
      float sweep = length(viewDir - textureNormal * vDotN) * (hHi - hLo) / max(vDotN, 1e-4);
      if (vDotN > 0.05 && sweep > 0.5 * uTilingScale * uHeightTexel.x) {
        float s = hHi / vDotN;
        float ds = (hHi - hLo) / (vDotN * float(${PARALLAX_STEPS}));
        vec2 prevUv = projectUv(texPos + viewDir * s, textureNormal);
        float prevGap = hHi - amp * (sampleHeight(prevUv) - uMidlevel);
        for (int i = 0; i < ${PARALLAX_STEPS}; ++i) {
          s -= ds;
          vec2 curUv = projectUv(texPos + viewDir * s, textureNormal);
          float gap = s * vDotN - amp * (sampleHeight(curUv) - uMidlevel);
          if (gap <= 0.0) {
            uv = mix(prevUv, curUv, clamp(prevGap / max(prevGap - gap, 1e-6), 0.0, 1.0));
            break;
          }
          prevUv = curUv;
          prevGap = gap;
        }
      }
      float hL = sampleHeight(uv - vec2(uHeightTexel.x, 0.0));
      float hR = sampleHeight(uv + vec2(uHeightTexel.x, 0.0));
      float hD = sampleHeight(uv - vec2(0.0, uHeightTexel.y));
      float hU = sampleHeight(uv + vec2(0.0, uHeightTexel.y));
      vec2 dhDuv = vec2((hR - hL) / (2.0 * uHeightTexel.x), (hU - hD) / (2.0 * uHeightTexel.y));
      float invTiling = (uTilingScale > 1e-6) ? (1.0 / uTilingScale) : 1.0;
      float amplitude = (uInvert > 0.5 ? -1.0 : 1.0) * uDepthMm * invTiling * weight;
      float cs = cos(uRotationRad);
      float sn = sin(uRotationRad);
      vec2 g = vec2(dhDuv.x, dhDuv.y * uTexAspect);
      vec2 slope = amplitude * vec2(g.x * cs + g.y * sn, -g.x * sn + g.y * cs) * unitsPerMm;
      vec3 gradient = slope.x * t + slope.y * b;
      gradient -= textureNormal * dot(textureNormal, gradient);
      textureNormal = normalize(textureNormal - gradient);
    }
    normal = normalize(mat3(viewMatrix) * textureNormal);
  }
`;

/** The Fast preview: the original texture_displacement_shaded bump shader as a MeshStandardMaterial patch. */
export function createTextureFastMaterial(fast: TextureFastLayer): TextureFastMaterial | null {
  const { layer, height } = fast;
  if (!height || height.width <= 0 || height.height <= 0) return null;
  const texture = new THREE.DataTexture(height.data, height.width, height.height, THREE.RGBAFormat);
  texture.wrapS = !layer.tile_enabled
    ? THREE.ClampToEdgeWrapping
    : layer.tile_method === 1
      ? THREE.MirroredRepeatWrapping
      : THREE.RepeatWrapping;
  texture.wrapT = texture.wrapS;
  texture.magFilter = THREE.LinearFilter;
  texture.minFilter = THREE.LinearFilter;
  texture.generateMipmaps = false;
  texture.flipY = false;
  texture.needsUpdate = true;
  const uniforms = {
    uHeightMap: { value: texture },
    uHeightTexel: { value: new THREE.Vector2(1 / height.width, 1 / height.height) },
    uDepthMm: { value: layer.depth_mm },
    uTilingScale: { value: layer.tiling_scale },
    uTexAspect: { value: height.width / height.height },
    uRotationRad: { value: (layer.rotation_deg * Math.PI) / 180 },
    uUvOffset: { value: new THREE.Vector2(layer.offset[0], layer.offset[1]) },
    uInvert: { value: layer.invert ? 1 : 0 },
    uMidlevel: { value: layer.midlevel },
    uTileEnabled: { value: layer.tile_enabled ? 1 : 0 },
    uMirrored: { value: 0 },
    uProjectionMode: { value: layer.projection_method <= 2 ? layer.projection_method : 0 },
    uPatchCenter: { value: new THREE.Vector3(...(height.center ?? [0, 0, 0])) },
    uPatchAxis: { value: new THREE.Vector3(...(height.axis ?? [0, 0, 1])) },
    uAnchor: { value: new THREE.Vector3() },
  };
  const material = new THREE.MeshStandardMaterial({
    color: new THREE.Color(0.8, 0.8, 0.8),
    roughness: 0.75,
    metalness: 0.05,
    flatShading: true,
    side: THREE.DoubleSide,
  });
  material.customProgramCacheKey = () => "texture-displacement-fast-v1";
  material.onBeforeCompile = (shader) => {
    Object.assign(shader.uniforms, uniforms);
    shader.vertexShader = shader.vertexShader
      .replace(
        "#include <common>",
        "#include <common>\nattribute float aTextureWeight;\nvarying vec3 vTextureWorldPos;\nvarying float vTextureWeight;",
      )
      .replace(
        "#include <begin_vertex>",
        "#include <begin_vertex>\nvTextureWorldPos = (modelMatrix * vec4(transformed, 1.0)).xyz;\nvTextureWeight = aTextureWeight;",
      );
    shader.fragmentShader = shader.fragmentShader
      .replace("#include <common>", `#include <common>\n${COMMON}`)
      .replace("#include <normal_fragment_maps>", `#include <normal_fragment_maps>\n${PERTURB}`);
  };
  const update = (mesh: THREE.Mesh) => {
    mesh.updateWorldMatrix(true, false);
    const elements = mesh.matrixWorld.elements;
    uniforms.uAnchor.value.set(elements[12], elements[13], elements[14]);
    uniforms.uMirrored.value = mesh.matrixWorld.determinant() < 0 ? 1 : 0;
  };
  return {
    material,
    texture,
    update,
    dispose() {
      texture.dispose();
      material.dispose();
    },
  };
}
