import { useApp } from "../state/store";

export function PresetLoadNotice() {
  const notice = useApp((state) => state.presetLoadNotice);
  if (!notice) return null;
  return (
    <div className="notification error" role="alert" data-testid="preset-load-notice">
      {notice}
    </div>
  );
}
