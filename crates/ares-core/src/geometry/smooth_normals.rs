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

struct VertexGroups {
    faces: Vec<usize>,
    unit_normals: Vec<Vec3>,
    group_of_face: Vec<usize>,
    groups: Vec<Group>,
}

fn joins(groups: &[Group], group: usize, unit: Vec3, cos_merge: f64) -> bool {
    group < groups.len() && dot(groups[group].unit_normal, unit) > cos_merge
}

fn select_group(
    groups: &mut Vec<Group>,
    unit: Vec3,
    area_normal: Vec3,
    previous_group: &mut usize,
    largest_group: &mut usize,
    cos_merge: f64,
) -> usize {
    let mut group = if joins(groups, *previous_group, unit, cos_merge) {
        *previous_group
    } else {
        *largest_group
    };
    if !joins(groups, group, unit, cos_merge) {
        group = 0;
        while group < groups.len() && !joins(groups, group, unit, cos_merge) {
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
    if groups[group].num_faces > groups[*largest_group].num_faces {
        *largest_group = group;
    }
    *previous_group = group;
    group
}

fn collect_groups(vertex_faces: &[u32], area_normals: &[Vec3], cos_merge: f64) -> VertexGroups {
    let mut result = VertexGroups {
        faces: Vec::new(),
        unit_normals: Vec::new(),
        group_of_face: Vec::new(),
        groups: Vec::new(),
    };
    let mut previous_group = 0;
    let mut largest_group = 0;
    for &face in vertex_faces {
        let face = face as usize;
        let area_normal = area_normals[face];
        let area_squared = dot(area_normal, area_normal);
        if !(area_squared > 0.0 && area_squared.is_finite()) {
            continue;
        }
        let unit = normalized(area_normal);
        let group = select_group(
            &mut result.groups,
            unit,
            area_normal,
            &mut previous_group,
            &mut largest_group,
            cos_merge,
        );
        result.faces.push(face);
        result.unit_normals.push(unit);
        result.group_of_face.push(group);
    }
    result
}

fn group_members(groups: usize, group_of_face: &[usize]) -> (Vec<usize>, Vec<usize>) {
    let mut starts = vec![0_usize; groups + 1];
    for &group in group_of_face {
        starts[group + 1] += 1;
    }
    for index in 1..starts.len() {
        starts[index] += starts[index - 1];
    }
    let mut members = vec![0_usize; group_of_face.len()];
    let mut next = starts[..groups].to_vec();
    for (index, &group) in group_of_face.iter().enumerate() {
        members[next[group]] = index;
        next[group] += 1;
    }
    (starts, members)
}

fn near_groups_sum(
    group: &Group,
    groups: &[Group],
    unit_normals: &[Vec3],
    area_normals: &[Vec3],
    faces: &[usize],
    member: usize,
    starts: &[usize],
    members: &[usize],
    near_groups: &[usize],
    cos_threshold: f64,
) -> Option<Vec3> {
    if near_groups.is_empty() {
        return None;
    }
    let mut sum = group.area_normal_sum;
    for &near in near_groups {
        for &other in &members[starts[near]..starts[near + 1]] {
            if dot(unit_normals[member], unit_normals[other]) > cos_threshold {
                sum = add(sum, area_normals[faces[other]]);
            }
        }
    }
    Some(normalized(sum))
}

fn assign_vertex_normals(
    vertex: usize,
    groups: &VertexGroups,
    area_normals: &[Vec3],
    triangles: &[[u32; 3]],
    normals: &mut [[f32; 3]],
    cos_threshold: f64,
    cos_all_in: f64,
    cos_all_out: f64,
) {
    let (starts, members) = group_members(groups.groups.len(), &groups.group_of_face);
    for (group_index, group) in groups.groups.iter().enumerate() {
        let mut whole_groups_sum = [0.0; 3];
        let mut near_groups = Vec::new();
        for (other_index, other) in groups.groups.iter().enumerate() {
            let cos_between = dot(group.unit_normal, other.unit_normal);
            if cos_between > cos_all_in {
                whole_groups_sum = add(whole_groups_sum, other.area_normal_sum);
            } else if cos_between >= cos_all_out {
                near_groups.push(other_index);
            }
        }
        let group_normal = normalized(whole_groups_sum);
        for &member in &members[starts[group_index]..starts[group_index + 1]] {
            let normal = near_groups_sum(
                &Group {
                    unit_normal: group.unit_normal,
                    area_normal_sum: whole_groups_sum,
                    num_faces: 0,
                },
                &groups.groups,
                &groups.unit_normals,
                area_normals,
                &groups.faces,
                member,
                &starts,
                &members,
                &near_groups,
                cos_threshold,
            )
            .unwrap_or(group_normal);
            let face = triangles[groups.faces[member]];
            let corner = if face[0] as usize == vertex {
                0
            } else if face[1] as usize == vertex {
                1
            } else {
                2
            };
            normals[3 * groups.faces[member] + corner] = normal.map(|value| value as f32);
        }
    }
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
        let groups = collect_groups(&vertex_faces[start..end], &area_normals, cos_merge);
        assign_vertex_normals(
            vertex,
            &groups,
            &area_normals,
            triangles,
            &mut normals,
            cos_threshold,
            cos_all_in,
            cos_all_out,
        );
    }
    normals
}
