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

struct Grouping {
    groups: Vec<Group>,
    previous_group: usize,
    largest_group: usize,
    cos_merge: f64,
}

impl Grouping {
    fn select(&mut self, unit: Vec3, area_normal: Vec3) -> usize {
        let mut group = if joins(&self.groups, self.previous_group, unit, self.cos_merge) {
            self.previous_group
        } else {
            self.largest_group
        };
        if !joins(&self.groups, group, unit, self.cos_merge) {
            group = 0;
            while group < self.groups.len() && !joins(&self.groups, group, unit, self.cos_merge) {
                group += 1;
            }
            if group == self.groups.len() {
                self.groups.push(Group {
                    unit_normal: unit,
                    area_normal_sum: [0.0; 3],
                    num_faces: 0,
                });
            }
        }
        let current = &mut self.groups[group];
        current.area_normal_sum = add(current.area_normal_sum, area_normal);
        current.num_faces += 1;
        if current.num_faces > self.groups[self.largest_group].num_faces {
            self.largest_group = group;
        }
        self.previous_group = group;
        group
    }
}

fn collect_groups(vertex_faces: &[u32], area_normals: &[Vec3], cos_merge: f64) -> VertexGroups {
    let mut result = VertexGroups {
        faces: Vec::new(),
        unit_normals: Vec::new(),
        group_of_face: Vec::new(),
        groups: Vec::new(),
    };
    let mut grouping = Grouping {
        groups: Vec::new(),
        previous_group: 0,
        largest_group: 0,
        cos_merge,
    };
    for &face in vertex_faces {
        let face = face as usize;
        let area_normal = area_normals[face];
        let area_squared = dot(area_normal, area_normal);
        if !(area_squared > 0.0 && area_squared.is_finite()) {
            continue;
        }
        let unit = normalized(area_normal);
        let group = grouping.select(unit, area_normal);
        result.faces.push(face);
        result.unit_normals.push(unit);
        result.group_of_face.push(group);
    }
    result.groups = grouping.groups;
    result
}

struct GroupMembers {
    starts: Vec<usize>,
    members: Vec<usize>,
}

impl GroupMembers {
    fn new(groups: usize, group_of_face: &[usize]) -> Self {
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
        Self { starts, members }
    }
}

struct Assignment<'a> {
    vertex: usize,
    groups: &'a VertexGroups,
    area_normals: &'a [Vec3],
    triangles: &'a [[u32; 3]],
    normals: &'a mut [[f32; 3]],
    cos_threshold: f64,
    cos_all_in: f64,
    cos_all_out: f64,
}

impl Assignment<'_> {
    fn near_groups_sum(
        &self,
        whole_groups_sum: Vec3,
        member: usize,
        members: &GroupMembers,
        near_groups: &[usize],
    ) -> Option<Vec3> {
        if near_groups.is_empty() {
            return None;
        }
        let mut sum = whole_groups_sum;
        let candidates = near_groups.iter().flat_map(|&near| {
            members.members[members.starts[near]..members.starts[near + 1]]
                .iter()
                .copied()
        });
        for other in candidates {
            let cos = dot(
                self.groups.unit_normals[member],
                self.groups.unit_normals[other],
            );
            if cos > self.cos_threshold {
                sum = add(sum, self.area_normals[self.groups.faces[other]]);
            }
        }
        Some(normalized(sum))
    }

    fn group_sums(&self, group: &Group) -> (Vec3, Vec<usize>) {
        let mut whole_groups_sum = [0.0; 3];
        let mut near_groups = Vec::new();
        for (other_index, other) in self.groups.groups.iter().enumerate() {
            let cos_between = dot(group.unit_normal, other.unit_normal);
            if cos_between > self.cos_all_in {
                whole_groups_sum = add(whole_groups_sum, other.area_normal_sum);
            }
            if cos_between >= self.cos_all_out && cos_between <= self.cos_all_in {
                near_groups.push(other_index);
            }
        }
        (whole_groups_sum, near_groups)
    }

    fn assign(&mut self) {
        let members = GroupMembers::new(self.groups.groups.len(), &self.groups.group_of_face);
        for (group_index, group) in self.groups.groups.iter().enumerate() {
            let (whole_groups_sum, near_groups) = self.group_sums(group);
            let group_normal = normalized(whole_groups_sum);
            let range = members.starts[group_index]..members.starts[group_index + 1];
            for &member in &members.members[range] {
                let normal = self
                    .near_groups_sum(whole_groups_sum, member, &members, &near_groups)
                    .unwrap_or(group_normal);
                let face = self.triangles[self.groups.faces[member]];
                let corner = face
                    .iter()
                    .position(|&vertex| vertex as usize == self.vertex)
                    .unwrap_or(2);
                self.normals[3 * self.groups.faces[member] + corner] =
                    normal.map(|value| value as f32);
            }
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
    let cos_threshold = (threshold_degrees * std::f64::consts::PI / 180.0).cos();
    let cos_merge = cos_of_degrees(MERGE_DEGREES);
    let cos_all_in = cos_of_degrees(threshold_degrees - 2.0 * MERGE_DEGREES - SLACK_DEGREES);
    let cos_all_out = cos_of_degrees(threshold_degrees + 2.0 * MERGE_DEGREES + SLACK_DEGREES);

    for vertex in 0..num_vertices {
        let start = counts[vertex] as usize;
        let end = counts[vertex + 1] as usize;
        let groups = collect_groups(&vertex_faces[start..end], &area_normals, cos_merge);
        Assignment {
            vertex,
            groups: &groups,
            area_normals: &area_normals,
            triangles,
            normals: &mut normals,
            cos_threshold,
            cos_all_in,
            cos_all_out,
        }
        .assign();
    }
    normals
}
