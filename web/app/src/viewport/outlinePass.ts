import * as THREE from "three";
import { gouraudOutlineMaterial } from "./gouraudOutline";
import type { ModelMaterials } from "./models";
import type { ShadowUniforms } from "./objectShader";

/**
 * `GLVolume::render_with_outline` (`3DScene.cpp:568-693`): one depth target per viewport
 * sized like the drawing buffer, one depth pass per selected volume and an expanded outline
 * pass sampling that volume's depth (`gouraud.fs` DetectSilho, sampler2D branch).
 */
export class OutlinePass {
  readonly #target: THREE.WebGLRenderTarget;
  readonly #depthScene = new THREE.Scene();
  readonly #depthMesh: THREE.Mesh;
  readonly #outlineScene = new THREE.Scene();
  readonly #outlineMesh: THREE.Mesh;
  readonly #material: THREE.ShaderMaterial;
  readonly #depthMaterial = new THREE.MeshBasicMaterial({
    colorWrite: false,
    depthWrite: true,
    depthTest: true,
    side: THREE.FrontSide,
  });
  #width = 1;
  #height = 1;
  #shadows = false;

  constructor(shadow: ShadowUniforms) {
    const target = new THREE.WebGLRenderTarget(1, 1, {
      depthBuffer: true,
      stencilBuffer: false,
      minFilter: THREE.NearestFilter,
      magFilter: THREE.NearestFilter,
    });
    target.depthTexture = new THREE.DepthTexture(1, 1, THREE.FloatType);
    target.depthTexture.format = THREE.DepthFormat;
    this.#target = target;
    this.#depthMesh = new THREE.Mesh(undefined, this.#depthMaterial);
    this.#depthMesh.matrixAutoUpdate = false;
    this.#depthMesh.matrixWorldAutoUpdate = false;
    this.#depthMesh.frustumCulled = false;
    this.#depthScene.add(this.#depthMesh);
    this.#material = gouraudOutlineMaterial(shadow, false);
    this.#outlineMesh = new THREE.Mesh(undefined, this.#material);
    this.#outlineMesh.matrixAutoUpdate = false;
    this.#outlineMesh.matrixWorldAutoUpdate = false;
    this.#outlineMesh.frustumCulled = false;
    this.#outlineScene.add(this.#outlineMesh);
  }

  setShadows(active: boolean) {
    if (this.#shadows === active) return;
    this.#shadows = active;
    this.#material.defines = active ? { USE_SHADOWS: "" } : {};
    this.#material.needsUpdate = true;
  }

  render(
    renderer: THREE.WebGLRenderer,
    camera: THREE.PerspectiveCamera,
    meshes: readonly THREE.Mesh[],
    materials: ModelMaterials,
    width: number,
    height: number,
  ) {
    if (meshes.length === 0) return;
    if (this.#width !== width || this.#height !== height) {
      this.#width = width;
      this.#height = height;
      this.#target.setSize(width, height);
    }
    const previousTarget = renderer.getRenderTarget();
    const previousAutoClear = renderer.autoClear;
    const previousColor = new THREE.Color();
    renderer.getClearColor(previousColor);
    const previousAlpha = renderer.getClearAlpha();
    this.#material.uniforms.screenSize.value.set(width, height);
    this.#material.uniforms.zNear.value = camera.near;
    this.#material.uniforms.zFar.value = camera.far;
    for (const mesh of meshes) {
      if (mesh.userData.volumeType !== "ModelPart" || !mesh.visible) continue;
      const source = mesh.material as THREE.ShaderMaterial;
      const color = source.uniforms?.uniformColor?.value as THREE.Vector4 | undefined;
      if (!color) continue;
      this.#depthMesh.geometry = mesh.geometry;
      this.#depthMesh.matrix.copy(mesh.matrixWorld);
      this.#depthMesh.matrixWorld.copy(mesh.matrixWorld);
      renderer.setRenderTarget(this.#target);
      renderer.setClearColor(0x000000, 0);
      renderer.autoClear = true;
      renderer.render(this.#depthScene, camera);
      renderer.setRenderTarget(previousTarget);
      this.#outlineMesh.geometry = mesh.geometry;
      this.#outlineMesh.matrix.copy(mesh.matrixWorld);
      this.#outlineMesh.matrixWorld.copy(mesh.matrixWorld);
      this.#material.uniforms.uniformColor.value.copy(color);
      this.#material.uniforms.depthTex.value = this.#target.depthTexture;
      materials.bind(this.#outlineMesh, mesh);
      renderer.setClearColor(previousColor, previousAlpha);
      renderer.autoClear = false;
      renderer.render(this.#outlineScene, camera);
    }
    renderer.autoClear = previousAutoClear;
    renderer.setClearColor(previousColor, previousAlpha);
    renderer.setRenderTarget(previousTarget);
  }

  dispose() {
    this.#target.dispose();
    this.#depthMaterial.dispose();
    this.#material.dispose();
  }
}
