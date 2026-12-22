import { fillBedWithCopies, fillBedWithInstances } from "../state/fillBedOps";

/**
 * "Fill bed with copies" (`GUI_Factories.cpp:991-996`) and "Fill bed with instances..."
 * (`GUI_Factories.cpp:2319-2321`), both gated by `can_increase_instances` (`Plater.cpp:15106-15116`).
 */
export function ObjectMenuFillBed({
  object,
  instance,
  disabled,
  onClose,
}: {
  object: number;
  instance: number;
  disabled: boolean;
  onClose: () => void;
}) {
  return (
    <>
      <button
        type="button"
        role="menuitem"
        title="Fill the remaining area of bed with copies of the selected object"
        disabled={disabled}
        onClick={() => {
          onClose();
          void fillBedWithCopies(object, instance);
        }}
      >
        Fill bed with copies
      </button>
      <button
        type="button"
        role="menuitem"
        title="Fill the remaining area of bed with instances of the selected object"
        disabled={disabled}
        onClick={() => {
          onClose();
          void fillBedWithInstances(object, instance);
        }}
      >
        Fill bed with instances...
      </button>
    </>
  );
}
