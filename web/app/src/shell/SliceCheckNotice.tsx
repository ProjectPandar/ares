import { useApp } from "../state/store";
import { sliceCheckMessages } from "../state/sliceCheck";

/** G-code check notifications (`GLCanvas3D::_update_slice_error_status`, `GLCanvas3D.cpp:7435`). */
export function SliceCheckNotice() {
  const check = useApp((state) => (state.slice.status === "done" ? state.slice.gcodeCheckResult : undefined));
  const isBblVendor = useApp((state) => state.printerPanel?.bbl ?? false);
  const messages = sliceCheckMessages(check, isBblVendor);
  if (!messages.length) return null;
  return (
    <div className="notification error" role="alert" data-testid="slice-check-notice">
      <p>{messages.join("\n")}</p>
    </div>
  );
}
