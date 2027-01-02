import * as THREE from "three";

/** `xray.vs/.fs` (`resources/shaders/140/xray.*`): view-dependent translucent coverage, depth writes off. */
export const XRAY_VERTEX = `
varying vec3 vEyeNormal;
varying vec3 vEyePosition;
#include <clipping_planes_pars_vertex>

void main() {
  vEyeNormal = normalMatrix * normal;
  vec4 viewPosition = modelViewMatrix * vec4(position, 1.0);
  vEyePosition = viewPosition.xyz;
  gl_Position = projectionMatrix * viewPosition;
  #include <clipping_planes_vertex>
}
`;

export const XRAY_FRAGMENT = `
uniform vec4 uniformColor;
varying vec3 vEyeNormal;
varying vec3 vEyePosition;
#include <clipping_planes_pars_fragment>

void main() {
  #include <clipping_planes_fragment>
  float facing = abs(dot(normalize(vEyeNormal), normalize(-vEyePosition)));
  float density = mix(0.65, 0.12, pow(facing, 2.0));
  gl_FragColor = vec4(uniformColor.rgb, density * uniformColor.a);
}
`;

export function xrayMaterial(color: [number, number, number, number]) {
  return new THREE.ShaderMaterial({
    vertexShader: XRAY_VERTEX,
    fragmentShader: XRAY_FRAGMENT,
    uniforms: { uniformColor: { value: new THREE.Vector4(...color) } },
    transparent: true,
    blending: THREE.NormalBlending,
    depthWrite: false,
    depthTest: true,
    side: THREE.DoubleSide,
    clipping: true,
  });
}
