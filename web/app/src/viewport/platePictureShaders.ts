import * as THREE from "three";

/** `resources/shaders/110/thumbnail.vs` and `.fs` light constants and shading. */
export const THUMB_VERTEX = `
#define INTENSITY_CORRECTION 0.6
const vec3 LIGHT_TOP_DIR = vec3(-0.4574957, 0.4574957, 0.7624929);
#define LIGHT_TOP_DIFFUSE (0.8 * INTENSITY_CORRECTION)
#define LIGHT_TOP_SPECULAR (0.125 * INTENSITY_CORRECTION)
#define LIGHT_TOP_SHININESS 20.0
const vec3 LIGHT_FRONT_DIR = vec3(0.6985074, 0.1397015, 0.6985074);
#define LIGHT_FRONT_DIFFUSE (0.3 * INTENSITY_CORRECTION)
#define INTENSITY_AMBIENT 0.3
uniform mat4 volumeWorldMatrix;
varying vec2 intensity;
varying vec4 worldPos;
void main() {
  vec3 normal = normalize(normalMatrix * normal);
  float NdotL = max(dot(normal, LIGHT_TOP_DIR), 0.0);
  intensity.x = INTENSITY_AMBIENT + NdotL * LIGHT_TOP_DIFFUSE;
  vec4 local = vec4(position, 1.0);
  vec4 viewPosition = modelViewMatrix * local;
  intensity.y = LIGHT_TOP_SPECULAR * pow(max(dot(-normalize(viewPosition.xyz), reflect(-LIGHT_TOP_DIR, normal)), 0.0), LIGHT_TOP_SHININESS);
  NdotL = max(dot(normal, LIGHT_FRONT_DIR), 0.0);
  intensity.x += NdotL * LIGHT_FRONT_DIFFUSE;
  worldPos = volumeWorldMatrix * local;
  gl_Position = projectionMatrix * viewPosition;
}`;

/** `gouraud_light` fragment text; marker materials leave out the below-bed discard. */
export function thumbFragment(discardBelowBed: boolean): string {
  return `
uniform bool banLight;
uniform vec4 uniformColor;
uniform float emissionFactor;
varying vec2 intensity;
varying vec4 worldPos;
void main() {
${discardBelowBed ? "  if (worldPos.z < 0.0) discard;\n" : ""}  if (banLight) gl_FragColor = uniformColor;
  else gl_FragColor = vec4(vec3(intensity.y) + uniformColor.rgb * (intensity.x + emissionFactor), uniformColor.a);
}`;
}
const THUMB_FRAGMENT = thumbFragment(true);

const FLAT_VERTEX = `
void main() { gl_Position = projectionMatrix * modelViewMatrix * vec4(position, 1.0); }`;
const FLAT_FRAGMENT = `
uniform vec4 uniformColor;
void main() { gl_FragColor = uniformColor; }`;

export function thumbnailMaterial(): THREE.ShaderMaterial {
  return new THREE.ShaderMaterial({
    vertexShader: THUMB_VERTEX,
    fragmentShader: THUMB_FRAGMENT,
    uniforms: {
      volumeWorldMatrix: { value: new THREE.Matrix4() },
      uniformColor: { value: new THREE.Vector4(1, 1, 1, 1) },
      banLight: { value: false },
      emissionFactor: { value: 0.1 },
    },
    side: THREE.DoubleSide,
    transparent: true,
    depthTest: true,
    depthWrite: true,
  });
}

export function pickMaterial(): THREE.ShaderMaterial {
  return new THREE.ShaderMaterial({
    vertexShader: FLAT_VERTEX,
    fragmentShader: FLAT_FRAGMENT,
    uniforms: { uniformColor: { value: new THREE.Vector4(1, 0, 0, 1) } },
    side: THREE.DoubleSide,
    transparent: false,
    blending: THREE.NoBlending,
    depthTest: true,
    depthWrite: true,
  });
}

export function rgb(hex: number): [number, number, number] {
  return [((hex >> 16) & 0xff) / 255, ((hex >> 8) & 0xff) / 255, (hex & 0xff) / 255];
}

/** `adjust_color_for_rendering` (3DScene.cpp:114-128). */
export function adjusted(color: [number, number, number, number]): [number, number, number, number] {
  const alpha = Math.max(color[3], 0.1);
  if (color[0] < 0.2 && color[1] < 0.2 && color[2] < 0.2) {
    const grey = 0.2 + 0.3 * (1 - alpha);
    return [grey, grey, grey, alpha];
  }
  return [color[0], color[1], color[2], alpha];
}

export function setPickColor(material: THREE.ShaderMaterial, identifyId: number) {
  const id = identifyId >>> 0;
  material.uniforms.uniformColor.value.set((id & 0xff) / 255, ((id >> 8) & 0xff) / 255, ((id >> 16) & 0xff) / 255, 1);
}
