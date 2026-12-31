// The @ares-slicer/wasm PlaterSession client driven from the test: each call is one session
// method, and edits return the session layout (instance matrices and plates).
import { AresSlicer, type InstanceKey, type PlaterSession } from "@ares-slicer/wasm";
import AresWorker from "@ares-slicer/wasm/worker?worker";
import wasmUrl from "@ares-slicer/wasm/ares_wasm_bg.wasm?url";

const slicer = new AresSlicer({ worker: new AresWorker(), wasmUrl });
let session: PlaterSession;

type CutChoice = "keepOrientation" | "placeOnCut" | "flip";
type AlignTypeName = "front" | "back" | "left" | "right" | "centerX" | "centerY" | "bottom" | "centerZ" | "top";
type DistributeTypeName = "x" | "y" | "z";
type CutPlacement = { upper?: CutChoice; lower?: CutChoice };
type CutPlane = number | { center: number[]; rotation: number[] };
type Dowel = {
  center: [number, number];
  radius: number;
  depthPerSide: number;
  radiusTolerance: number;
  heightTolerance: number;
};
type CutArgs =
  | [
      object: number,
      instance: number,
      plane: CutPlane,
      keepUpper: boolean,
      keepLower: boolean,
      placement?: CutPlacement,
    ]
  | [object: number, instance: number, plane: CutPlane, result: { keepAsParts: true }]
  | [object: number, instance: number, z: number, result: { dowel: Dowel }];

const plater = {
  async load(bytes: number[], filename: string) {
    session = await slicer.createPlaterSession(new Uint8Array(bytes), filename);
    const { objects, plates } = await session.scene();
    return { objects: objects.map(({ instances }) => ({ instances })), plates };
  },
  async loadMultipart(bytes: number[]) {
    session = await slicer.createPlaterSessionFromStlFiles(
      ["first.stl", "second.stl"].map((name) => ({ name, bytes: new Uint8Array(bytes) })),
      { asMultipart: true, autoDrop: true },
    );
  },
  async scene() {
    const { positions, indices, ...scene } = await session.scene();
    return { ...scene, positions: Array.from(positions), indices: Array.from(indices) };
  },
  cut: (...args: CutArgs) => (session as unknown as { cut: (...args: CutArgs) => Promise<unknown> }).cut(...args),
  alignParts: (
    object: number,
    instance: number,
    volumes: number[],
    mode: "instance" | "volume",
    alignType: AlignTypeName,
    parent: "selection" | "plate" = "selection",
    coordinates: "world" | "object" = "world",
  ) => session.alignParts(object, instance, volumes, mode, alignType, parent, coordinates),
  distributeParts: (
    object: number,
    instance: number,
    volumes: number[],
    mode: "instance" | "volume",
    distributeType: DistributeTypeName,
    coordinates: "world" | "object" = "world",
  ) => session.distributeParts(object, instance, volumes, mode, distributeType, coordinates),
  alignInstances: (
    instances: [number, number][],
    alignType: AlignTypeName,
    parent: "selection" | "plate",
    coordinates: "world" | "object",
  ) => session.alignInstances(instances, alignType, parent, coordinates),
  distributeInstances: (
    instances: [number, number][],
    distributeType: DistributeTypeName,
    coordinates: "world" | "object",
  ) => session.distributeInstances(instances, distributeType, coordinates),
  fillBedWithCopies: async (object: number, instance: number, settings?: unknown) =>
    session.fillBedWithCopies(
      object,
      instance,
      (settings as Parameters<PlaterSession["fillBedWithCopies"]>[2]) ?? (await session.arrangeSettings()).defaults,
    ),
  fillBedWithInstances: async (object: number, instance: number, settings?: unknown) =>
    session.fillBedWithInstances(
      object,
      instance,
      (settings as Parameters<PlaterSession["fillBedWithInstances"]>[2]) ?? (await session.arrangeSettings()).defaults,
    ),
  splitToObjects: (object: number, keepZ = false) => session.splitToObjects(object, keepZ),
  wouldSplitLeaveFloatingParts: (object: number) => session.wouldSplitLeaveFloatingParts(object),
  increaseInstances: (object: number, num = 1) => session.increaseInstances(object, num),
  setNumberOfCopies: (object: number, num: number) => session.setNumberOfCopies(object, num),
  splitToParts: (object: number, volume: number) =>
    (session as unknown as { splitToParts: (object: number, volume: number) => Promise<unknown> }).splitToParts(
      object,
      volume,
    ),
  centerObject: (object: number) =>
    (session as unknown as { centerObject: (object: number) => Promise<unknown> }).centerObject(object),
  centerObjects: (objects: number[]) =>
    (session as unknown as { centerObjects: (objects: number[]) => Promise<unknown> }).centerObjects(objects),
  alignFront: (objects: number[]) =>
    (session as unknown as { align: (alignType: AlignTypeName, objects: number[]) => Promise<unknown> }).align(
      "front",
      objects,
    ),
  alignBack: (objects: number[]) =>
    (session as unknown as { align: (alignType: AlignTypeName, objects: number[]) => Promise<unknown> }).align(
      "back",
      objects,
    ),
  alignLeft: (objects: number[]) =>
    (session as unknown as { align: (alignType: AlignTypeName, objects: number[]) => Promise<unknown> }).align(
      "left",
      objects,
    ),
  alignRight: (objects: number[]) =>
    (session as unknown as { align: (alignType: AlignTypeName, objects: number[]) => Promise<unknown> }).align(
      "right",
      objects,
    ),
  alignCenterX: (objects: number[]) =>
    (session as unknown as { align: (alignType: AlignTypeName, objects: number[]) => Promise<unknown> }).align(
      "centerX",
      objects,
    ),
  alignCenterY: (objects: number[]) =>
    (session as unknown as { align: (alignType: AlignTypeName, objects: number[]) => Promise<unknown> }).align(
      "centerY",
      objects,
    ),
  alignBottom: (objects: number[]) =>
    (session as unknown as { align: (alignType: AlignTypeName, objects: number[]) => Promise<unknown> }).align(
      "bottom",
      objects,
    ),
  alignTop: (objects: number[]) =>
    (session as unknown as { align: (alignType: AlignTypeName, objects: number[]) => Promise<unknown> }).align(
      "top",
      objects,
    ),
  alignCenterZ: (objects: number[]) =>
    (session as unknown as { align: (alignType: AlignTypeName, objects: number[]) => Promise<unknown> }).align(
      "centerZ",
      objects,
    ),
  alignToPlate: (alignType: AlignTypeName, objects: number[]) =>
    (
      session as unknown as {
        align: (alignType: AlignTypeName, objects: number[], parent: string) => Promise<unknown>;
      }
    ).align(alignType, objects, "plate"),
  distributeX: (objects: number[]) =>
    (
      session as unknown as {
        distribute: (distributeType: DistributeTypeName, objects: number[]) => Promise<unknown>;
      }
    ).distribute("x", objects),
  distributeY: (objects: number[]) =>
    (
      session as unknown as {
        distribute: (distributeType: DistributeTypeName, objects: number[]) => Promise<unknown>;
      }
    ).distribute("y", objects),
  distributeZ: (objects: number[]) =>
    (
      session as unknown as {
        distribute: (distributeType: DistributeTypeName, objects: number[]) => Promise<unknown>;
      }
    ).distribute("z", objects),
  dropObjects: (selection: InstanceKey[]) => session.dropObjects(selection),
  dropParts: (parts: [number, number, number][]) => session.dropParts(parts),
  togglePrintable: (object: number, instance: number | undefined) =>
    (
      session as unknown as {
        togglePrintable: (object: number, instance: number | undefined) => Promise<unknown>;
      }
    ).togglePrintable(object, instance),
  setPrintable: (objects: number[], value: boolean) =>
    (session as unknown as { setPrintable: (objects: number[], value: boolean) => Promise<unknown> }).setPrintable(
      objects,
      value,
    ),
  toggleAutoDrop: (objects: number[]) =>
    (session as unknown as { toggleAutoDrop: (objects: number[]) => Promise<unknown> }).toggleAutoDrop(objects),
  setAutoDrop: (objects: number[], value: boolean) =>
    (session as unknown as { setAutoDrop: (objects: number[], value: boolean) => Promise<unknown> }).setAutoDrop(
      objects,
      value,
    ),
  cloneObjects: (selection: InstanceKey[], count: number, arrange: boolean, settings: unknown) =>
    (
      session as unknown as {
        cloneObjects: (
          selection: InstanceKey[],
          count: number,
          arrange: boolean,
          settings: unknown,
        ) => Promise<unknown>;
      }
    ).cloneObjects(selection, count, arrange, settings),
  copySelection: (selection: InstanceKey[]) => session.copySelection(selection),
  cutSelection: (selection: InstanceKey[]) => session.cutSelection(selection),
  deleteSelection: (selection: InstanceKey[]) => session.deleteSelection(selection),
  pasteClipboard: () => session.pasteClipboard(),
  defaultArrangeSettings: async () => (await session.arrangeSettings()).defaults,
  translate: (object: number, instance: number, displacement: [number, number, number]) =>
    session.translate(object, instance, displacement),
  setPosition: (object: number, instance: number, axis: 0 | 1 | 2, value: number) =>
    session.setPosition(object, instance, axis, value),
  rotate: (object: number, instance: number, radians: [number, number, number]) =>
    session.rotate(object, instance, radians),
  layOnFacePlanes: (object: number, instance: number) => session.layOnFacePlanes(object, instance),
  layOnFace: (object: number, instance: number, normal: [number, number, number]) =>
    session.layOnFace(object, instance, normal),
  autoOrient: (selectedObject: number | null, currentPlate: number | null) =>
    session.autoOrient(selectedObject, currentPlate),
  lockPlate: (index: number, locked: boolean) => session.lockPlate(index, locked),
  absoluteRotation: (object: number, instance: number) => session.absoluteRotation(object, instance),
  setAbsoluteRotation: (object: number, instance: number, axis: 0 | 1 | 2, degrees: number) =>
    session.setAbsoluteRotation(object, instance, axis, degrees),
  addPlate: () => session.addPlate(),
  deletePlate: (index: number) => session.deletePlate(index),
  deleteObject: (object: number) => session.deleteObject(object),
  addPart: (
    object: number,
    instance: number,
    shape: "Cube" | "Cylinder" | "Sphere" | "Cone" | "Torus",
    size: number[],
  ) => session.addPart(object, instance, shape, size, "ModelPart"),
  async backup(overrides: Record<string, string | string[]> = {}) {
    const result = await session.backup(overrides);
    return {
      manifest: Array.from(result.manifest),
      written: result.written.map((member) => ({ name: member.name, bytes: Array.from(member.bytes) })),
      removed: result.removed,
    };
  },
  backupWithProfiles: (catalog: string, selection: unknown, options: unknown) =>
    session.backupWithProfiles(
      catalog,
      selection as Parameters<PlaterSession["backupWithProfiles"]>[1],
      options as Parameters<PlaterSession["backupWithProfiles"]>[2],
    ),
  forgetBackup: () => session.forgetBackup(),
  async backupArchive(manifest: number[], members: { name: string; bytes: number[] }[]) {
    const manifestBytes = new Uint8Array(manifest);
    const memberBytes = members.map((member) => new Uint8Array(member.bytes));
    const pending = slicer.backupArchive(
      manifestBytes,
      members.map((member, index) => ({ name: member.name, bytes: memberBytes[index] })),
    );
    const archive = await pending;
    const detached =
      manifestBytes.buffer.byteLength === 0 && memberBytes.every((bytes) => bytes.buffer.byteLength === 0);
    return { archive: Array.from(archive), detached };
  },
  saveProject: async () => Array.from(await session.saveProject()),
  async slice(plate: number) {
    return new TextDecoder().decode((await session.slice(plate)).gcode);
  },
  async sliceWithConflict(plate: number) {
    const result = await session.slice(plate);
    return {
      gcode: new TextDecoder().decode(result.gcode),
      pathConflict: Reflect.get(result, "pathConflict") ?? null,
    };
  },
};

Object.assign(window, { plater });
await slicer.ready();
document.querySelector("output")!.textContent = "ready";
