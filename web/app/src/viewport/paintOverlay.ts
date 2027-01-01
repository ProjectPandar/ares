import * as THREE from "three";

/** The painting gizmo's brush cursor (`GLGizmoPainterBase::render_cursor`). */
export class PaintOverlay {
  readonly #cursor = new THREE.Group();
  readonly #ring: THREE.Mesh;
  readonly #sphere: THREE.Mesh;
  readonly #camera: THREE.Camera;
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
    scene.add(this.#cursor);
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

  dispose() {
    this.#ring.geometry.dispose();
    (this.#ring.material as THREE.Material).dispose();
    this.#sphere.geometry.dispose();
    (this.#sphere.material as THREE.Material).dispose();
  }
}
