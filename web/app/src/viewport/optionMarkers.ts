import type { Toolpaths } from "@ares-slicer/wasm";
import * as THREE from "three";

// libvgcode `Options_Vertex_Shader` (`Shaders.hpp:546-603`): the diamond is
// scaled by the vertex width across and its height up, centred half a height
// below the vertex. The ORCA z-fighting eye-space bias is not ported. Section
// view cuts markers whole by their centres.
const vertexShader = /* glsl */ `
in vec3 aCenter;
in vec2 aSize;
in vec3 aColor;
in float aLayer;
in float aOption;
in float aEnabled;
uniform vec2 uLayers;
uniform int uOptions;
uniform vec4 clipping_plane;
out vec3 vColor;
out vec3 vNormal;
out float clipping_plane_dot;

void main() {
  if (aEnabled == 0.0 || aLayer < uLayers.x || aLayer > uLayers.y || ((uOptions >> int(aOption)) & 1) == 0) {
    gl_Position = vec4(2.0, 2.0, 2.0, 1.0);
    return;
  }
  vNormal = normalize(normalMatrix * normal);
  vColor = aColor;
  clipping_plane_dot = dot(modelMatrix * vec4(aCenter, 1.0), clipping_plane);
  vec3 local = aCenter + vec3(position.xy * aSize.y, position.z * aSize.x);
  gl_Position = projectionMatrix * modelViewMatrix * vec4(local, 1.0);
}
`;

const fragmentShader = /* glsl */ `
in vec3 vColor;
in vec3 vNormal;
in float clipping_plane_dot;
out vec4 outColor;
const vec3 LIGHT = normalize(vec3(-0.3, 0.4, 1.0));

void main() {
  if (clipping_plane_dot < 0.0) discard;
  float diffuse = max(dot(normalize(vNormal), LIGHT), 0.0);
  outColor = vec4(vColor * (0.45 + 0.55 * diffuse), 1.0);
}
`;

/** The option-marker material, built once per context as `ViewerImpl::init` compiles the options program once. */
export function optionMarkerMaterial() {
  return new THREE.ShaderMaterial({
    glslVersion: THREE.GLSL3,
    vertexShader,
    fragmentShader,
    uniforms: {
      uLayers: { value: new THREE.Vector2(0, 0) },
      uOptions: { value: 0 },
      clipping_plane: { value: new THREE.Vector4(0, 0, 0, 1) },
    },
  });
}

/**
 * libvgcode option markers: one `OptionTemplate` diamond (16 sides, unit
 * height and width, `OptionTemplate.cpp:16-18`, `ViewerImpl.cpp:798`) per
 * marker of the toolpaths, whose attributes the slicer worker has packed
 * (`ToolpathTextures.markers`). Returns the mesh and its marker count by
 * `EOptionType` name.
 */
export function buildOptionMarkers({ textures, optionTypes }: Toolpaths, material: THREE.ShaderMaterial) {
  const { vertices, centers, sizes, colors, layers, options } = textures!.markers;
  const counts: Record<string, number> = {};
  for (const option of options) counts[optionTypes[option]] = (counts[optionTypes[option]] ?? 0) + 1;

  const diamond = new THREE.LatheGeometry(
    [new THREE.Vector2(0, -0.5), new THREE.Vector2(0.5, 0), new THREE.Vector2(0, 0.5)],
    16,
  );
  diamond.rotateX(Math.PI / 2);
  const geometry = new THREE.InstancedBufferGeometry();
  geometry.index = diamond.index;
  geometry.setAttribute("position", diamond.getAttribute("position"));
  geometry.setAttribute("normal", diamond.getAttribute("normal"));
  geometry.setAttribute("aCenter", new THREE.InstancedBufferAttribute(centers, 3));
  geometry.setAttribute("aSize", new THREE.InstancedBufferAttribute(sizes, 2));
  // applyVertexColors writes into this attribute: a copy keeps the colors of the toolpaths for their next mesh.
  geometry.setAttribute("aColor", new THREE.InstancedBufferAttribute(colors.slice(), 3, true));
  geometry.setAttribute("aLayer", new THREE.InstancedBufferAttribute(layers, 1));
  geometry.setAttribute("aOption", new THREE.InstancedBufferAttribute(options, 1));
  geometry.setAttribute("aEnabled", new THREE.InstancedBufferAttribute(new Uint8Array(vertices.length).fill(1), 1));
  geometry.instanceCount = vertices.length;

  (material.uniforms.uLayers.value as THREE.Vector2).set(0, 0);
  material.uniforms.uOptions.value = 0;
  const mesh = new THREE.Mesh(geometry, material);
  mesh.frustumCulled = false;
  mesh.userData.vertices = vertices;
  return { mesh, counts };
}
