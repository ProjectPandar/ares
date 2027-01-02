import { PlaterGroupingMethods } from "./platerGrouping.js";
import type { PlaterSessionHandle } from "./platerSessionHandle.js";
import type { PresetCatalog } from "./presetCatalog.js";
import type {
  CoordinateType,
  InstanceFrame,
  PlaterLayout,
  ScaleAndSize,
  ScaleEdit,
  SelectionGeometry,
  SelectionMode,
  SelectionTransformOperation,
  SinkingContour,
} from "./types.js";

type Vec3 = [number, number, number];
type Axis = 0 | 1 | 2;

/** Instance geometry edits of a plater session: move, rotate, scale and mirror. */
export class PlaterGeometryMethods extends PlaterGroupingMethods {
  protected constructor(...args: ConstructorParameters<typeof PlaterSessionHandle>) {
    super(...args);
  }

  /**
   * Moves an instance by `displacement` in `coordinates` (`Selection::translate`), then drops it
   * onto the bed unless it now sinks into it (`GLCanvas3D::do_move`) and reassigns it to its plate.
   */
  translate(
    object: number,
    instance: number,
    displacement: Vec3,
    coordinates: CoordinateType = "world",
  ): Promise<PlaterLayout> {
    return this.edit({
      op: "translate",
      object,
      instance,
      displacement,
      coordinates,
    });
  }

  /**
   * Moves, rotates or scales a whole selection through the one core entry
   * (`Selection::translate` / `rotate` / `scale_and_translate`, then `GLCanvas3D::do_move` /
   * `do_rotate` / `do_scale`). `keys` are flat `(object, part, instance)` triples and `mode` is
   * the explicit `Selection::EMode`.
   */
  transformSelection(
    mode: SelectionMode,
    keys: readonly number[],
    operation: SelectionTransformOperation,
  ): Promise<PlaterLayout> {
    return this.edit({
      op: "transformSelection",
      mode,
      keys: [...keys],
      operation,
    });
  }

  /** The world-space selection box and bounding sphere of `keys` (`Selection::get_bounding_box` / `get_bounding_sphere`). */
  async selectionGeometry(keys: readonly number[], coordinates: CoordinateType): Promise<SelectionGeometry> {
    const request = {
      kind: "platerSelectionGeometry" as const,
      sessionId: this.sessionId,
      keys: [...keys],
      coordinates,
    };
    return (await this.request(request)) as SelectionGeometry;
  }

  /** Every sinking volume's white contour, one entry per volume instance, xy z triangles in world coordinates. */
  async sinkingContours(): Promise<SinkingContour[]> {
    const request = { kind: "platerSinkingContours" as const, sessionId: this.sessionId };
    return (await this.request(request)) as SinkingContour[];
  }

  /** Sets one Position coordinate in `coordinates` (the Position fields, `change_position_value`). */
  setPosition(
    object: number,
    instance: number,
    axis: Axis,
    value: number,
    coordinates: CoordinateType = "world",
  ): Promise<PlaterLayout> {
    return this.edit({ op: "setPosition", object, instance, axis, value, coordinates });
  }

  /**
   * Rotates an instance by `radians` about the world axes through its bounding-sphere centre
   * (`Selection::rotate`), then drops it onto the bed unless it sank before and after
   * (`GLCanvas3D::do_rotate`).
   */
  rotate(object: number, instance: number, radians: Vec3): Promise<PlaterLayout> {
    return this.edit({ op: "rotate", object, instance, radians });
  }

  /**
   * Scales an instance by relative `factor`s in `coordinates` about its bounding-box centre, then
   * drops it onto the bed (a scale gizmo drag step, `GLGizmoScale3D` and `GLCanvas3D::do_scale`).
   */
  scale(object: number, instance: number, factor: Vec3, coordinates: CoordinateType = "world"): Promise<PlaterLayout> {
    return this.edit({ op: "scale", object, instance, factor, coordinates });
  }

  /** The handle frame and Object move axes of one copy (`Selection::get_bounding_box_in_current_reference_system`). */
  async instanceFrame(
    object: number,
    instance: number,
    coordinates: CoordinateType = "object",
  ): Promise<InstanceFrame> {
    const request = { kind: "platerInstanceFrame", sessionId: this.sessionId, object, instance, coordinates } as const;
    return (await this.request(request)) as InstanceFrame;
  }

  /**
   * Hands the session the installed system vendors (`PresetBundle::vendors`): the catalog built from
   * the installed vendor profiles. The arrange reads the printer's vendor from it, so a Bambu Lab
   * printer counts as one only while BBL is installed. Call it after creating the session and
   * after every change of the installed vendors; until then no vendor is installed.
   */
  async setInstalledVendors(catalog: PresetCatalog): Promise<void> {
    await this.request({ kind: "platerSetInstalledVendors", sessionId: this.sessionId, catalogId: catalog.workerId });
  }

  /**
   * The instance's bounding sphere `[x, y, z, radius]` (`Selection::get_bounding_sphere`): its centre is the point a
   * rotate gizmo drag turns the instance about (`Selection::setup_cache`), and the gizmo's rings circle it.
   */
  async boundingSphere(object: number, instance: number): Promise<[number, number, number, number]> {
    return this.instanceQuery("platerBoundingSphere", object, instance);
  }

  /** The instance's absolute rotation fields in degrees (`GizmoObjectManipulation`). */
  async absoluteRotation(object: number, instance: number): Promise<Vec3> {
    return this.instanceQuery("platerAbsoluteRotation", object, instance);
  }

  /** Sets one absolute rotation field, rotating by the change (`change_absolute_rotation_value`). */
  setAbsoluteRotation(object: number, instance: number, axis: Axis, degrees: number): Promise<PlaterLayout> {
    return this.edit({ op: "setAbsoluteRotation", object, instance, axis, degrees });
  }

  /**
   * "Scale to build volume" (`Selection::scale_to_fit_print_volume`): the instance scales uniformly to
   * fill the current plate's free build volume and is centred there; its object's other instances
   * take the same scale. Refused on a circular bed for an object with a non-model-part volume.
   */
  scaleToFit(targets: readonly { object: number; instance: number }[]): Promise<PlaterLayout> {
    return this.edit({
      op: "scaleToFit",
      instances: targets.flatMap(({ object, instance }) => [object, instance]),
    });
  }

  /** "Center" of chosen parts (`Selection::center` in Volume mode). */
  centerParts(keys: readonly number[]): Promise<PlaterLayout> {
    return this.edit({ op: "centerParts", keys: [...keys] });
  }

  /** "Mirror" of chosen parts along world `axis` (`GLCanvas3D::mirror_selection`). */
  mirrorParts(keys: readonly number[], axis: Axis): Promise<PlaterLayout> {
    return this.edit({ op: "mirrorParts", keys: [...keys], axis });
  }

  /** The instance's Scale (percent) and Size (mm) fields in `coordinates` (`GizmoObjectManipulation`). */
  async scaleAndSize(object: number, instance: number, coordinates: CoordinateType = "world"): Promise<ScaleAndSize> {
    const request = { kind: "platerScaleAndSize", sessionId: this.sessionId, object, instance, coordinates } as const;
    return (await this.request(request)) as ScaleAndSize;
  }

  /**
   * Sets one Scale field in percent (`change_scale_value`): the instance scales about its box centre,
   * its object's other instances take the same scale, and each drops onto the bed unless it stays
   * sinking (`GLCanvas3D::do_scale`). A value at or below zero, or the shown one, changes nothing.
   */
  setScale(
    object: number,
    instance: number,
    edit: ScaleEdit,
    coordinates: CoordinateType = "world",
  ): Promise<PlaterLayout> {
    return this.edit({ op: "setScale", object, instance, edit, coordinates });
  }

  /** Sets one Size field in millimetres (`change_size_value`), scaling as `setScale` does. */
  setSize(
    object: number,
    instance: number,
    edit: ScaleEdit,
    coordinates: CoordinateType = "world",
  ): Promise<PlaterLayout> {
    return this.edit({ op: "setSize", object, instance, edit, coordinates });
  }

  /**
   * Mirrors an instance along `axis` about its centre (the object menu's "Mirror",
   * `Selection::mirror`); its object's other instances follow, and each drops onto the bed unless
   * it stays sinking (`GLCanvas3D::do_mirror`).
   */
  mirror(object: number, instance: number, axis: Axis): Promise<PlaterLayout> {
    return this.edit({ op: "mirror", object, instance, axis });
  }
}
