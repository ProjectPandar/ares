export function SideControls({
  side,
  keep,
  place,
  flip,
  disabled,
  lockKeep,
  busy,
  onKeep,
  onPlace,
  onFlip,
}: {
  side: "upper" | "lower";
  keep: boolean;
  place: boolean;
  flip: boolean;
  disabled: boolean;
  lockKeep?: boolean;
  busy: boolean;
  onKeep: (value: boolean) => void;
  onPlace: (value: boolean) => void;
  onFlip: (value: boolean) => void;
}) {
  const label = side === "upper" ? "Upper part" : "Lower part";
  const controlsDisabled = busy || disabled;
  const keepDisabled = controlsDisabled || lockKeep;
  return (
    <div className="cut-part-row">
      <span className="cut-part-label">{label}</span>
      <label>
        <input
          type="checkbox"
          aria-label={`Keep ${side} part`}
          checked={keep}
          disabled={keepDisabled}
          onChange={(event) => onKeep(event.target.checked)}
        />
        Keep
      </label>
      <label>
        <input
          type="checkbox"
          aria-label={`Place on cut ${side} part`}
          checked={place}
          disabled={controlsDisabled || !keep}
          onChange={(event) => onPlace(event.target.checked)}
        />
        Place on cut
      </label>
      <label>
        <input
          type="checkbox"
          aria-label={`Flip ${side} part`}
          checked={flip}
          disabled={controlsDisabled || !keep}
          onChange={(event) => onFlip(event.target.checked)}
        />
        Flip
      </label>
    </div>
  );
}
