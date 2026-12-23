import * as THREE from "three";
import type { GizmoFrame } from "./handleFrame";

/** `GLGizmoBase::AXES_COLOR` (ColorRGBA::X/Y/Z), the Bed3D axis colours. */
const AXIS_COLORS = [0xff3c5b, 0x64c818, 0x2f88e9];
/** `space_size = 20 * INV_ZOOM`: the grabbers sit 20 screen pixels past the selection's box (GLGizmoMove.cpp:144). */
const OFFSET_PX = 20;
/** Half the 44 px touch target. */
const SLEEVE_PX = 22;

/**
 * GLGizmoMove3D (GLGizmoMove.cpp:130-200): from the box frame's centre, one arrow per frame axis
 * to a grabber just past the box, sized in `pixel`s at the box centre. Each arrow carries its
 * axis index in `userData.axisIndex`; an invisible 44 px sphere round the tip is the grabber.
 */
export function buildMoveGizmo(frame: GizmoFrame, pixel: number) {
  const { center, half, axes } = frame;
  const gizmo = new THREE.Group();
  const tips: THREE.Vector3[] = [];
  axes.forEach((axis, index) => {
    const length = half.getComponent(index) + OFFSET_PX * pixel;
    const tipLength = 12 * pixel;
    const arrow = new THREE.Group();
    const material = new THREE.MeshBasicMaterial({
      color: AXIS_COLORS[index],
      depthTest: false,
      side: THREE.DoubleSide,
    });
    const stem = new THREE.Mesh(
      new THREE.CylinderGeometry(pixel, pixel, length, 8).translate(0, length / 2, 0),
      material,
    );
    const tip = new THREE.Mesh(
      new THREE.ConeGeometry(5 * pixel, tipLength, 16).translate(0, length + tipLength / 2, 0),
      material,
    );
    // Only the grabber at the tip takes a press (GLGizmoMove3D::m_grabbers), not the connection.
    const sleeve = new THREE.Mesh(
      new THREE.SphereGeometry(SLEEVE_PX * pixel, 12, 8).translate(0, length + tipLength / 2, 0),
      new THREE.MeshBasicMaterial({ visible: false }),
    );
    arrow.add(stem, tip, sleeve);
    for (const mesh of [stem, tip, sleeve]) {
      mesh.userData.axisIndex = index;
      mesh.renderOrder = 1;
    }
    // Cylinders stand along +y: turn each onto its frame axis.
    arrow.quaternion.setFromUnitVectors(new THREE.Vector3(0, 1, 0), axis);
    gizmo.add(arrow);
    tips.push(center.clone().addScaledVector(axis, length + tipLength / 2));
  });
  gizmo.position.copy(center);
  return { gizmo, tips };
}
