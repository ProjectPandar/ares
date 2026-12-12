import {
  alignBack,
  alignBottom,
  alignCenterX,
  alignCenterY,
  alignCenterZ,
  alignFront,
  alignLeft,
  alignRight,
  alignTop,
  distributeX,
  distributeY,
  distributeZ,
} from "../state/plates";

/**
 * The Align/Distribute submenu items of the multi-object selection menu
 * (`MenuFactory::append_menu_item_align_distribute` in
 * `MenuFactory::multi_selection_menu`, `GUI_Factories.cpp:2229`): every
 * item is enabled per its upstream predicate (`can_align` /
 * `can_distribute`, `GLGizmoAlignment.cpp:533-542`, with the Z items'
 * Auto-Drop condition at `:749-750`) and disabled while slicing.
 */
export function ObjectMenuAlignDistribute({
  objects,
  instanceCount,
  autoDrop,
  slicing,
  onClose,
}: {
  /** The selected whole objects. */
  objects: readonly number[];
  /** Selected instance count, for the distribute items' three-item predicate. */
  instanceCount: number;
  /** Whether any selected object has Auto-Drop on, for the Z items' predicate. */
  autoDrop: boolean;
  slicing: boolean;
  onClose: () => void;
}) {
  return (
    <>
      {/* MenuFactory::append_menu_item_align_distribute in multi_selection_menu (GUI_Factories.cpp:2229, item :2445). */}
      <button
        type="button"
        role="menuitem"
        title="Distribute the selected objects left-right"
        disabled={slicing || instanceCount < 3}
        onClick={() => {
          onClose();
          void distributeX(objects);
        }}
      >
        Distribute left-right
      </button>
      {/* MenuFactory::append_menu_item_align_distribute in multi_selection_menu (GUI_Factories.cpp:2229, item :2446). */}
      <button
        type="button"
        role="menuitem"
        title="Distribute the selected objects front-back"
        disabled={slicing || instanceCount < 3}
        onClick={() => {
          onClose();
          void distributeY(objects);
        }}
      >
        Distribute front-back
      </button>
      {/* MenuFactory::append_menu_item_align_distribute in multi_selection_menu (GUI_Factories.cpp:2229, item :2447). */}
      <button
        type="button"
        role="menuitem"
        title="Distribute the selected objects top-bottom"
        disabled={slicing || autoDrop || instanceCount < 3}
        onClick={() => {
          onClose();
          void distributeZ(objects);
        }}
      >
        Distribute top-bottom
      </button>
      {/* MenuFactory::append_menu_item_align_distribute in multi_selection_menu (GUI_Factories.cpp:2229, item :2449). */}
      <button
        type="button"
        role="menuitem"
        title="Align the selected objects to the left"
        disabled={slicing}
        onClick={() => {
          onClose();
          void alignLeft(objects);
        }}
      >
        Align left
      </button>
      {/* MenuFactory::append_menu_item_align_distribute in multi_selection_menu (GUI_Factories.cpp:2229, item :2450). */}
      <button
        type="button"
        role="menuitem"
        title="Align the selected objects to the left-right center"
        disabled={slicing}
        onClick={() => {
          onClose();
          void alignCenterX(objects);
        }}
      >
        Align left-right center
      </button>
      {/* MenuFactory::append_menu_item_align_distribute in multi_selection_menu (GUI_Factories.cpp:2229, item :2451). */}
      <button
        type="button"
        role="menuitem"
        title="Align the selected objects to the right"
        disabled={slicing}
        onClick={() => {
          onClose();
          void alignRight(objects);
        }}
      >
        Align right
      </button>
      {/* MenuFactory::append_menu_item_align_distribute in multi_selection_menu (GUI_Factories.cpp:2229, item :2453). */}
      <button
        type="button"
        role="menuitem"
        title="Align the selected objects to the front"
        disabled={slicing}
        onClick={() => {
          onClose();
          void alignFront(objects);
        }}
      >
        Align front
      </button>
      {/* MenuFactory::append_menu_item_align_distribute in multi_selection_menu (GUI_Factories.cpp:2229, item :2454). */}
      <button
        type="button"
        role="menuitem"
        title="Align the selected objects to the front-back center"
        disabled={slicing}
        onClick={() => {
          onClose();
          void alignCenterY(objects);
        }}
      >
        Align front-back center
      </button>
      {/* MenuFactory::append_menu_item_align_distribute in multi_selection_menu (GUI_Factories.cpp:2229, item :2455). */}
      <button
        type="button"
        role="menuitem"
        title="Align the selected objects to the back"
        disabled={slicing}
        onClick={() => {
          onClose();
          void alignBack(objects);
        }}
      >
        Align back
      </button>
      {/* MenuFactory::append_menu_item_align_distribute in multi_selection_menu (GUI_Factories.cpp:2229, item :2457). */}
      <button
        type="button"
        role="menuitem"
        title="Align the selected objects to the bottom"
        disabled={slicing || autoDrop}
        onClick={() => {
          onClose();
          void alignBottom(objects);
        }}
      >
        Align bottom
      </button>
      {/* MenuFactory::append_menu_item_align_distribute in multi_selection_menu (GUI_Factories.cpp:2229, item :2458). */}
      <button
        type="button"
        role="menuitem"
        title="Align the selected objects to the top-bottom center"
        disabled={slicing || autoDrop}
        onClick={() => {
          onClose();
          void alignCenterZ(objects);
        }}
      >
        Align top-bottom center
      </button>
      {/* MenuFactory::append_menu_item_align_distribute in multi_selection_menu (GUI_Factories.cpp:2229, item :2459). */}
      <button
        type="button"
        role="menuitem"
        title="Align the selected objects to the top"
        disabled={slicing || autoDrop}
        onClick={() => {
          onClose();
          void alignTop(objects);
        }}
      >
        Align top
      </button>
    </>
  );
}
