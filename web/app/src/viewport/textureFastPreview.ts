import type { TextureLayerJson } from "@ares-slicer/wasm";
import * as THREE from "three";

export interface TextureFastHeight {
  width: number;
  height: number;
  data: Uint8Array;
  center?: [number, number, number];
  axis?: [number, number, number];
  color?: { width: number; height: number; data: Uint8Array } | null;
  palette?: { rgb: [number, number, number]; lab: [number, number, number]; a: number; b: number }[];
  pureOnly?: boolean;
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
const PALETTE_MAX = 64;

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
uniform vec3 uViewRight;
uniform vec3 uViewUp;
uniform vec3 uAnchor;
uniform sampler2D uColorTex;
uniform float uHasColorTex;
uniform int uPaletteCount;
uniform float uPureOnly;
uniform float uPreferPureDe;
uniform vec3 uPaletteLab[64];
uniform vec3 uPaletteAlbedo[64];
uniform int uPaletteA[64];
uniform int uPaletteB[64];
varying vec3 vTextureWorldPos;
varying float vTextureWeight;

vec3 srgbToLab(vec3 c) {
  vec3 v = vec3(c.r > 0.04045 ? pow((c.r + 0.055) / 1.055, 2.4) : c.r / 12.92,
                c.g > 0.04045 ? pow((c.g + 0.055) / 1.055, 2.4) : c.g / 12.92,
                c.b > 0.04045 ? pow((c.b + 0.055) / 1.055, 2.4) : c.b / 12.92);
  vec3 xyz = vec3(dot(v, vec3(0.4124, 0.3576, 0.1805)) / 0.95047,
                  dot(v, vec3(0.2126, 0.7152, 0.0722)),
                  dot(v, vec3(0.0193, 0.1192, 0.9505)) / 1.08883);
  vec3 f = vec3(xyz.x > 0.008856 ? pow(xyz.x, 1.0 / 3.0) : (7.787 * xyz.x) + 16.0 / 116.0,
                xyz.y > 0.008856 ? pow(xyz.y, 1.0 / 3.0) : (7.787 * xyz.y) + 16.0 / 116.0,
                xyz.z > 0.008856 ? pow(xyz.z, 1.0 / 3.0) : (7.787 * xyz.z) + 16.0 / 116.0);
  return vec3(116.0 * f.y - 16.0, 500.0 * (f.x - f.y), 200.0 * (f.y - f.z));
}

int nearestPaletteEntry(vec3 rgb) {
  vec3 lab = srgbToLab(rgb);
  int best = 0;
  int bestPure = -1;
  float bestDistance = 1.0e20;
  float bestPureDistance = 1.0e20;
  for (int i = 0; i < 64; ++i) {
    if (i >= uPaletteCount) break;
    if (uPureOnly > 0.5 && uPaletteA[i] != uPaletteB[i]) continue;
    vec3 d = lab - uPaletteLab[i];
    float d2 = dot(d, d);
    if (uPaletteA[i] == uPaletteB[i] && d2 < bestPureDistance) {
      bestPureDistance = d2;
      bestPure = i;
    }
    if (d2 < bestDistance) {
      bestDistance = d2;
      best = i;
    }
  }
  if (bestPure >= 0 && uPaletteA[best] != uPaletteB[best] && sqrt(bestPureDistance) - sqrt(bestDistance) < uPreferPureDe)
    best = bestPure;
  return best;
}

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
  if (uProjectionMode == 4) return vec2(dot(p, uViewRight), -dot(p, uViewUp));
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
      float weight = clamp(vTextureWeight, 0.0, 1.0);
      vec2 uv;
      if (uProjectionMode == 4) {
        // From view (and later Unwrap / Model UV): surface-gradient perturbation from the planar uv,
        // without the parallax march (texture_displacement_shaded.fs:318-347).
        uv = projectUv(texPos, textureNormal);
        float h = sampleHeight(uv);
        float k = (uInvert > 0.5 ? -1.0 : 1.0) * uDepthMm * weight;
        vec3 sigmaS = dFdx(vTextureWorldPos);
        vec3 sigmaT = dFdy(vTextureWorldPos);
        vec3 R1 = cross(sigmaT, textureNormal);
        vec3 R2 = cross(textureNormal, sigmaS);
        float det = dot(sigmaS, R1);
        float dHdx = k * dFdx(h);
        float dHdy = k * dFdy(h);
        if (abs(det) > 1e-12)
          textureNormal = normalize(textureNormal - (dHdx * R1 + dHdy * R2) / det);
      } else {
        vec3 t, b;
        vec2 unitsPerMm;
        projectionAxes(texPos, textureNormal, t, b, unitsPerMm);
        float amp = (uInvert > 0.5 ? -1.0 : 1.0) * uDepthMm * weight;
        vec3 viewDir = normalize(cameraPosition - vTextureWorldPos);
        float vDotN = dot(viewDir, textureNormal);
        uv = projectUv(texPos, textureNormal);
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
      if (uPaletteCount > 0 && uHasColorTex > 0.5) {
        int best = nearestPaletteEntry(texture2D(uColorTex, uv).rgb);
        diffuseColor.rgb = uPaletteAlbedo[best];
      }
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
  let colorTexture: THREE.DataTexture | null = null;
  if (height.color && height.color.width > 0 && height.color.height > 0 && (height.palette?.length ?? 0) > 0) {
    colorTexture = new THREE.DataTexture(height.color.data, height.color.width, height.color.height, THREE.RGBAFormat);
    colorTexture.wrapS = texture.wrapS;
    colorTexture.wrapT = texture.wrapT;
    colorTexture.magFilter = THREE.LinearFilter;
    colorTexture.minFilter = THREE.LinearFilter;
    colorTexture.generateMipmaps = false;
    colorTexture.flipY = false;
    colorTexture.needsUpdate = true;
  }
  const paletteLab = Array.from({ length: PALETTE_MAX }, () => new THREE.Vector3());
  const paletteAlbedo = Array.from({ length: PALETTE_MAX }, () => new THREE.Vector3());
  const paletteA = new Int32Array(PALETTE_MAX);
  const paletteB = new Int32Array(PALETTE_MAX);
  const paletteCount = colorTexture ? Math.min(height.palette!.length, PALETTE_MAX) : 0;
  for (let i = 0; i < paletteCount; i += 1) {
    const entry = height.palette![i]!;
    paletteLab[i]!.set(...entry.lab);
    const linear = new THREE.Color().setRGB(entry.rgb[0], entry.rgb[1], entry.rgb[2], THREE.SRGBColorSpace);
    paletteAlbedo[i]!.set(linear.r, linear.g, linear.b);
    paletteA[i] = entry.a;
    paletteB[i] = entry.b;
  }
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
    uProjectionMode: {
      value:
        layer.projection_method <= 2
          ? layer.projection_method
          : layer.projection_method === 4 && layer.view_project_projective !== true
            ? 4
            : 0,
    },
    uPatchCenter: { value: new THREE.Vector3(...(height.center ?? [0, 0, 0])) },
    uPatchAxis: { value: new THREE.Vector3(...(height.axis ?? [0, 0, 1])) },
    uViewRight: { value: new THREE.Vector3(...layer.view_project_right) },
    uViewUp: { value: new THREE.Vector3(...layer.view_project_up) },
    uAnchor: { value: new THREE.Vector3() },
    uColorTex: { value: colorTexture ?? texture },
    uHasColorTex: { value: colorTexture ? 1 : 0 },
    uPaletteCount: { value: paletteCount },
    uPureOnly: { value: height.pureOnly ? 1 : 0 },
    uPreferPureDe: { value: 2.0 },
    uPaletteLab: { value: paletteLab },
    uPaletteAlbedo: { value: paletteAlbedo },
    uPaletteA: { value: paletteA },
    uPaletteB: { value: paletteB },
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
      colorTexture?.dispose();
      material.dispose();
    },
  };
}
