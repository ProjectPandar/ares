/** `_render_assemble_info` (GLCanvas3D.cpp:11890-11935): bottom-right box of the selected volumes' size and volume. */
export function AssemblyInfo({ size }: { size: [number, number, number] | null }) {
  if (!size) return null;
  const [x, y, z] = size;
  return (
    <section className="popup assembly-info" aria-label="Assembly Info">
      <header>Assembly Info</header>
      <dl>
        <dt>Volume:</dt>
        <dd>{(x * y * z).toFixed(2)}</dd>
        <dt>Size:</dt>
        <dd>{`${x.toFixed(2)} x ${y.toFixed(2)} x ${z.toFixed(2)}`}</dd>
      </dl>
    </section>
  );
}
