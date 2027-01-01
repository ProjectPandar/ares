import { setImexPreSliceWarnings } from "../state/imexPreSliceWarningsPersistence";
import { useApp } from "../state/store";

/** `imex_pre_slice_warnings` (`Tab.cpp:6221-6224`): AppConfig switch, not a printer profile option. */
export function ImexPreSliceWarnings({ label }: { label: string }) {
  const enabled = useApp((state) => state.imexPreSliceWarnings);
  return (
    <input
      type="checkbox"
      checked={enabled}
      onChange={(event) => setImexPreSliceWarnings(event.currentTarget.checked)}
      aria-label={label}
    />
  );
}
