use super::{Facet, normals};

// admesh/util.cpp::get_volume: source-order float accumulation around vertex 0.
pub(super) fn calculate(facets: &[Facet]) -> f32 {
    let Some(first) = facets.first() else {
        return 0.0;
    };
    let reference = first.vertices[0];
    let mut volume = 0.0_f32;
    for facet in facets {
        let point = facet.vertices[0];
        let height = normals::dot(
            facet.normal,
            [
                point.x - reference.x,
                point.y - reference.y,
                point.z - reference.z,
            ],
        );
        volume += (area(facet) * height) / 3.0;
    }
    volume
}

// get_area casts coordinates before products, but converts each sum back to float.
fn area(facet: &Facet) -> f32 {
    let vertices = facet
        .vertices
        .map(|point| [f64::from(point.x), f64::from(point.y), f64::from(point.z)]);
    let cross: [[f64; 3]; 3] = std::array::from_fn(|index| {
        let a = vertices[index];
        let b = vertices[(index + 1) % 3];
        [
            a[1] * b[2] - a[2] * b[1],
            a[2] * b[0] - a[0] * b[2],
            a[0] * b[1] - a[1] * b[0],
        ]
    });
    let sum = std::array::from_fn(|axis| (cross[0][axis] + cross[1][axis] + cross[2][axis]) as f32);
    0.5 * normals::dot(normals::calculate(facet), sum)
}

// TriangleMesh.cpp:1479-1495 its_volume over the shared-vertex mesh.
pub(super) fn its_volume(vertices: &[[f32; 3]], faces: &[[u32; 3]]) -> f32 {
    let Some(&origin) = vertices.first() else {
        return 0.0;
    };
    faces.iter().fold(0.0, |sum, &face| {
        let [a, b, c] = face.map(|index| vertices[index as usize]);
        let u = minus(b, a);
        let v = minus(c, a);
        let cross = cross(u, v);
        let area = 0.5 * dot(cross, cross).sqrt();
        sum + area * dot(normalized(cross), minus(a, origin)) / 3.0
    })
}

fn minus(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    std::array::from_fn(|axis| a[axis] - b[axis])
}

fn cross([x, y, z]: [f32; 3], [a, b, c]: [f32; 3]) -> [f32; 3] {
    [y * c - z * b, z * a - x * c, x * b - y * a]
}

fn dot([x, y, z]: [f32; 3], [a, b, c]: [f32; 3]) -> f32 {
    x * a + (y * b + z * c)
}

fn normalized(v: [f32; 3]) -> [f32; 3] {
    let squared = dot(v, v);
    if squared > 0.0 {
        let length = squared.sqrt();
        v.map(|x| x / length)
    } else {
        v
    }
}
