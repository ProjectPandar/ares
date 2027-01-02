import { create } from "zustand";
import { reorder } from "./menuCommands";
import { useApp } from "./store";

/** The dragged object-list row; `targets` is unknown until the core has answered. */
interface RowDrag {
  object: number;
  volume?: number;
  targets?: readonly number[];
  answer: Promise<number[]>;
}

export const useRowDrag = create<{ drag: RowDrag | null; over: string | null }>(() => ({ drag: null, over: null }));

export function startRowDrag(object: number, volume?: number) {
  const plater = useApp.getState().plater;
  if (!plater) return;
  const answer = plater.listDropTargets(object, volume);
  const drag: RowDrag = { object, volume, answer };
  useRowDrag.setState({ drag, over: null });
  void answer.then((targets) => {
    const current = useRowDrag.getState().drag;
    if (current?.answer === answer) useRowDrag.setState({ drag: { ...current, targets } });
  });
}

export async function dropRow(to: number) {
  const drag = useRowDrag.getState().drag;
  if (!drag) return;
  useRowDrag.setState({ drag: null, over: null });
  const targets = await drag.answer;
  if (!targets.includes(to) || to === (drag.volume ?? drag.object)) return;
  const scene = useApp.getState().scene;
  const first = scene?.objects[drag.object]?.instances[0]?.id;
  const plate = scene?.plates.findIndex(({ instances }) =>
    instances.some(([object, instance]) => object === first?.[0] && instance === first?.[1]),
  );
  await reorder(
    (plater) =>
      drag.volume === undefined ? plater.moveObject(drag.object, to) : plater.moveVolume(drag.object, drag.volume, to),
    plate !== undefined && plate >= 0 ? plate : undefined,
  );
}
