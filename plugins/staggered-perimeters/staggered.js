const nominalZ = [0.2, 0.4, 0.6, 0.8, 1.0];
const raisedZ = [0.3, 0.5, 0.7, undefined, 1.1];
const flow = [undefined, 1.5, undefined, 0.5, undefined];

function perimeters(input) {
  const firstPaths = nominalZ.map(() => Array(3).fill(undefined));
  const outsideFixture = () =>
    new Error(
      "staggered perimeter sample received paths outside its prism fixture",
    );
  if (input.object !== 0) throw outsideFixture();
  for (const path of input.paths) {
    const first = firstPaths[path.layer]?.[path.order];
    if (
      path.layer >= nominalZ.length ||
      path.order >= 3 ||
      path.region !== 0 ||
      Math.abs(path.z - nominalZ[path.layer]) > 1e-6 ||
      (first !== undefined && path.insetIndex !== first.insetIndex)
    )
      throw outsideFixture();
    firstPaths[path.layer][path.order] ??= path;
  }
  for (const collection of firstPaths) {
    if (
      collection
        .map((path) => path?.insetIndex)
        .sort()
        .join(",") !== "0,1,2"
    )
      throw outsideFixture();
  }
  return input.paths
    .filter((path) => path.insetIndex === 1)
    .map((path) => ({
      id: path.id,
      z: raisedZ[path.layer],
      flowMultiplier: flow[path.layer],
      order:
        firstPaths[path.layer][path.order].id === path.id && path.order !== 2
          ? 2
          : undefined,
    }));
}
