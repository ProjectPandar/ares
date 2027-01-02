import * as THREE from "three";

export type CameraProjection = "perspective" | "orthographic";

/**
 * One plater camera whose runtime flags and projection matrix switch between
 * `Camera::EType::Perspective` and `Ortho` (`Camera.cpp:51-60,292-361`).
 * Three's Raycaster and renderer read the `is*Camera` flags and the matrix, so
 * every existing consumer keeps its `THREE.PerspectiveCamera` annotation.
 */
export class ViewCamera extends THREE.PerspectiveCamera {
  projection: CameraProjection = "perspective";
  /** Target-plane half-height at zoom 1 in orthographic mode (`Camera.cpp:305-319`). */
  orthoHalfHeight = 1;
  /** `m_prevent_auto_type` (`Camera.hpp:61`): a manual selection pins the projection. */
  preventAutoType = true;
  /** `auto_perspective` (`AppConfig.cpp:265-266`). */
  autoPerspective = false;

  constructor(fov = 35, aspect = 1, near = 0.5, far = 20000) {
    super(fov, aspect, near, far);
    Object.defineProperty(this, "isPerspectiveCamera", {
      configurable: true,
      enumerable: true,
      get: () => this.projection === "perspective",
    });
    Object.defineProperty(this, "isOrthographicCamera", {
      configurable: true,
      enumerable: true,
      get: () => this.projection === "orthographic",
    });
  }

  /** `Camera::set_type`: keep the target-plane size by capturing the current perspective extent. */
  setProjection(projection: CameraProjection, target: THREE.Vector3) {
    if (this.projection === projection) return;
    const halfHeight = this.position.distanceTo(target) * Math.tan(THREE.MathUtils.degToRad(this.fov / 2));
    if (projection === "orthographic") this.orthoHalfHeight = halfHeight;
    else this.zoom *= halfHeight / this.orthoHalfHeight;
    this.projection = projection;
    this.preventAutoType = true;
    this.updateProjectionMatrix();
    this.updateMatrixWorld();
  }

  setAutoPerspective(enabled: boolean) {
    this.autoPerspective = enabled;
  }

  /** `Camera::auto_type` (`Camera.cpp:71-85`); true when the projection changed. */
  autoType(preferred: CameraProjection, target: THREE.Vector3): boolean {
    if (!this.autoPerspective) return false;
    if (preferred === "perspective" && this.preventAutoType) return false;
    if (this.projection === preferred) {
      this.preventAutoType = false;
      return false;
    }
    this.setProjection(preferred, target);
    this.preventAutoType = false;
    return true;
  }

  copy(source: ViewCamera) {
    super.copy(source);
    this.projection = source.projection;
    this.orthoHalfHeight = source.orthoHalfHeight;
    this.preventAutoType = source.preventAutoType;
    this.autoPerspective = source.autoPerspective;
    this.updateProjectionMatrix();
    return this;
  }

  updateProjectionMatrix() {
    if (this.projection !== "orthographic") {
      super.updateProjectionMatrix();
      return;
    }
    const halfHeight = this.orthoHalfHeight / this.zoom;
    const halfWidth = halfHeight * this.aspect;
    let left = -halfWidth;
    let right = halfWidth;
    let top = halfHeight;
    let bottom = -halfHeight;
    const view = this.view;
    if (view !== null && view.enabled) {
      const scaleW = (right - left) / view.fullWidth;
      const scaleH = (top - bottom) / view.fullHeight;
      left += scaleW * view.offsetX;
      right = left + scaleW * view.width;
      top -= scaleH * view.offsetY;
      bottom = top - scaleH * view.height;
    }
    this.projectionMatrix.makeOrthographic(
      left,
      right,
      top,
      bottom,
      this.near,
      this.far,
      this.coordinateSystem,
      this.reversedDepth,
    );
    this.projectionMatrixInverse.copy(this.projectionMatrix).invert();
  }
}

export function isOrthographic(camera: THREE.Camera): boolean {
  return (camera as ViewCamera).projection === "orthographic";
}

/** Visible half-height of the target plane: `m_distance * tan(fov / 2) / zoom` or `get_inv_zoom` in Ortho. */
export function viewHalfHeightAtTarget(camera: THREE.PerspectiveCamera, target: THREE.Vector3): number {
  const view = camera as ViewCamera;
  if (view.projection === "orthographic") return view.orthoHalfHeight / camera.zoom;
  return (camera.position.distanceTo(target) * Math.tan(THREE.MathUtils.degToRad(camera.fov / 2))) / camera.zoom;
}

/** World units of one CSS pixel on the plane through `point` (`Camera.cpp:292-331`). */
export function worldUnitsPerPixel(camera: THREE.PerspectiveCamera, point: THREE.Vector3, height: number): number {
  const view = camera as ViewCamera;
  const pixels = Math.max(height, 1);
  if (view.projection === "orthographic") {
    return (2 * view.orthoHalfHeight) / view.zoom / pixels;
  }
  const depth = point.clone().sub(camera.position).dot(camera.getWorldDirection(new THREE.Vector3()));
  const visible = (2 * Math.max(depth, camera.near) * Math.tan(THREE.MathUtils.degToRad(camera.fov) / 2)) / camera.zoom;
  return visible / pixels;
}

/** Screen shift that keeps the mouse world point fixed while zooming (`GLCanvas3D.cpp:4647-4665`). */
export function zoomToMouseShift(
  camera: THREE.PerspectiveCamera,
  target: THREE.Vector3,
  canvas: HTMLCanvasElement,
  clientX: number,
  clientY: number,
  nearDepth: number,
): THREE.Vector3 | null {
  const rect = canvas.getBoundingClientRect();
  if (!(rect.width > 0) || !(rect.height > 0)) return null;
  const ndcX = ((clientX - rect.left) / rect.width) * 2 - 1;
  const ndcY = -(((clientY - rect.top) / rect.height) * 2 - 1);
  const right = new THREE.Vector3().setFromMatrixColumn(camera.matrixWorld, 0);
  const up = new THREE.Vector3().setFromMatrixColumn(camera.matrixWorld, 1);
  if (isOrthographic(camera)) {
    const halfHeight = viewHalfHeightAtTarget(camera, target);
    return right.multiplyScalar(ndcX * (rect.width / rect.height) * halfHeight).addScaledVector(up, ndcY * halfHeight);
  }
  const tanY = Math.tan(THREE.MathUtils.degToRad(camera.fov / 2));
  const tanX = tanY * (rect.width / rect.height);
  return right
    .multiplyScalar((ndcX * tanX * nearDepth) / camera.zoom)
    .addScaledVector(up, (ndcY * tanY * nearDepth) / camera.zoom);
}
