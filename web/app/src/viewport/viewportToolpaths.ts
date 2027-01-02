import { type Toolpaths, VERTEX_VALUES } from "@ares-slicer/wasm";
import * as THREE from "three";
import type { SectionPlaneData } from "./sectionViewState";
import { disposeTree } from "./dispose";
import { buildOptionMarkers } from "./optionMarkers";
import type { SharedGl } from "./sharedGl";
import { buildToolMarker, placeToolMarker } from "./toolMarker";
import { CASTER_FRAGMENT, CASTER_VERTEX } from "./casterShader";
import {
  applyEnabled,
  applyPreviewView,
  applyVertexColors,
  buildToolpathMesh,
  releaseToolpathMesh,
  type ToolpathFilter,
} from "./toolpathMesh";

const EXTRUDE = 10;
const TRAVEL = 8;

/** Toolpath mesh, option markers, tool marker, and shader precompilation for a `Viewport`. */
export class ViewportToolpaths {
  readonly #gl: SharedGl;
  readonly #scene: THREE.Scene;
  readonly #container: HTMLElement;
  #mesh: THREE.Mesh | null = null;
  #casterGeometry: THREE.InstancedBufferGeometry | null = null;
  #casterMesh: THREE.Mesh | null = null;
  #casterMaterial: THREE.ShaderMaterial | null = null;
  readonly #toolMarker = buildToolMarker();
  readonly #translucentScene = new THREE.Scene();
  #enabled: Uint32Array | null = null;
  #colors: Uint8Array | null = null;
  #tags: Uint8Array | null = null;
  #translucent = false;
  #previewView: ToolpathFilter | null = null;

  constructor(gl: SharedGl, scene: THREE.Scene, container: HTMLElement) {
    this.#gl = gl;
    this.#scene = scene;
    this.#container = container;
    scene.add(this.#toolMarker);
    this.setPass(1);
  }

  /**
   * GCodeViewer::init on the Preview canvas's first render (GLCanvas3D.cpp:2558): sends the
   * toolpath and option-marker programs to compile, once per context. Three.js reads their
   * status on first use, so nothing here waits for the compile.
   */
  compilePrograms(camera: THREE.Camera) {
    if (this.#gl.toolpathsCompiled) return;
    this.#gl.toolpathsCompiled = true;
    const geometry = new THREE.InstancedBufferGeometry();
    const meshes = new THREE.Group().add(
      new THREE.Mesh(geometry, this.#gl.toolpaths),
      new THREE.Mesh(geometry, this.#gl.optionMarkers),
    );
    this.#gl.renderer.compile(meshes, camera, this.#scene);
    geometry.dispose();
  }

  /** A plate's G-code is in its own coordinates; the preview draws it on the current plate. */
  place(origin: readonly [number, number]) {
    if (!this.#mesh) return;
    this.#mesh.position.set(...origin, 0);
    this.#mesh.updateMatrix();
  }

  set(toolpaths: Toolpaths | null, origin: readonly [number, number]) {
    if (this.#mesh) {
      this.#scene.remove(this.#mesh);
      releaseToolpathMesh(this.#mesh);
    }
    this.#mesh = null;
    this.#enabled = null;
    this.#colors = null;
    this.#tags = null;
    this.#translucent = false;
    this.#casterGeometry?.dispose();
    this.#casterGeometry = null;
    this.#casterMesh = null;
    this.#casterMaterial?.dispose();
    this.#casterMaterial = null;
    this.#toolMarker.visible = false;
    delete this.#container.dataset.optionMarkers;
    delete this.#container.dataset.segmentSizes;
    delete this.#container.dataset.segmentGeometry;
    delete this.#container.dataset.segmentColors;
    if (toolpaths) {
      this.#mesh = buildToolpathMesh(toolpaths, this.#gl.toolpaths);
      this.#colors = toolpaths.colors;
      this.#tags = toolpaths.tags;
      const markers = buildOptionMarkers(toolpaths, this.#gl.optionMarkers);
      this.#mesh.add(markers.mesh);
      this.#scene.add(this.#mesh);
      this.place(origin);
      this.#container.dataset.optionMarkers = JSON.stringify(markers.counts);
      const { probes } = toolpaths.textures!;
      if (probes) {
        this.#container.dataset.segmentSizes = probes.sizes;
        this.#container.dataset.segmentGeometry = probes.geometry;
        this.#container.dataset.segmentColors = probes.colors;
      }
    }
    if (this.#previewView && this.#mesh) applyPreviewView(this.#mesh, this.#previewView);
  }

  /** Recolors the current toolpaths with per-vertex RGBA of the same toolpaths and its optional E2E probe (`ViewColors.colorsProbe`). */
  setColors(colors: Uint8Array, probe?: string): boolean {
    if (!this.#mesh || colors === this.#colors) return false;
    this.#colors = colors;
    applyVertexColors(this.#mesh, colors);
    this.#updateTranslucent();
    if (probe !== undefined) this.#container.dataset.segmentColors = probe;
    else delete this.#container.dataset.segmentColors;
    return true;
  }

  /** Shows only the enabled segments and option markers of the current toolpaths. */
  setEnabled(segments: Uint32Array, options: Uint32Array, vertexCount: number): boolean {
    if (!this.#mesh) return false;
    this.#enabled = segments;
    applyEnabled(this.#mesh, segments, options, vertexCount);
    this.#updateTranslucent();
    this.#updateCaster();
    return true;
  }

  #updateTranslucent() {
    this.#translucent = false;
    if (!this.#enabled || !this.#colors) return;
    for (const id of this.#enabled) {
      if (this.#colors[4 * id + 3] < 255) {
        this.#translucent = true;
        return;
      }
    }
  }

  /** True when any enabled segment belongs to a translucent filament (alpha below 255). */
  hasTranslucentSegments(): boolean {
    return this.#translucent;
  }

  setPass(pass: 1 | 2) {
    this.#gl.toolpaths.uniforms.uPass.value = pass;
    const material = this.#gl.toolpaths;
    material.transparent = pass === 2;
    material.blending = pass === 2 ? THREE.CustomBlending : THREE.NoBlending;
    material.blendSrc = THREE.OneFactor;
    material.blendDst = THREE.OneMinusSrcAlphaFactor;
    material.blendEquation = THREE.AddEquation;
    material.depthWrite = pass !== 2;
  }

  /** Draw the translucent toolpaths after SSAO and before centre of mass/FXAA (`GLCanvas3D.cpp:2981-2991`). */
  renderTranslucent(renderer: THREE.WebGLRenderer, camera: THREE.Camera) {
    const mesh = this.#mesh;
    if (!mesh || !mesh.visible) return;
    const parent = mesh.parent;
    this.setPass(2);
    this.#translucentScene.add(mesh);
    const previousAutoClear = renderer.autoClear;
    renderer.autoClear = false;
    renderer.render(this.#translucentScene, camera);
    renderer.autoClear = previousAutoClear;
    if (parent) parent.add(mesh);
    this.setPass(1);
  }

  /** Shows the tool marker at vertex `vertex` of `toolpaths`, or hides it. */
  setMarker(toolpaths: Toolpaths, vertex: number | null, origin: readonly [number, number]) {
    this.#toolMarker.visible = vertex !== null;
    if (vertex !== null) {
      const [x, y, z] = toolpaths.values.subarray(vertex * VERTEX_VALUES.length);
      placeToolMarker(this.#toolMarker, x + origin[0], y + origin[1], z);
    }
  }

  setPreviewView(view: ToolpathFilter) {
    this.#previewView = view;
    if (this.#mesh) applyPreviewView(this.#mesh, view);
  }

  /** GCodeViewer::set_clipping_plane (`GCodeViewer.cpp:2494-2501`): flipped for the shader discard. */
  setClippingPlane(plane: SectionPlaneData | null) {
    const value = plane
      ? ([-plane.normal[0], -plane.normal[1], -plane.normal[2], plane.offset] as const)
      : ([0, 0, 0, 1] as const);
    (this.#gl.toolpaths.uniforms.clipping_plane.value as THREE.Vector4).set(...value);
    (this.#gl.optionMarkers.uniforms.clipping_plane.value as THREE.Vector4).set(...value);
  }

  /** Preview uniforms (`GLCanvas3D.cpp:10082-10098`, `ViewerImpl.cpp:2265-2274`). */
  setRealistic(options: {
    gloss: number;
    shadowMap: THREE.Texture | null;
    shadowLightVP: THREE.Matrix4;
    shadowIntensity: number;
    lightTopDir: THREE.Vector3;
    exposure: number;
    saturation: number;
  }) {
    const material = this.#gl.toolpaths;
    material.uniforms.gloss_strength.value = options.gloss;
    material.uniforms.shadow_map.value = options.shadowMap;
    material.uniforms.shadow_light_vp.value.copy(options.shadowLightVP);
    material.uniforms.shadow_intensity.value = options.shadowIntensity;
    material.uniforms.light_top_dir.value.copy(options.lightTopDir);
    material.uniforms.exposure.value = options.exposure;
    material.uniforms.saturation.value = options.saturation;
    this.setPass(1);
  }

  #ensureCasterMaterial() {
    if (!this.#casterMaterial) {
      this.#casterMaterial = new THREE.ShaderMaterial({
        glslVersion: THREE.GLSL3,
        vertexShader: CASTER_VERTEX,
        fragmentShader: CASTER_FRAGMENT,
        uniforms: { ...this.#gl.toolpaths.uniforms },
        colorWrite: false,
        depthWrite: true,
        depthTest: true,
        depthFunc: THREE.LessDepth,
        side: THREE.DoubleSide,
        polygonOffset: true,
        polygonOffsetFactor: 4,
        polygonOffsetUnits: 4,
        transparent: false,
        blending: THREE.NoBlending,
      });
    }
    return this.#casterMaterial;
  }

  #ensureCaster() {
    if (this.#casterGeometry || !this.#mesh) return;
    const source = this.#mesh.geometry as THREE.InstancedBufferGeometry;
    const capacity = (source.getAttribute("aSegment") as THREE.InstancedBufferAttribute).array.length;
    const geometry = new THREE.InstancedBufferGeometry();
    geometry.setAttribute("position", new THREE.BufferAttribute(new Float32Array([0, 1, 2, 3, 4, 5]), 1));
    geometry.setAttribute("aSegment", new THREE.InstancedBufferAttribute(new Uint32Array(capacity), 1));
    geometry.instanceCount = 0;
    geometry.boundingBox = source.boundingBox?.clone() ?? null;
    geometry.boundingSphere = source.boundingSphere?.clone() ?? new THREE.Sphere();
    const mesh = new THREE.Mesh(geometry, this.#ensureCasterMaterial());
    mesh.matrixAutoUpdate = false;
    mesh.matrixWorldAutoUpdate = false;
    mesh.frustumCulled = false;
    this.#casterGeometry = geometry;
    this.#casterMesh = mesh;
    this.#updateCaster();
  }

  #updateCaster() {
    const geometry = this.#casterGeometry;
    if (!geometry) return;
    const attribute = geometry.getAttribute("aSegment") as THREE.InstancedBufferAttribute;
    const array = attribute.array as Uint32Array;
    const enabled = this.#enabled;
    const tags = this.#tags;
    let count = 0;
    if (enabled && tags) {
      for (const id of enabled) {
        const type = tags[4 * (id + 1) + 1];
        if (type === EXTRUDE || type === TRAVEL) array[count++] = id;
      }
    }
    geometry.instanceCount = count;
    if (count > 0) {
      attribute.clearUpdateRanges();
      attribute.addUpdateRange(0, count);
      attribute.needsUpdate = true;
    }
  }

  /** The toolpath depth caster for the Preview shadow map; extrusions and travels only (`ViewerImpl.cpp:1526-1533`). */
  shadowCaster(): { mesh: THREE.Mesh; material: THREE.ShaderMaterial } | null {
    const mesh = this.#mesh;
    if (!mesh || !mesh.visible || !(mesh.material as THREE.Material).visible) return null;
    this.#ensureCaster();
    const geometry = this.#casterGeometry;
    if (!geometry || geometry.instanceCount === 0) return null;
    mesh.updateMatrixWorld(true);
    const casterMesh = this.#casterMesh!;
    casterMesh.matrix.copy(mesh.matrix);
    casterMesh.matrixWorld.copy(mesh.matrixWorld);
    return { mesh: casterMesh, material: this.#ensureCasterMaterial() };
  }

  boundingBox(): THREE.Box3 | null {
    return this.#mesh ? this.#mesh.geometry.boundingBox!.clone().translate(this.#mesh.position) : null;
  }

  dispose() {
    disposeTree(this.#toolMarker);
    if (this.#mesh) releaseToolpathMesh(this.#mesh);
    this.#casterGeometry?.dispose();
    this.#casterGeometry = null;
    this.#casterMesh = null;
    this.#casterMaterial?.dispose();
    this.#casterMaterial = null;
  }
}
