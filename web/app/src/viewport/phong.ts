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
  TRANSLUCENT_UNIFORMS,
  type Rgba,
  type ShadowUniforms,
} from "./objectShader";

/** `phong.vs` (`resources/shaders/140/phong.vs:39-66`): eye-space normal, eye/world positions, slope and clipping. */
export const PHONG_VERTEX = `
uniform mat3 worldNormalMatrix;
${OBJECT_CLIPPING_VERTEX_PARS}
varying vec3 eyeNormal;
varying vec3 eyePosition;
varying vec3 worldPos;
varying float worldNormalZ;

void main() {
  eyeNormal = normalize(normalMatrix * normal);
  vec4 mvPosition = modelViewMatrix * vec4(position, 1.0);
  eyePosition = mvPosition.xyz;
  worldPos = (modelMatrix * vec4(position, 1.0)).xyz;
  worldNormalZ = dot(normalize(worldNormalMatrix * normal), vec3(0.0, 0.0, 1.0));
  gl_Position = projectionMatrix * mvPosition;
  ${OBJECT_CLIPPING_VERTEX}
}
`;

/** `phong.fs` (`resources/shaders/140/phong.fs:1-387`) for the S1 material: two lights, porthole reflection, translucency. */
export const PHONG_FRAGMENT = `
${OBJECT_CLIPPING_FRAGMENT_PARS}
${OBJECT_SURFACE_UNIFORMS}
${TRANSLUCENT_UNIFORMS}
varying vec3 eyeNormal;
varying vec3 eyePosition;
varying vec3 worldPos;
varying float worldNormalZ;

#define INTENSITY_CORRECTION 0.6
#define PHONG_BRIGHTNESS 1.0
const vec3 LIGHT_TOP_DIR = vec3(-0.4574957, 0.4574957, 0.7624929);
#define LIGHT_TOP_DIFFUSE (0.85 * INTENSITY_CORRECTION)
#define LIGHT_TOP_SPECULAR (0.35 * INTENSITY_CORRECTION)
#define LIGHT_TOP_SHININESS 32.0
const vec3 LIGHT_FRONT_DIR = vec3(0.6985074, 0.1397015, 0.6985074);
#define LIGHT_FRONT_DIFFUSE (0.35 * INTENSITY_CORRECTION)
#define LIGHT_FRONT_SPECULAR (0.12 * INTENSITY_CORRECTION)
#define LIGHT_FRONT_SHININESS 16.0
#define INTENSITY_AMBIENT 0.25
${SHADOW_UNIFORMS}

// phong.fs:224-256: circular porthole reflection.
vec3 computeWindowReflection(vec3 normal, vec3 viewDir) {
  vec3 lightDir = normalize(LIGHT_TOP_DIR);
  vec3 reflectLight = normalize(reflect(-lightDir, normal));
  vec2 uv = (reflectLight.xy / (1.0 + max(reflectLight.z, 0.3))) * 2.2;
  vec2 grad = fwidth(uv) * 0.8;
  float blur = 0.12 + grad.x * 1.5;
  float windowLight = 1.0 - smoothstep(0.5 - blur, 0.5, distance(uv, vec2(0.0)));
  float fresnel = pow(1.0 - max(dot(normal, viewDir), 0.0), 1.2);
  float facing = smoothstep(-0.4, 0.6, reflectLight.z);
  float intensity = windowLight * (0.15 + 0.15 * fresnel) * facing;
  intensity = clamp(intensity, 0.0, 0.25);
  return vec3(intensity);
}

void main() {
  ${OBJECT_CLIPPING_FRAGMENT}
  vec4 color = objectSurfaceColor(worldPos, worldNormalZ);
  if (uUseCutColours)
    color.rgb = dot(worldPos, uCutPlane.xyz) > uCutPlane.w ? uCutUpper : uCutLower;
  vec3 normal = normalize(eyeNormal);
  vec3 viewDir = normalize(-eyePosition);

  vec3 topLight = topLightDir();
  float NdotLTop = max(dot(normal, topLight), 0.0);
  float diffuse = INTENSITY_AMBIENT + NdotLTop * LIGHT_TOP_DIFFUSE;
  vec3 halfTop = normalize(topLight + viewDir);
  float specular = LIGHT_TOP_SPECULAR * pow(max(dot(normal, halfTop), 0.0), LIGHT_TOP_SHININESS);

  float NdotLFront = max(dot(normal, LIGHT_FRONT_DIR), 0.0);
  diffuse += NdotLFront * LIGHT_FRONT_DIFFUSE;
  vec3 halfFront = normalize(LIGHT_FRONT_DIR + viewDir);
  specular += LIGHT_FRONT_SPECULAR * pow(max(dot(normal, halfFront), 0.0), LIGHT_FRONT_SHININESS);
  vec3 windowReflection = computeWindowReflection(normal, viewDir);

  vec3 lit = (vec3(specular) + windowReflection + color.rgb * diffuse) * PHONG_BRIGHTNESS;
  float shade = shadowShade(worldPos, normal);
  if (translucentFilament)
    gl_FragColor = translucentFilamentColor(
      clamp(color.rgb * diffuse * PHONG_BRIGHTNESS * shade, vec3(0.0), vec3(1.0)),
      color.a,
      translucentGloss ? (vec3(specular) + windowReflection) * PHONG_BRIGHTNESS * shade : vec3(0.0),
      abs(dot(normal, viewDir))
    );
  else
    gl_FragColor = vec4(clamp(lit * shade, vec3(0.0), vec3(1.0)), color.a);
}
`;

/** One `phong` material (`GLCanvas3D.cpp:9778-9800`, `phong.fs`). */
export function phongMaterial(
  color: Rgba,
  transparent: boolean,
  translucent: boolean,
  gloss: boolean,
  shadow: ShadowUniforms,
  shadowsActive: boolean,
) {
  return new THREE.ShaderMaterial({
    vertexShader: PHONG_VERTEX,
    fragmentShader: PHONG_FRAGMENT,
    uniforms: objectUniforms(color, translucent, gloss, shadow),
    defines: shadowsActive ? { USE_SHADOWS: "" } : {},
    clipping: true,
    ...objectBlending(transparent, translucent),
    depthWrite: true,
    depthFunc: THREE.LessEqualDepth,
    side: THREE.FrontSide,
  });
}
