import * as THREE from "three";
import { fxaaMaterial } from "./fxaa";
import { ssaoMaterial } from "./ssao";

/**
 * Offscreen target for SSAO and the finished-canvas input for FXAA (`GLCanvas3D.cpp:8835-8940`).
 * The scene target exists only while SSAO is on; FXAA alone copies the canvas.
 */
export class PostProcess {
  readonly #quadScene = new THREE.Scene();
  readonly #quadCamera = new THREE.OrthographicCamera(-1, 1, 1, -1, 0, 1);
  readonly #quad = new THREE.Mesh(new THREE.PlaneGeometry(2, 2));
  #target: THREE.WebGLRenderTarget | null = null;
  #fxaaTexture: THREE.FramebufferTexture | null = null;
  #fxaa: THREE.ShaderMaterial | null = null;
  #ssao: THREE.ShaderMaterial | null = null;
  #width = 0;
  #height = 0;
  #passes = 0;

  constructor() {
    this.#quad.frustumCulled = false;
    this.#quad.matrixAutoUpdate = false;
    this.#quadScene.add(this.#quad);
  }

  get targetAllocated() {
    return this.#target !== null;
  }

  get passes() {
    return this.#passes;
  }

  #ensureTarget(width: number, height: number) {
    if (this.#target && this.#width === width && this.#height === height) return this.#target;
    if (!this.#target) {
      const target = new THREE.WebGLRenderTarget(width, height, {
        depthBuffer: true,
        stencilBuffer: false,
        minFilter: THREE.LinearFilter,
        magFilter: THREE.LinearFilter,
        generateMipmaps: false,
      });
      // Three writes linear colours into an ordinary render target; this keeps the canvas' sRGB output and the same programs.
      (target as unknown as { isXRRenderTarget: boolean }).isXRRenderTarget = true;
      target.texture.colorSpace = THREE.SRGBColorSpace;
      target.texture.internalFormat = "RGBA8";
      target.texture.generateMipmaps = false;
      target.texture.minFilter = THREE.LinearFilter;
      target.texture.magFilter = THREE.LinearFilter;
      target.texture.wrapS = THREE.ClampToEdgeWrapping;
      target.texture.wrapT = THREE.ClampToEdgeWrapping;
      target.depthTexture = new THREE.DepthTexture(width, height, THREE.UnsignedIntType);
      target.depthTexture.format = THREE.DepthFormat;
      target.depthTexture.minFilter = THREE.NearestFilter;
      target.depthTexture.magFilter = THREE.NearestFilter;
      target.depthTexture.wrapS = THREE.ClampToEdgeWrapping;
      target.depthTexture.wrapT = THREE.ClampToEdgeWrapping;
      this.#target = target;
    } else {
      this.#target.setSize(width, height);
    }
    this.#width = width;
    this.#height = height;
    return this.#target;
  }

  #ensureFxaaTexture(width: number, height: number) {
    if (this.#fxaaTexture && this.#fxaaTexture.image.width === width && this.#fxaaTexture.image.height === height)
      return this.#fxaaTexture;
    this.#fxaaTexture?.dispose();
    const texture = new THREE.FramebufferTexture(width, height);
    texture.minFilter = THREE.LinearFilter;
    texture.magFilter = THREE.LinearFilter;
    texture.wrapS = THREE.ClampToEdgeWrapping;
    texture.wrapT = THREE.ClampToEdgeWrapping;
    this.#fxaaTexture = texture;
    return texture;
  }

  #quadMaterial() {
    this.#fxaa ??= fxaaMaterial();
    return this.#fxaa;
  }

  #ssaoMaterial() {
    this.#ssao ??= ssaoMaterial();
    return this.#ssao;
  }

  ssao(renderer: THREE.WebGLRenderer, camera: THREE.PerspectiveCamera, width: number, height: number) {
    const target = this.#target;
    if (!target) return;
    const material = this.#ssaoMaterial();
    material.uniforms.colorTexture.value = target.texture;
    material.uniforms.depthTexture.value = target.depthTexture;
    material.uniforms.invTexSize.value.set(1 / width, 1 / height);
    material.uniforms.zFar.value = camera.far;
    material.uniforms.isOutline.value = false;
    material.uniforms.invProjectionMatrix.value.copy(camera.projectionMatrixInverse);
    const viewRot = new THREE.Matrix3().setFromMatrix4(camera.matrixWorldInverse);
    material.uniforms.upView.value.set(0, 0, 1).applyMatrix3(viewRot).normalize();
    this.#renderQuad(renderer, material);
  }

  #renderQuad(renderer: THREE.WebGLRenderer, material: THREE.ShaderMaterial) {
    const previousAutoClear = renderer.autoClear;
    renderer.setRenderTarget(null);
    renderer.autoClear = false;
    this.#quad.material = material;
    renderer.render(this.#quadScene, this.#quadCamera);
    renderer.autoClear = previousAutoClear;
    this.#passes++;
  }

  begin(renderer: THREE.WebGLRenderer, width: number, height: number) {
    const target = this.#ensureTarget(width, height);
    renderer.setRenderTarget(target);
    renderer.autoClear = true;
    return target;
  }

  fxaa(renderer: THREE.WebGLRenderer, width: number, height: number) {
    const texture = this.#ensureFxaaTexture(width, height);
    renderer.setRenderTarget(null);
    renderer.copyFramebufferToTexture(texture);
    const material = this.#quadMaterial();
    material.uniforms.uniformTexture.value = texture;
    material.uniforms.invTexSize.value.set(1 / width, 1 / height);
    this.#renderQuad(renderer, material);
  }

  release(ssao: boolean, fxaa: boolean) {
    if (!ssao && this.#target) {
      this.#target.dispose();
      this.#target = null;
    }
    if (!fxaa && this.#fxaaTexture) {
      this.#fxaaTexture.dispose();
      this.#fxaaTexture = null;
    }
    if (!ssao && !fxaa) {
      this.#width = 0;
      this.#height = 0;
    }
  }

  dispose() {
    this.release(false, false);
    this.#fxaa?.dispose();
    this.#fxaa = null;
    this.#ssao?.dispose();
    this.#ssao = null;
    this.#quad.geometry.dispose();
  }
}
