const nominalZ = [0.2, 0.4, 0.6, 0.8, 1.0, 1.2, 1.4, 1.6, 1.8, 2.0];

function perimeters(input) {
  const outsideFixture = () =>
    new Error(
      "subdivided outer walls sample received paths outside its prism fixture",
    );
  if (input.object !== 0 || input.paths.length !== nominalZ.length * 2) {
    throw outsideFixture();
  }
  const edits = [];
  for (let layer = 0; layer < nominalZ.length; layer += 1) {
    const [inner, outer] = input.paths.slice(layer * 2, layer * 2 + 2);
    const matches = (path, role, insetIndex, order) =>
      path !== undefined &&
      path.layer === layer &&
      path.region === 0 &&
      path.role === role &&
      path.insetIndex === insetIndex &&
      path.order === order &&
      Math.abs(path.z - nominalZ[layer]) <= 1e-6 &&
      Math.abs(path.height - 0.2) <= 1e-6;
    if (
      !matches(inner, "Perimeter", 1, 0) ||
      !matches(outer, "ExternalPerimeter", 0, 1)
    ) {
      throw outsideFixture();
    }
    if (layer === 0) continue;
    edits.push({
      id: outer.id,
      height: 0.1,
      duplicate: { z: nominalZ[layer] - 0.1, height: 0.1, order: 0 },
    });
  }
  return edits;
}
