import * as THREE from "three";
import type { PrimeTowerPreview } from "@ares-slicer/wasm";

/** `GLVolumeCollection::load_wipe_tower_preview` (3DScene.cpp:988-1053). */
export class PrimeTowers extends THREE.Group {
  set(towers: PrimeTowerPreview[], material: (filament: number) => THREE.Material) {
    for (const tower of this.children)
      for (const mesh of tower.children as THREE.Mesh[]) {
        mesh.geometry.dispose();
        (mesh.material as THREE.Material).dispose();
      }
    this.clear();
    for (const {
      position,
      rotation,
      size: [width, depth, height],
      filaments,
      brim,
    } of towers) {
      const tower = new THREE.Group();
      tower.position.set(position[0], position[1], 0);
      tower.rotation.z = THREE.MathUtils.degToRad(rotation);
      const slab = depth / filaments.length;
      // GLVolumeCollection::render keeps writing depth and culls back faces in its transparent pass (3DScene.cpp:1225-1236).
      const translucent = (filament: number) =>
        Object.assign(material(filament).clone(), {
          opacity: 0.66,
          transparent: true,
          depthWrite: true,
          side: THREE.FrontSide,
        });
      filaments.forEach((filament, index) => {
        const box = new THREE.BoxGeometry(width, slab, height);
        box.translate(width / 2, slab * (index + 0.5), height / 2);
        tower.add(new THREE.Mesh(box, translucent(filament)));
      });
      if (brim) {
        const outline = new THREE.Shape(brim.map(([x, y]) => new THREE.Vector2(x, y)));
        const skirt = new THREE.ExtrudeGeometry(outline, { depth: 0.2, bevelEnabled: false });
        tower.add(new THREE.Mesh(skirt, translucent(filaments[0])));
      }
      this.add(tower);
    }
  }
}
