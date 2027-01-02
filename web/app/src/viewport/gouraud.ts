import * as THREE from "three";
import {
  OBJECT_CLIPPING_FRAGMENT,
  OBJECT_CLIPPING_FRAGMENT_PARS,
  OBJECT_CLIPPING_VERTEX,
  OBJECT_CLIPPING_VERTEX_PARS,
  OBJECT_SURFACE_UNIFORMS,
  objectBlending,
  objectUniforms,
  SHADOW_UNIFORMS,
  STATIC_LIGHT_UNIFORMS,
  TRANSLUCENT_UNIFORMS,
  type PrintVolume,
  type Rgba,
  type ShadowUniforms,
} from "./objectShader";

export type { PrintVolume, Rgba };
export { NO_PRINT_VOLUME } from "./objectShader";

/** `gouraud.vs` (resources/shaders/140/gouraud.vs): lights and constants in EYE space. */
export const GOURAUD_VERTEX = `
#define LIGHT_TOP_DIR vec3(-0.4574957, 0.4574957, 0.7624929)
#define LIGHT_TOP_DIFFUSE (0.8 * 0.6)
#define LIGHT_TOP_SPECULAR (0.125 * 0.6)
#define LIGHT_TOP_SHININESS 20.0
#define LIGHT_FRONT_DIR vec3(0.6985074, 0.1397015, 0.6985074)
#define LIGHT_FRONT_DIFFUSE (0.3 * 0.6)
#define INTENSITY_AMBIENT 0.3

${STATIC_LIGHT_UNIFORMS}
uniform mat3 worldNormalMatrix;
${OBJECT_CLIPPING_VERTEX_PARS}
varying vec2 vIntensity;
varying vec3 vWorldPos;
varying float vWorldNormalZ;
varying vec3 vEyeNormal;

void main() {
  vec3 eyeNormal = normalize(normalMatrix * normal);
  float NdotL = max(dot(eyeNormal, topLightDir()), 0.0);
  float diffuse = INTENSITY_AMBIENT + NdotL * LIGHT_TOP_DIFFUSE;
  vec4 mvPosition = modelViewMatrix * vec4(position, 1.0);
  float specular = LIGHT_TOP_SPECULAR * pow(max(dot(-normalize(mvPosition.xyz), reflect(-topLightDir(), eyeNormal)), 0.0), LIGHT_TOP_SHININESS);
  NdotL = max(dot(eyeNormal, LIGHT_FRONT_DIR), 0.0);
  diffuse += NdotL * LIGHT_FRONT_DIFFUSE;
  vIntensity = vec2(diffuse, specular);
  vEyeNormal = eyeNormal;
  vWorldPos = (modelMatrix * vec4(position, 1.0)).xyz;
  vWorldNormalZ = dot(normalize(worldNormalMatrix * normal), vec3(0.0, 0.0, 1.0));
  gl_Position = projectionMatrix * mvPosition;
  ${OBJECT_CLIPPING_VERTEX}
}
`;
/** `gouraud.fs` (resources/shaders/140/gouraud.fs): the lit colour and its alpha, written unchanged. */
export const GOURAUD_FRAGMENT = `
${OBJECT_CLIPPING_FRAGMENT_PARS}
${OBJECT_SURFACE_UNIFORMS}
${TRANSLUCENT_UNIFORMS}
const vec3 LIGHT_TOP_DIR = vec3(-0.4574957, 0.4574957, 0.7624929);
${SHADOW_UNIFORMS}
uniform vec3 extruderPrintableHeights;
varying vec2 vIntensity;
varying vec3 vWorldPos;
varying float vWorldNormalZ;
varying vec3 vEyeNormal;

void main() {
  ${OBJECT_CLIPPING_FRAGMENT}
  vec4 color = objectSurfaceColor(vWorldPos, vWorldNormalZ);
  if (extruderPrintableHeights.x >= 1.0) {
    vec3 ephCheckMin = (vWorldPos - vec3(printVolumeXY.x, printVolumeXY.y, extruderPrintableHeights.y)) * 10000.0;
    vec3 ephCheckMax = (vWorldPos - vec3(printVolumeXY.z, printVolumeXY.w, extruderPrintableHeights.z)) * 10000.0;
    bool isOutPrintableHeight = all(greaterThan(ephCheckMin, vec3(1.0))) && all(lessThan(ephCheckMax, vec3(1.0)));
    color.rgb = isOutPrintableHeight ? mix(color.rgb, vec3(0.0), 0.7) : color.rgb;
  }
  if (uUseCutColours)
    color.rgb = dot(vWorldPos, uCutPlane.xyz) > uCutPlane.w ? uCutUpper : uCutLower;
  float shade = shadowShade(vWorldPos, vEyeNormal);
  if (translucentFilament)
    gl_FragColor = translucentFilamentColor(
      color.rgb * vIntensity.x * shade,
      color.a,
      translucentGloss ? vec3(vIntensity.y * shade) : vec3(0.0),
      abs(normalize(vEyeNormal).z)
    );
  else
    gl_FragColor = vec4((vec3(vIntensity.y) + color.rgb * vIntensity.x) * shade, color.a);
}
`;
/** `gouraud_light.vs/.fs` (resources/shaders/140/gouraud_light.*): the gizmo grabbers' light with emission. */
export const GOURAUD_LIGHT_VERTEX = `
#define LIGHT_TOP_DIR vec3(-0.4574957, 0.4574957, 0.7624929)
#define LIGHT_TOP_DIFFUSE (0.8 * 0.6)
#define LIGHT_TOP_SPECULAR (0.125 * 0.6)
#define LIGHT_TOP_SHININESS 20.0
#define LIGHT_FRONT_DIR vec3(0.6985074, 0.1397015, 0.6985074)
#define LIGHT_FRONT_DIFFUSE (0.3 * 0.6)
#define INTENSITY_AMBIENT 0.3

varying vec2 vIntensity;

void main() {
  vec3 normal = normalize(normalMatrix * normal);
  float NdotL = max(dot(normal, LIGHT_TOP_DIR), 0.0);
  float diffuse = INTENSITY_AMBIENT + NdotL * LIGHT_TOP_DIFFUSE;
  vec4 viewPosition = modelViewMatrix * vec4(position, 1.0);
  float specular = LIGHT_TOP_SPECULAR * pow(max(dot(-normalize(viewPosition.xyz), reflect(-LIGHT_TOP_DIR, normal)), 0.0), LIGHT_TOP_SHININESS);
  NdotL = max(dot(normal, LIGHT_FRONT_DIR), 0.0);
  diffuse += NdotL * LIGHT_FRONT_DIFFUSE;
  vIntensity = vec2(diffuse, specular);
  gl_Position = projectionMatrix * viewPosition;
}
`;

export const GOURAUD_LIGHT_FRAGMENT = `
uniform vec4 uniformColor;
uniform float emissionFactor;
varying vec2 vIntensity;

void main() {
  gl_FragColor = vec4(vec3(vIntensity.y) + uniformColor.rgb * (vIntensity.x + emissionFactor), uniformColor.a);
}
`;

/** `GLGizmoBase::render_grabbers` (`GLGizmoBase.cpp:428-446`) and `GLGizmoScale.cpp:366`: emission 0.1. */
export function gouraudLightMaterial(color: Rgba) {
  return new THREE.ShaderMaterial({
    vertexShader: GOURAUD_LIGHT_VERTEX,
    fragmentShader: GOURAUD_LIGHT_FRAGMENT,
    uniforms: {
      uniformColor: { value: new THREE.Vector4(...color) },
      emissionFactor: { value: 0.1 },
    },
    transparent: false,
    blending: THREE.NoBlending,
    depthTest: true,
    depthWrite: true,
    side: THREE.DoubleSide,
  });
}

/** One `gouraud` material (`GLCanvas3D.cpp:9778-9800`, `3DScene.cpp:1265-1358`). */
export function gouraudMaterial(
  color: Rgba,
  transparent: boolean,
  translucent: boolean,
  gloss: boolean,
  shadow: ShadowUniforms,
  shadowsActive: boolean,
) {
  return new THREE.ShaderMaterial({
    vertexShader: GOURAUD_VERTEX,
    fragmentShader: GOURAUD_FRAGMENT,
    uniforms: objectUniforms(color, translucent, gloss, shadow),
    defines: shadowsActive ? { USE_SHADOWS: "" } : {},
    clipping: true,
    ...objectBlending(transparent, translucent),
    depthWrite: true,
    depthFunc: THREE.LessEqualDepth,
    side: THREE.FrontSide,
  });
}

/** Parse a CSS `#rrggbb` colour to the original's 0..1 display-space values. */
export function hexToRgba(hex: number, alpha = 1): Rgba {
  return [((hex >> 16) & 0xff) / 255, ((hex >> 8) & 0xff) / 255, (hex & 0xff) / 255, alpha];
}

export function parseHex(colour: string, fallback: string) {
  const match = /^#?([0-9a-f]{6})(?:[0-9a-f]{2})?$/i.exec(colour.trim());
  const source = match ? match[1] : /^#?([0-9a-f]{6})$/i.exec(fallback)![1];
  return Number.parseInt(source, 16);
}

/** `#rrggbb` or `#rrggbbaa`, the filament colour format ColorPickerDialog writes. */
export function parseRgba(colour: string, fallback: string): Rgba {
  const match = /^#?([0-9a-f]{6})([0-9a-f]{2})?$/i.exec(colour.trim());
  const source = match ?? /^#?([0-9a-f]{6})([0-9a-f]{2})?$/i.exec(fallback.trim())!;
  const hex = source[1];
  return [
    Number.parseInt(hex.slice(0, 2), 16) / 255,
    Number.parseInt(hex.slice(2, 4), 16) / 255,
    Number.parseInt(hex.slice(4, 6), 16) / 255,
    source[2] ? Number.parseInt(source[2], 16) / 255 : 1,
  ];
}

/**
 * `adjust_color_for_rendering` (`3DScene.cpp:114-127`): alpha at least 0.1, black lifted to
 * `0.2 + 0.3 * (1 - alpha)` so its shading stays visible.
 */
export function adjustColor([red, green, blue, alpha]: Rgba): Rgba {
  const opacity = Math.max(alpha, 0.1);
  const transparent = alpha < 0.1 ? 0.3 : opacity;
  if (red < 0.2 && green < 0.2 && blue < 0.2) {
    const grey = 0.2 + 0.3 * (1 - opacity);
    return [grey, grey, grey, transparent];
  }
  return [red, green, blue, transparent];
}

/** `GLVolume::brighten_color` (`3DScene.cpp:242-300`): HSL lightness +0.25, capped at 1. */
export function brightenColor([red, green, blue, alpha]: Rgba): Rgba {
  const max = Math.max(red, green, blue);
  const min = Math.min(red, green, blue);
  let lightness = (max + min) / 2;
  let hue = 0;
  let saturation = 0;
  if (max !== min) {
    const delta = max - min;
    saturation = lightness > 0.5 ? delta / (2 - max - min) : delta / (max + min);
    if (max === red) hue = (green - blue) / delta + (green < blue ? 6 : 0);
    else if (max === green) hue = (blue - red) / delta + 2;
    else hue = (red - green) / delta + 4;
    hue /= 6;
  }
  lightness = Math.min(lightness + 0.25, 1);
  if (saturation === 0) return [lightness, lightness, lightness, alpha];
  const q = lightness < 0.5 ? lightness * (1 + saturation) : lightness + saturation - lightness * saturation;
  const p = 2 * lightness - q;
  const channel = (t: number) => {
    if (t < 0) t += 1;
    if (t > 1) t -= 1;
    if (t < 1 / 6) return p + (q - p) * 6 * t;
    if (t < 1 / 2) return q;
    if (t < 2 / 3) return p + (q - p) * (2 / 3 - t) * 6;
    return p;
  };
  return [channel(hue + 1 / 3), channel(hue), channel(hue - 1 / 3), alpha];
}

/** `GLVolume::set_render_color` (`3DScene.cpp:333-405`): adjust the base, then brighten a selected volume. */
export function renderColor(base: Rgba, selected: boolean): Rgba {
  const adjusted = adjustColor(base);
  return selected ? brightenColor(adjusted) : adjusted;
}
