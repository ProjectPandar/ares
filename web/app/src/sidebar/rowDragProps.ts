import type { DragEvent } from "react";
import { dropRow, startRowDrag, useRowDrag } from "../state/rowDrag";

export function rowDragProps(
  key: string,
  object: number,
  volume: number | undefined,
  drag: ReturnType<typeof useRowDrag.getState>["drag"],
  over: string | null,
  selectedCount: number,
) {
  const draggable = selectedCount <= 1 && object >= 0;
  const accepts = () => {
    const current = useRowDrag.getState().drag;
    if (!current || !draggable) return false;
    if ((current.volume === undefined) !== (volume === undefined)) return false;
    if (current.volume !== undefined && current.object !== object) return false;
    return current.targets === undefined || current.targets.includes(volume ?? object);
  };
  return {
    dropClass: over === key && accepts() ? " drop-target" : "",
    handlers: {
      draggable,
      onDragStart: (event: DragEvent<HTMLDivElement>) => {
        event.stopPropagation();
        event.dataTransfer.effectAllowed = "move";
        void startRowDrag(object, volume);
      },
      onDragOver: (event: DragEvent<HTMLDivElement>) => {
        if (!accepts()) return;
        event.preventDefault();
        event.stopPropagation();
        useRowDrag.setState({ over: key });
      },
      onDrop: (event: DragEvent<HTMLDivElement>) => {
        event.preventDefault();
        event.stopPropagation();
        void dropRow(volume ?? object);
      },
      onDragEnd: () => useRowDrag.setState({ drag: null, over: null }),
    },
  };
}
