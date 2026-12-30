import * as THREE from "three";

/** A colour in the original's display space: the values `gouraud.fs` writes unchanged. */
export type Rgba = [red: number, green: number, blue: number, alpha: number];

/** `gouraud.vs` (resources/shaders/140/gouraud.vs): lights and constants in EYE space. */
export const GOURAUD_VERTEX = `
#define LIGHT_TOP_DIR vec3(-0.4574957, 0.4574957, 0.7624929)
#define LIGHT_TOP_DIFFUSE (0.8 * 0.6)
#define LIGHT_TOP_SPECULAR (0.125 * 0.6)
#define LIGHT_TOP_SHININESS 20.0
#define LIGHT_FRONT_DIR vec3(0.6985074, 0.1397015, 0.6985074)
#define LIGHT_FRONT_DIFFUSE (0.3 * 0.6)
#define INTENSITY_AMBIENT 0.3

uniform mat3 worldNormalMatrix;
varying vec2 vIntensity;
varying vec3 vWorldPos;
varying float vWorldNormalZ;

void main() {
  vec3 eyeNormal = normalize(normalMatrix * normal);
  float NdotL = max(dot(eyeNormal, LIGHT_TOP_DIR), 0.0);
  float diffuse = INTENSITY_AMBIENT + NdotL * LIGHT_TOP_DIFFUSE;
  vec4 viewPosition = modelViewMatrix * vec4(position, 1.0);
  float specular = LIGHT_TOP_SPECULAR * pow(max(dot(-normalize(viewPosition.xyz), reflect(-LIGHT_TOP_DIR, eyeNormal)), 0.0), LIGHT_TOP_SHININESS);
  NdotL = max(dot(eyeNormal, LIGHT_FRONT_DIR), 0.0);
  diffuse += NdotL * LIGHT_FRONT_DIFFUSE;
  vIntensity = vec2(diffuse, specular);
  vWorldPos = (modelMatrix * vec4(position, 1.0)).xyz;
  vWorldNormalZ = dot(normalize(worldNormalMatrix * normal), vec3(0.0, 0.0, 1.0));
  gl_Position = projectionMatrix * viewPosition;
}
`;

/** `gouraud.fs` (resources/shaders/140/gouraud.fs): the lit colour and its alpha, written unchanged. */
export const GOURAUD_FRAGMENT = `
uniform vec4 uniformColor;
uniform bool slopeActive;
uniform float slopeNormalZ;
uniform int printVolumeType;
uniform vec4 printVolumeXY;
uniform vec2 printVolumeZ;
uniform bool printVolumeEnabled;
varying vec2 vIntensity;
varying vec3 vWorldPos;
varying float vWorldNormalZ;
const vec3 LightRed = vec3(0.78, 0.0, 0.0);
const vec3 LightBlue = vec3(0.73, 1.0, 1.0);
const float EPSILON = 0.0001;

void main() {
  vec4 color = uniformColor;
  if (slopeActive) {
    if (vWorldPos.z < 0.1 && vWorldPos.z > -0.1) {
      color.rgb = LightBlue;
      color.a = 1.0;
    } else if (vWorldNormalZ < slopeNormalZ - EPSILON) {
      color.rgb = color.rgb * 0.5 + LightRed * 0.5;
      color.a = 1.0;
    }
  }
  vec3 pvCheckMin = vec3(0.0);
  vec3 pvCheckMax = vec3(0.0);
  if (printVolumeEnabled && printVolumeType == 0) {
    pvCheckMin = vWorldPos - vec3(printVolumeXY.x, printVolumeXY.y, printVolumeZ.x);
    pvCheckMax = vWorldPos - vec3(printVolumeXY.z, printVolumeXY.w, printVolumeZ.y);
  } else if (printVolumeEnabled && printVolumeType == 1) {
    float deltaRadius = printVolumeXY.z - distance(vWorldPos.xy, printVolumeXY.xy);
    pvCheckMin = vec3(deltaRadius, 0.0, vWorldPos.z - printVolumeZ.x);
    pvCheckMax = vec3(0.0, 0.0, vWorldPos.z - printVolumeZ.y);
  }
  if (any(lessThan(pvCheckMin, vec3(0.0))) || any(greaterThan(pvCheckMax, vec3(0.0))))
    color.rgb = mix(color.rgb, vec3(0.0), 0.3333);
  gl_FragColor = vec4(vec3(vIntensity.y) + color.rgb * vIntensity.x, color.a);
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

/** `render_with_outline` (`3DScene.cpp:568-693`, `gouraud.fs` `is_outline`): 3 px silhouette in the backface colour. */
export const OUTLINE_VERTEX = `
#define LIGHT_TOP_DIR vec3(-0.4574957, 0.4574957, 0.7624929)
#define LIGHT_TOP_DIFFUSE (0.8 * 0.6)
#define LIGHT_TOP_SPECULAR (0.125 * 0.6)
#define LIGHT_TOP_SHININESS 20.0
#define LIGHT_FRONT_DIR vec3(0.6985074, 0.1397015, 0.6985074)
#define LIGHT_FRONT_DIFFUSE (0.3 * 0.6)
#define INTENSITY_AMBIENT 0.3

attribute vec3 outlineNormal;
uniform vec2 screenSize;
varying vec2 vIntensity;

void main() {
  vec3 eyeNormal = normalize(normalMatrix * normal);
  float NdotL = max(dot(eyeNormal, LIGHT_TOP_DIR), 0.0);
  float diffuse = INTENSITY_AMBIENT + NdotL * LIGHT_TOP_DIFFUSE;
  vec4 position = modelViewMatrix * vec4(position, 1.0);
  float specular = LIGHT_TOP_SPECULAR * pow(max(dot(-normalize(position.xyz), reflect(-LIGHT_TOP_DIR, eyeNormal)), 0.0), LIGHT_TOP_SHININESS);
  NdotL = max(dot(eyeNormal, LIGHT_FRONT_DIR), 0.0);
  diffuse += NdotL * LIGHT_FRONT_DIFFUSE;
  vIntensity = vec2(diffuse, specular);
  gl_Position = projectionMatrix * position;
  vec3 outlineEye = normalize(normalMatrix * outlineNormal);
  vec2 dir = outlineEye.xy;
  if (dot(dir, dir) > 0.0) {
    gl_Position.xy += normalize(dir) * (3.0 * 2.0 / screenSize) * gl_Position.w;
  }
}
`;

export const OUTLINE_FRAGMENT = `
uniform vec4 uniformColor;
varying vec2 vIntensity;

void main() {
  vec3 fill = vec3(vIntensity.y) + uniformColor.rgb * vIntensity.x;
  float brightness = 0.2126 * fill.r + 0.7152 * fill.g + 0.0722 * fill.b;
  gl_FragColor = vec4(brightness > 0.75 ? vec3(0.11, 0.165, 0.208) : vec3(1.0, 1.0, 1.0), 1.0);
}
`;

export interface PrintVolume {
  type: 0 | 1 | 2;
  xy: [number, number, number, number];
  z: [number, number];
}

const NO_PRINT_VOLUME: PrintVolume = { type: 2, xy: [0, 0, 0, 0], z: [0, 0] };

/** One `gouraud` material (`GLCanvas3D.cpp:9770-9800`, `3DScene.cpp:1265-1358`). */
export function gouraudMaterial(color: Rgba, transparent: boolean) {
  return new THREE.ShaderMaterial({
    vertexShader: GOURAUD_VERTEX,
    fragmentShader: GOURAUD_FRAGMENT,
    uniforms: {
      uniformColor: { value: new THREE.Vector4(...color) },
      worldNormalMatrix: { value: new THREE.Matrix3() },
      slopeActive: { value: false },
      slopeNormalZ: { value: -Math.SQRT1_2 },
      printVolumeType: { value: NO_PRINT_VOLUME.type },
      printVolumeXY: { value: new THREE.Vector4(...NO_PRINT_VOLUME.xy) },
      printVolumeZ: { value: new THREE.Vector2(...NO_PRINT_VOLUME.z) },
      printVolumeEnabled: { value: false },
    },
    transparent,
    blending: transparent ? THREE.NormalBlending : THREE.NoBlending,
    depthWrite: true,
    depthFunc: THREE.LessEqualDepth,
    side: THREE.FrontSide,
  });
}

export function outlineMaterial(color: Rgba) {
  const material = new THREE.ShaderMaterial({
    vertexShader: OUTLINE_VERTEX,
    fragmentShader: OUTLINE_FRAGMENT,
    uniforms: {
      uniformColor: { value: new THREE.Vector4(...color) },
      screenSize: { value: new THREE.Vector2(1, 1) },
    },
    transparent: false,
    depthWrite: false,
    depthTest: true,
    depthFunc: THREE.LessDepth,
    side: THREE.FrontSide,
  });
  return material;
}

export { NO_PRINT_VOLUME };

/** Parse a CSS `#rrggbb` colour to the original's 0..1 display-space values. */
export function hexToRgba(hex: number, alpha = 1): Rgba {
  return [((hex >> 16) & 0xff) / 255, ((hex >> 8) & 0xff) / 255, (hex & 0xff) / 255, alpha];
}

export function parseHex(colour: string, fallback: string) {
  const match = /^#?([0-9a-f]{6})(?:[0-9a-f]{2})?$/i.exec(colour.trim());
  const source = match ? match[1] : /^#?([0-9a-f]{6})$/i.exec(fallback)![1];
  return Number.parseInt(source, 16);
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
