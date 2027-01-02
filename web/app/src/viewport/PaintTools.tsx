import { OrcaIcon } from "../shell/icons";

export type PaintToolEntry<T extends string> = { name: string; tool?: T; icon: string };

/** The painting tools row: 16 px icon in a 24 px button, active with the accent border and 25 % fill. */
export function PaintTools<T extends string>({
  tools,
  selected,
  onSelect,
}: {
  tools: readonly PaintToolEntry<T>[];
  selected: T;
  onSelect: (tool: T) => void;
}) {
  return (
    <div className="paint-tools" role="group" aria-label="Tool type">
      {tools.map(({ name, tool, icon }) => (
        <button
          key={name}
          type="button"
          className="paint-tool"
          title={name}
          aria-label={name}
          aria-pressed={tool !== undefined && selected === tool}
          disabled={!tool}
          onClick={() => tool && onSelect(tool)}
        >
          <OrcaIcon name={icon} size={16} themePair />
        </button>
      ))}
    </div>
  );
}
