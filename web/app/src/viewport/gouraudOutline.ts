import * as THREE from "three";
import { OBJECT_SURFACE_UNIFORMS, SHADOW_UNIFORMS, STATIC_LIGHT_UNIFORMS, type ShadowUniforms } from "./objectShader";

/**
 * `gouraud.vs/.fs` `is_outline` path (`resources/shaders/140/gouraud.*`, `3DScene.cpp:568-693`):
 * 3 px expansion along the face normal and the non-multisample `sampler2D` `DetectSilho`
 * branch (WebGL2 has no `sampler2DMS`; the shader's own second branch is ported with n = 1).
 */
export const GOURAUD_OUTLINE_VERTEX = `
#define LIGHT_TOP_DIR vec3(-0.4574957, 0.4574957, 0.7624929)
#define LIGHT_TOP_DIFFUSE (0.8 * 0.6)
#define LIGHT_TOP_SPECULAR (0.125 * 0.6)
#define LIGHT_TOP_SHININESS 20.0
#define LIGHT_FRONT_DIR vec3(0.6985074, 0.1397015, 0.6985074)
#define LIGHT_FRONT_DIFFUSE (0.3 * 0.6)
#define INTENSITY_AMBIENT 0.3

${STATIC_LIGHT_UNIFORMS}
uniform mat3 worldNormalMatrix;
uniform vec2 screenSize;
varying vec2 vIntensity;
varying vec3 vWorldPos;
varying float vWorldNormalZ;
varying vec3 vEyeNormal;

void main() {
  vec3 eyeNormal = normalize(normalMatrix * normal);
  float NdotL = max(dot(eyeNormal, topLightDir()), 0.0);
  float diffuse = INTENSITY_AMBIENT + NdotL * LIGHT_TOP_DIFFUSE;
  vec4 viewPosition = modelViewMatrix * vec4(position, 1.0);
  float specular = LIGHT_TOP_SPECULAR * pow(max(dot(-normalize(viewPosition.xyz), reflect(-topLightDir(), eyeNormal)), 0.0), LIGHT_TOP_SHININESS);
  NdotL = max(dot(eyeNormal, LIGHT_FRONT_DIR), 0.0);
  diffuse += NdotL * LIGHT_FRONT_DIFFUSE;
  vIntensity = vec2(diffuse, specular);
  vEyeNormal = eyeNormal;
  vWorldPos = (modelMatrix * vec4(position, 1.0)).xyz;
  vWorldNormalZ = dot(normalize(worldNormalMatrix * normal), vec3(0.0, 0.0, 1.0));
  gl_Position = projectionMatrix * viewPosition;
  vec3 n = normalize(normalMatrix * normal);
  vec2 dir = normalize(n.xy);
  if (dot(n.xy, n.xy) > 1e-6 && dot(dir, dir) > 0.0) {
    float px = 3.0;
    gl_Position.xy += dir * (px * 2.0 / screenSize) * gl_Position.w;
  }
}
`;

export const GOURAUD_OUTLINE_FRAGMENT = `
${OBJECT_SURFACE_UNIFORMS}
const vec3 LIGHT_TOP_DIR = vec3(-0.4574957, 0.4574957, 0.7624929);
${SHADOW_UNIFORMS}
uniform sampler2D depthTex;
uniform vec2 screenSize;
uniform float zNear;
uniform float zFar;
varying vec2 vIntensity;
varying vec3 vWorldPos;
varying float vWorldNormalZ;
varying vec3 vEyeNormal;

float fetchDepth(ivec2 coord) {
  return abs(texture2D(depthTex, (vec2(coord) + 0.5) / screenSize).r);
}

float getTolerance(float d, float k) {
  float A = -(zFar + zNear) / (zFar - zNear);
  float B = -2.0 * zFar * zNear / (zFar - zNear);
  d = d * 2.0 - 1.0;
  return -k * (d + A) * (d + A) / B;
}

float detectSilhoDir(ivec2 coord, ivec2 dir) {
  float x0 = fetchDepth(coord + dir * -2);
  float x1 = fetchDepth(coord + dir * -1);
  float x2 = fetchDepth(coord);
  float x3 = fetchDepth(coord + dir * 1);
  float d0 = x1 - x0;
  float d1 = x2 - x3;
  float r0 = x1 + d0 - x2;
  float r1 = x2 + d1 - x1;
  float tol = getTolerance(x2, 0.5);
  return smoothstep(0.0, tol * tol, max(-r0 * r1, 0.0));
}

float detectSilho(ivec2 coord) {
  float v = max(detectSilhoDir(coord, ivec2(1, 0)), detectSilhoDir(coord, ivec2(0, 1)));
  for (int i = 1; i <= 1; ++i) {
    v = max(v, detectSilhoDir(coord + ivec2(i, 0), ivec2(1, 0)));
    v = max(v, detectSilhoDir(coord + ivec2(0, i), ivec2(0, 1)));
  }
  return v;
}

void main() {
  vec4 color = objectSurfaceColor(vWorldPos, vWorldNormalZ);
  vec3 fill = (vec3(vIntensity.y) + color.rgb * vIntensity.x) * shadowShade(vWorldPos, vEyeNormal);
  float s = detectSilho(ivec2(gl_FragCoord.xy));
  if (s < 0.01) discard;
  float brightness = 0.2126 * fill.r + 0.7152 * fill.g + 0.0722 * fill.b;
  vec3 backface = brightness > 0.75 ? vec3(0.11, 0.165, 0.208) : vec3(0.988, 0.988, 0.988);
  gl_FragColor = vec4(mix(fill, backface, s), color.a);
}
`;

export function gouraudOutlineMaterial(shadow: ShadowUniforms, shadowsActive: boolean) {
  return new THREE.ShaderMaterial({
    vertexShader: GOURAUD_OUTLINE_VERTEX,
    fragmentShader: GOURAUD_OUTLINE_FRAGMENT,
    defines: shadowsActive ? { USE_SHADOWS: "" } : {},
    uniforms: {
      ...shadow,
      uniformColor: { value: new THREE.Vector4(1, 1, 1, 1) },
      worldNormalMatrix: { value: new THREE.Matrix3() },
      slopeActive: { value: false },
      slopeNormalZ: { value: -Math.SQRT1_2 },
      printVolumeType: { value: 2 },
      printVolumeXY: { value: new THREE.Vector4() },
      printVolumeZ: { value: new THREE.Vector2() },
      printVolumeEnabled: { value: false },
      depthTex: { value: null },
      screenSize: { value: new THREE.Vector2(1, 1) },
      zNear: { value: 0.5 },
      zFar: { value: 20000 },
    },
    transparent: false,
    blending: THREE.NoBlending,
    depthTest: true,
    depthWrite: false,
    depthFunc: THREE.LessDepth,
    side: THREE.FrontSide,
  });
}
