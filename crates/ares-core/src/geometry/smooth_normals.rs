//! `its_smooth_corner_normals` (`TriangleMesh.cpp:1634-1760`): per-corner
//! normals smoothed only across faces within the angle threshold.

type Vec3 = [f64; 3];

fn dot(a: Vec3, b: Vec3) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn cross(a: Vec3, b: Vec3) -> Vec3 {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

fn sub(a: Vec3, b: Vec3) -> Vec3 {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn add(a: Vec3, b: Vec3) -> Vec3 {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}

fn normalized(v: Vec3) -> Vec3 {
    let squared = dot(v, v);
    if squared > 0.0 {
        let length = squared.sqrt();
        [v[0] / length, v[1] / length, v[2] / length]
    } else {
        [0.0; 3]
    }
}

fn cos_of_degrees(degrees: f64) -> f64 {
    (degrees.clamp(0.0, 180.0) * std::f64::consts::PI / 180.0).cos()
}

struct Group {
    unit_normal: Vec3,
    area_normal_sum: Vec3,
    num_faces: usize,
}

/// `its_smooth_corner_normals` (`TriangleMesh.cpp:1634-1760`): returns three
/// corner normals per face, or all zeros when a face references a missing
/// vertex. Degenerate and non-finite faces do not join any group.
pub fn its_smooth_corner_normals(
    vertices: &[[f32; 3]],
    triangles: &[[u32; 3]],
    threshold_degrees: f64,
) -> Vec<[f32; 3]> {
    let num_faces = triangles.len();
    let mut normals = vec![[0.0_f32; 3]; 3 * num_faces];
    let num_vertices = vertices.len();
    if triangles
        .iter()
        .any(|face| face.iter().any(|&vertex| vertex as usize >= num_vertices))
    {
        return normals;
    }

    let points: Vec<Vec3> = vertices.iter().map(|point| point.map(f64::from)).collect();
    let area_normals: Vec<Vec3> = triangles
        .iter()
        .map(|face| {
            let v0 = points[face[0] as usize];
            let v1 = points[face[1] as usize];
            let v2 = points[face[2] as usize];
            cross(sub(v1, v0), sub(v2, v0))
        })
        .collect();

    let mut counts = vec![0_u32; num_vertices + 1];
    for face in triangles {
        for &vertex in face {
            counts[vertex as usize + 1] += 1;
        }
    }
    for index in 2..counts.len() {
        counts[index] += counts[index - 1];
    }
    let mut cursor = counts[..num_vertices].to_vec();
    let mut vertex_faces = vec![0_u32; counts[num_vertices] as usize];
    for (face_index, face) in triangles.iter().enumerate() {
        for &vertex in face {
            let slot = &mut cursor[vertex as usize];
            vertex_faces[*slot as usize] = face_index as u32;
            *slot += 1;
        }
    }

    const MERGE_DEGREES: f64 = 0.25;
    const SLACK_DEGREES: f64 = 1e-6;
    let cos_threshold = cos_of_degrees(threshold_degrees);
    let cos_merge = cos_of_degrees(MERGE_DEGREES);
    let cos_all_in = cos_of_degrees(threshold_degrees - 2.0 * MERGE_DEGREES - SLACK_DEGREES);
    let cos_all_out = cos_of_degrees(threshold_degrees + 2.0 * MERGE_DEGREES + SLACK_DEGREES);

    for vertex in 0..num_vertices {
        let start = counts[vertex] as usize;
        let end = counts[vertex + 1] as usize;
        let mut faces: Vec<usize> = Vec::new();
        let mut unit_normals: Vec<Vec3> = Vec::new();
        let mut group_of_face: Vec<usize> = Vec::new();
        let mut groups: Vec<Group> = Vec::new();
        let mut previous_group = 0_usize;
        let mut largest_group = 0_usize;
        for &face in &vertex_faces[start..end] {
            let face = face as usize;
            let area_normal = area_normals[face];
            let area_squared = dot(area_normal, area_normal);
            if !(area_squared > 0.0 && area_squared.is_finite()) {
                continue;
            }
            let unit = normalized(area_normal);
            let joins = |groups: &[Group], group: usize| {
                group < groups.len() && dot(groups[group].unit_normal, unit) > cos_merge
            };
            let mut group = if joins(&groups, previous_group) {
                previous_group
            } else {
                largest_group
            };
            if !joins(&groups, group) {
                group = 0;
                while group < groups.len() && !joins(&groups, group) {
                    group += 1;
                }
                if group == groups.len() {
                    groups.push(Group {
                        unit_normal: unit,
                        area_normal_sum: [0.0; 3],
                        num_faces: 0,
                    });
                }
            }
            groups[group].area_normal_sum = add(groups[group].area_normal_sum, area_normal);
            groups[group].num_faces += 1;
            if groups[group].num_faces > groups[largest_group].num_faces {
                largest_group = group;
            }
            previous_group = group;
            faces.push(face);
            unit_normals.push(unit);
            group_of_face.push(group);
        }

        let mut group_start = vec![0_usize; groups.len() + 1];
        for &group in &group_of_face {
            group_start[group + 1] += 1;
        }
        for index in 1..group_start.len() {
            group_start[index] += group_start[index - 1];
        }
        let mut group_members = vec![0_usize; faces.len()];
        let mut group_next = group_start[..groups.len()].to_vec();
        for (index, &group) in group_of_face.iter().enumerate() {
            group_members[group_next[group]] = index;
            group_next[group] += 1;
        }

        for group in 0..groups.len() {
            let mut whole_groups_sum = [0.0; 3];
            let mut near_groups: Vec<usize> = Vec::new();
            for other in 0..groups.len() {
                let cos_between = dot(groups[group].unit_normal, groups[other].unit_normal);
                if cos_between > cos_all_in {
                    whole_groups_sum = add(whole_groups_sum, groups[other].area_normal_sum);
                } else if cos_between >= cos_all_out {
                    near_groups.push(other);
                }
            }
            let group_normal = normalized(whole_groups_sum);
            for &member in &group_members[group_start[group]..group_start[group + 1]] {
                let mut normal = group_normal;
                if !near_groups.is_empty() {
                    let mut sum = whole_groups_sum;
                    for &near in &near_groups {
                        for &other in &group_members[group_start[near]..group_start[near + 1]] {
                            if dot(unit_normals[member], unit_normals[other]) > cos_threshold {
                                sum = add(sum, area_normals[faces[other]]);
                            }
                        }
                    }
                    normal = normalized(sum);
                }
                let face = triangles[faces[member]];
                let corner = if face[0] as usize == vertex {
                    0
                } else if face[1] as usize == vertex {
                    1
                } else {
                    2
                };
                normals[3 * faces[member] + corner] = normal.map(|value| value as f32);
            }
        }
    }
    normals
}
