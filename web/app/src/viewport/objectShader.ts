import * as THREE from "three";

/** A colour in the original's display space: the values the 140 shaders write unchanged. */
export type Rgba = [red: number, green: number, blue: number, alpha: number];

/** `print_volume` uniforms (`GLCanvas3D.cpp:9719-9745`, `3DScene.cpp:1288-1331`). */
export interface PrintVolume {
  type: 0 | 1 | 2;
  xy: [number, number, number, number];
  z: [number, number];
  heights: [number, number] | null;
}

export const NO_PRINT_VOLUME: PrintVolume = { type: 2, xy: [0, 0, 0, 0], z: [0, 0], heights: null };

/** Shared object-shader clipping inputs (`gouraud.ts`, `phong.ts`). */
export const OBJECT_CLIPPING_VERTEX_PARS = "#include <clipping_planes_pars_vertex>";
export const OBJECT_CLIPPING_VERTEX = "#include <clipping_planes_vertex>";
export const OBJECT_CLIPPING_FRAGMENT_PARS = "#include <clipping_planes_pars_fragment>";
export const OBJECT_CLIPPING_FRAGMENT = "#include <clipping_planes_fragment>";

/** Slope and print-volume uniforms shared by the Gouraud and Phong materials. */
export const OBJECT_SURFACE_UNIFORMS = `
uniform vec4 uniformColor;
uniform bool uUseCutColours;
uniform vec4 uCutPlane;
uniform vec3 uCutUpper;
uniform vec3 uCutLower;
uniform bool slopeActive;
uniform float slopeNormalZ;
uniform int printVolumeType;
uniform vec4 printVolumeXY;
uniform vec2 printVolumeZ;
uniform bool printVolumeEnabled;
const vec3 LightRed = vec3(0.78, 0.0, 0.0);
const vec3 LightBlue = vec3(0.73, 1.0, 1.0);
const float EPSILON = 0.0001;

// gouraud.fs:254-280 and phong.fs:321-345: slope highlight (alpha 0.8) then
// print-volume darkening, shared so both shaders and the outline agree.
vec4 objectSurfaceColor(vec3 worldPos, float worldNormalZ) {
  vec4 color = uniformColor;
  if (slopeActive) {
    if (worldPos.z < 0.1 && worldPos.z > -0.1) {
      color.rgb = LightBlue;
      color.a = 1.0;
    } else if (worldNormalZ < slopeNormalZ - EPSILON) {
      color.rgb = color.rgb * 0.5 + LightRed * 0.5;
      color.a = 1.0;
    }
  }
  vec3 pvCheckMin = vec3(0.0);
  vec3 pvCheckMax = vec3(0.0);
  if (printVolumeEnabled && printVolumeType == 0) {
    pvCheckMin = worldPos - vec3(printVolumeXY.x, printVolumeXY.y, printVolumeZ.x);
    pvCheckMax = worldPos - vec3(printVolumeXY.z, printVolumeXY.w, printVolumeZ.y);
  } else if (printVolumeEnabled && printVolumeType == 1) {
    float deltaRadius = printVolumeXY.z - distance(worldPos.xy, printVolumeXY.xy);
    pvCheckMin = vec3(deltaRadius, 0.0, worldPos.z - printVolumeZ.x);
    pvCheckMax = vec3(0.0, 0.0, worldPos.z - printVolumeZ.y);
  }
  if (any(lessThan(pvCheckMin, vec3(0.0))) || any(greaterThan(pvCheckMax, vec3(0.0))))
    color.rgb = mix(color.rgb, vec3(0.0), 0.3333);
  return color;
}
`;

/** Premultiplied translucent-filament material (`3DScene.cpp:1245-1255`, `gouraud.fs:231-237`, `phong.fs:105-111`). */
export const TRANSLUCENT_UNIFORMS = `
uniform bool translucentFilament;
uniform bool translucentGloss;
vec4 translucentFilamentColor(vec3 diffuse, float alpha, vec3 highlight, float cosView) {
  float a = 1.0 - pow(1.0 - alpha, 2.0 * 0.9 / 0.4 / max(cosView, 0.25));
  return vec4(diffuse * a + highlight, a);
}
`;

/** `gouraud.vs/.fs`, `phong.fs`, `printbed_shadow.fs`: shadow and Static light inputs. */
export interface ShadowUniforms {
  shadowMap: { value: THREE.Texture | null };
  shadowLightVP: { value: THREE.Matrix4 };
  shadowIntensity: { value: number };
  shadowMapTexel: { value: number };
  useStaticLight: { value: boolean };
  staticLightDir: { value: THREE.Vector3 };
}

export function shadowUniforms(): ShadowUniforms {
  return {
    shadowMap: { value: null },
    shadowLightVP: { value: new THREE.Matrix4() },
    shadowIntensity: { value: 0 },
    shadowMapTexel: { value: 1 / 2048 },
    useStaticLight: { value: false },
    staticLightDir: { value: new THREE.Vector3(-0.4574957, 0.4574957, 0.7624929) },
  };
}

export const STATIC_LIGHT_UNIFORMS = `
#ifdef USE_SHADOWS
uniform bool useStaticLight;
uniform vec3 staticLightDir;
vec3 topLightDir() { return useStaticLight ? staticLightDir : LIGHT_TOP_DIR; }
#else
vec3 topLightDir() { return LIGHT_TOP_DIR; }
#endif
`;

/** `shadow_shade()` (`phong.fs:260-285`, `gouraud.fs:202-229`): 5x5 PCF, slope bias and intensity. */
export const SHADOW_UNIFORMS = `
${STATIC_LIGHT_UNIFORMS}
#ifdef USE_SHADOWS
uniform sampler2D shadowMap;
uniform mat4 shadowLightVP;
uniform float shadowIntensity;
uniform float shadowMapTexel;
float shadowSample(vec2 uv) {
  if (any(lessThan(uv, vec2(0.0))) || any(greaterThan(uv, vec2(1.0)))) return 1.0;
  return texture2D(shadowMap, uv).r;
}
float shadowShade(vec3 worldPos, vec3 eyeNormal) {
  if (shadowIntensity <= 0.0) return 1.0;
  vec4 lp = shadowLightVP * vec4(worldPos, 1.0);
  vec3 proj = lp.xyz / lp.w;
  proj = proj * 0.5 + 0.5;
  if (proj.z > 1.0) return 1.0;
  float NdotL = dot(normalize(eyeNormal), topLightDir());
  float bias = mix(0.0004, 0.004, clamp(1.0 - NdotL, 0.0, 1.0));
  float sum = 0.0;
  for (int x = -2; x <= 2; ++x) {
    for (int y = -2; y <= 2; ++y) {
      float closest = shadowSample(proj.xy + vec2(float(x), float(y)) * shadowMapTexel);
      sum += (proj.z - bias > closest) ? 1.0 : 0.0;
    }
  }
  return 1.0 - shadowIntensity * (sum / 25.0);
}
#else
float shadowShade(vec3 worldPos, vec3 eyeNormal) { return 1.0; }
#endif
`;

export function objectUniforms(color: Rgba, translucent: boolean, gloss: boolean, shadow: ShadowUniforms) {
  return {
    ...shadow,
    uniformColor: { value: new THREE.Vector4(...color) },
    uUseCutColours: { value: false },
    uCutPlane: { value: new THREE.Vector4(0, 0, 1, 0) },
    uCutUpper: { value: new THREE.Vector3(0, 1, 1) },
    uCutLower: { value: new THREE.Vector3(1, 0, 1) },
    worldNormalMatrix: { value: new THREE.Matrix3() },
    slopeActive: { value: false },
    slopeNormalZ: { value: -Math.SQRT1_2 },
    printVolumeType: { value: NO_PRINT_VOLUME.type },
    printVolumeXY: { value: new THREE.Vector4(...NO_PRINT_VOLUME.xy) },
    printVolumeZ: { value: new THREE.Vector2(...NO_PRINT_VOLUME.z) },
    printVolumeEnabled: { value: false },
    extruderPrintableHeights: { value: new THREE.Vector3(0, 0, 0) },
    translucentFilament: { value: translucent },
    translucentGloss: { value: gloss },
  };
}

/** `3DScene.cpp:1352-1355`: premultiplied blending for translucent filaments, plain alpha otherwise. */
export function objectBlending(transparent: boolean, translucent: boolean) {
  if (!transparent) return { transparent: false, blending: THREE.NoBlending };
  if (translucent)
    return {
      transparent: true,
      blending: THREE.CustomBlending,
      blendSrc: THREE.OneFactor,
      blendDst: THREE.OneMinusSrcAlphaFactor,
      blendEquation: THREE.AddEquation,
    };
  return { transparent: true, blending: THREE.NormalBlending };
}
