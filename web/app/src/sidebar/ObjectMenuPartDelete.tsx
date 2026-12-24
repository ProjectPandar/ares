import { deleteSelection } from "../state/clipboard";

/** The part row's Delete item (the volume row equivalent of the object Delete). */
export function PartDeleteItem({ slicing, onClose }: { slicing: boolean; onClose: () => void }) {
  return (
    <button
      type="button"
      role="menuitem"
      title="Delete the selected part"
      aria-keyshortcuts="Delete Backspace"
      disabled={slicing}
      onClick={() => {
        onClose();
        void deleteSelection();
      }}
    >
      Delete
    </button>
  );
}
