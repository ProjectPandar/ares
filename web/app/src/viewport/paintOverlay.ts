import * as THREE from "three";

/** The painting gizmo's brush cursor (`GLGizmoPainterBase::render_cursor`) and overhang slope shading. */
export class PaintOverlay {
  readonly #cursor = new THREE.Group();
  readonly #ring: THREE.Mesh;
  readonly #sphere: THREE.Mesh;
  readonly #slope = new THREE.Group();
  readonly #camera: THREE.Camera;
  readonly #material = new THREE.ShaderMaterial({
    transparent: true,
    depthWrite: false,
    side: THREE.DoubleSide,
    polygonOffset: true,
    polygonOffsetFactor: -1,
    polygonOffsetUnits: -1,
    uniforms: { limit: { value: -1.0 }, color: { value: new THREE.Color(0.32, 0.55, 0.95) } },
    vertexShader: `
      varying vec3 vWorld;
      void main() {
        vec4 world = modelMatrix * vec4(position, 1.0);
        vWorld = world.xyz;
        gl_Position = projectionMatrix * viewMatrix * world;
      }`,
    fragmentShader: `
      uniform float limit;
      uniform vec3 color;
      varying vec3 vWorld;
      void main() {
        vec3 n = normalize(cross(dFdx(vWorld), dFdy(vWorld)));
        if (dot(n, vec3(0.0, 0.0, 1.0)) >= limit) discard;
        gl_FragColor = vec4(color, 0.38);
      }`,
  });

  constructor(scene: THREE.Scene, camera: THREE.Camera) {
    this.#camera = camera;
    const ringGeometry = new THREE.RingGeometry(0.9, 1.0, 48);
    const ringMaterial = new THREE.MeshBasicMaterial({
      color: 0x2f88e9,
      side: THREE.DoubleSide,
      transparent: true,
      opacity: 0.95,
      depthTest: false,
    });
    this.#ring = new THREE.Mesh(ringGeometry, ringMaterial);
    this.#ring.renderOrder = 1000;
    const sphereGeometry = new THREE.SphereGeometry(1, 16, 12);
    const sphereMaterial = new THREE.MeshBasicMaterial({
      color: 0x2f88e9,
      wireframe: true,
      transparent: true,
      opacity: 0.9,
      depthTest: false,
    });
    this.#sphere = new THREE.Mesh(sphereGeometry, sphereMaterial);
    this.#sphere.renderOrder = 1000;
    this.#cursor.add(this.#ring, this.#sphere);
    this.#cursor.visible = false;
    scene.add(this.#cursor, this.#slope);
  }

  setCursor(shape: "circle" | "sphere" | null, point: [number, number, number] | null, radius: number, color?: string) {
    this.#cursor.visible = shape !== null && point !== null;
    if (!this.#cursor.visible || !point) return;
    const tint = color ?? "#2f88e9";
    (this.#ring.material as THREE.MeshBasicMaterial).color.set(tint);
    (this.#sphere.material as THREE.MeshBasicMaterial).color.set(tint);
    this.#ring.visible = shape === "circle";
    this.#sphere.visible = shape === "sphere";
    this.#cursor.position.set(point[0], point[1], point[2]);
    this.#ring.scale.setScalar(radius);
    this.#sphere.scale.setScalar(radius);
    this.#ring.quaternion.copy(this.#camera.quaternion);
  }

  /** `GLGizmoPainterBase`'s `use_slope` highlight (`normal_z = -cos(limit)`). */
  setSlope(group: THREE.Object3D | undefined, angleDeg: number | null) {
    this.clearSlope();
    if (!group || angleDeg === null) return;
    const limit = -Math.cos((Math.min(Math.max(angleDeg, 0), 90) * Math.PI) / 180);
    group.updateMatrixWorld(true);
    for (const node of group.children) {
      if (!(node instanceof THREE.Mesh) || node.userData.volumeType !== "ModelPart") continue;
      const overlay = new THREE.Mesh(node.userData.baseGeometry as THREE.BufferGeometry, this.#material);
      overlay.matrixAutoUpdate = false;
      overlay.matrix.copy(node.matrixWorld);
      overlay.matrixWorld.copy(node.matrixWorld);
      overlay.renderOrder = 10;
      this.#slope.add(overlay);
    }
    this.#material.uniforms.limit.value = limit;
  }

  clearSlope() {
    this.#slope.clear();
  }

  dispose() {
    this.#ring.geometry.dispose();
    (this.#ring.material as THREE.Material).dispose();
    this.#sphere.geometry.dispose();
    (this.#sphere.material as THREE.Material).dispose();
    this.#material.dispose();
    this.clearSlope();
  }
}
