//! Assimp `aiMatrix4x4T<float>` node math for the glTF importer path.

pub(super) type Matrix = [f32; 16];

pub(super) fn node_matrix(node: &serde_json::Value) -> Matrix {
    if let Some(matrix) = node.get("matrix").and_then(serde_json::Value::as_array) {
        let values: Vec<f32> = matrix
            .iter()
            .filter_map(serde_json::Value::as_f64)
            .map(|value| value as f32)
            .collect();
        if values.len() == 16 {
            return values.try_into().unwrap();
        }
    }
    let t = node
        .get("translation")
        .and_then(serde_json::Value::as_array);
    let r = node.get("rotation").and_then(serde_json::Value::as_array);
    let s = node.get("scale").and_then(serde_json::Value::as_array);
    let tx = t
        .and_then(|v| v.first())
        .and_then(serde_json::Value::as_f64)
        .unwrap_or(0.0) as f32;
    let ty = t
        .and_then(|v| v.get(1))
        .and_then(serde_json::Value::as_f64)
        .unwrap_or(0.0) as f32;
    let tz = t
        .and_then(|v| v.get(2))
        .and_then(serde_json::Value::as_f64)
        .unwrap_or(0.0) as f32;
    let (qx, qy, qz, qw) = r.map_or((0.0_f32, 0.0_f32, 0.0_f32, 1.0_f32), |v| {
        (
            v.first().and_then(serde_json::Value::as_f64).unwrap_or(0.0) as f32,
            v.get(1).and_then(serde_json::Value::as_f64).unwrap_or(0.0) as f32,
            v.get(2).and_then(serde_json::Value::as_f64).unwrap_or(0.0) as f32,
            v.get(3).and_then(serde_json::Value::as_f64).unwrap_or(1.0) as f32,
        )
    });
    let (sx, sy, sz) = s.map_or((1.0_f32, 1.0_f32, 1.0_f32), |v| {
        (
            v.first().and_then(serde_json::Value::as_f64).unwrap_or(1.0) as f32,
            v.get(1).and_then(serde_json::Value::as_f64).unwrap_or(1.0) as f32,
            v.get(2).and_then(serde_json::Value::as_f64).unwrap_or(1.0) as f32,
        )
    });
    let xx = 1.0_f32 - 2.0_f32 * (qy * qy + qz * qz);
    let xy = 2.0_f32 * (qx * qy - qz * qw);
    let xz = 2.0_f32 * (qx * qz + qy * qw);
    let yx = 2.0_f32 * (qx * qy + qz * qw);
    let yy = 1.0_f32 - 2.0_f32 * (qx * qx + qz * qz);
    let yz = 2.0_f32 * (qy * qz - qx * qw);
    let zx = 2.0_f32 * (qx * qz - qy * qw);
    let zy = 2.0_f32 * (qy * qz + qx * qw);
    let zz = 1.0_f32 - 2.0_f32 * (qx * qx + qy * qy);
    [
        xx * sx,
        yx * sx,
        zx * sx,
        0.0,
        xy * sy,
        yy * sy,
        zy * sy,
        0.0,
        xz * sz,
        yz * sz,
        zz * sz,
        0.0,
        tx,
        ty,
        tz,
        1.0,
    ]
}

pub(super) fn multiply(a: Matrix, b: Matrix) -> Matrix {
    let mut out = [0.0_f32; 16];
    for column in 0..4 {
        for row in 0..4 {
            let mut sum = 0.0_f32;
            for k in 0..4 {
                sum += a[k * 4 + row] * b[column * 4 + k];
            }
            out[column * 4 + row] = sum;
        }
    }
    out
}

pub(super) fn transform(matrix: Matrix, point: [f32; 3]) -> [f32; 3] {
    [
        matrix[0] * point[0] + matrix[4] * point[1] + matrix[8] * point[2] + matrix[12],
        matrix[1] * point[0] + matrix[5] * point[1] + matrix[9] * point[2] + matrix[13],
        matrix[2] * point[0] + matrix[6] * point[1] + matrix[10] * point[2] + matrix[14],
    ]
}

pub(super) fn determinant(matrix: Matrix) -> f32 {
    let a00 = matrix[0];
    let a01 = matrix[4];
    let a02 = matrix[8];
    let a10 = matrix[1];
    let a11 = matrix[5];
    let a12 = matrix[9];
    let a20 = matrix[2];
    let a21 = matrix[6];
    let a22 = matrix[10];
    a00 * (a11 * a22 - a12 * a21) - a01 * (a10 * a22 - a12 * a20) + a02 * (a10 * a21 - a11 * a20)
}
