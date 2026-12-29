use super::*;

pub(super) fn random_hit(rng: &mut Rng, mesh: &Mesh) -> (usize, [f32; 3]) {
    let triangle = rng.below(mesh.triangles.len());
    let [a, b, c] = mesh.triangles[triangle].map(|i| mesh.vertices[i as usize]);
    let mut u = rng.unit();
    let mut v = rng.unit();
    if u + v > 1.0 {
        u = 1.0 - u;
        v = 1.0 - v;
    }
    let hit =
        std::array::from_fn(|axis| a[axis] + u * (b[axis] - a[axis]) + v * (c[axis] - a[axis]));
    (triangle, hit)
}

pub(super) fn random_camera(rng: &mut Rng, index: usize) -> [f32; 3] {
    match index % 8 {
        0 => [0.0, 0.0, 120.0],
        1 => [0.0, -120.0, 0.0],
        2 => [
            rng.range(-15.0, 15.0),
            rng.range(-15.0, 15.0),
            rng.range(80.0, 160.0),
        ],
        3 => [
            rng.range(-15.0, 15.0),
            rng.range(-15.0, 15.0),
            rng.range(-160.0, -80.0),
        ],
        4 | 5 => {
            let z = rng.range(-1.0, 1.0);
            let angle = rng.range(0.0, std::f32::consts::TAU);
            let x = (1.0 - z * z).sqrt() * angle.cos();
            let y = (1.0 - z * z).sqrt() * angle.sin();
            let distance = rng.range(12.0, 30.0);
            [x * distance, y * distance, z * distance]
        }
        _ => [
            rng.range(60.0, 150.0),
            rng.range(-80.0, 80.0),
            rng.range(-40.0, 60.0),
        ],
    }
}

pub(super) fn actions_for(rng: &mut Rng, mesh: &Mesh, case_index: usize) -> Vec<Action> {
    if mesh.vertices.len() == 16 {
        let mut actions = Vec::new();
        for (index, height) in [
            0.1_f32,
            0.2,
            8.0,
            0.2,
            0.1 + (case_index % 17) as f32 * 0.43,
            0.2,
        ]
        .into_iter()
        .enumerate()
        {
            let (triangle, hit) = random_hit(rng, mesh);
            let tool = if index % 2 == 0 {
                Tool::HeightRange
            } else if rng.below(2) == 0 {
                Tool::Circle
            } else {
                Tool::Sphere
            };
            actions.push(Action {
                tool,
                triangle,
                hit,
                previous: None,
                camera_mesh: random_camera(rng, case_index + index),
                radius: 0.2 * (2 + rng.below(39)) as f32,
                smart_fill_angle: 30.0,
                height,
                highlight: if tool == Tool::HeightRange {
                    0.0
                } else {
                    rng.below(91) as f32
                },
                gap_area: 0.0,
                state: 1 + rng.below(2) as u8,
                up: [0.0, 0.0, 1.0],
            });
        }
        for angle in [-1.0_f32, 47.0] {
            let (triangle, hit) = random_hit(rng, mesh);
            actions.push(Action {
                tool: Tool::Fill,
                triangle,
                hit,
                previous: None,
                camera_mesh: [0.0, 0.0, 120.0],
                radius: 1.0,
                smart_fill_angle: angle,
                height: 0.2,
                highlight: 0.0,
                gap_area: 0.0,
                state: 1 + rng.below(2) as u8,
                up: [0.0, 0.0, 1.0],
            });
        }
        return actions;
    }
    let count = 1 + rng.below(6);
    let mut previous: Option<(usize, [f32; 3])> = None;
    let mut actions = Vec::new();
    for action_index in 0..count {
        if rng.below(14) == 0 {
            actions.push(Action {
                tool: Tool::EraseAll,
                triangle: 0,
                hit: [0.0; 3],
                previous: None,
                camera_mesh: [0.0; 3],
                radius: 1.0,
                smart_fill_angle: 30.0,
                height: 0.2,
                highlight: 0.0,
                gap_area: 0.0,
                state: 0,
                up: [0.0, 0.0, 1.0],
            });
            previous = None;
            continue;
        }
        if rng.below(6) == 0 {
            let (triangle, hit) = random_hit(rng, mesh);
            actions.push(Action {
                tool: Tool::GapFill,
                triangle,
                hit,
                previous: None,
                camera_mesh: [0.0, 0.0, 120.0],
                radius: 1.0,
                smart_fill_angle: 30.0,
                height: 0.2,
                highlight: 0.0,
                gap_area: 0.2 * rng.below(26) as f32,
                state: 0,
                up: [0.0, 0.0, 1.0],
            });
            continue;
        }
        let (triangle, hit) = random_hit(rng, mesh);
        let tool = match rng.below(5) {
            0 => Tool::Circle,
            1 => Tool::Sphere,
            2 | 3 => Tool::SmartFill,
            _ => Tool::Fill,
        };
        let state = if rng.below(4) == 0 {
            0
        } else {
            1 + rng.below(2) as u8
        };
        let drag =
            matches!(tool, Tool::Circle | Tool::Sphere) && previous.is_some() && rng.below(3) == 0;
        let previous_hit = if drag { previous } else { None };
        let angle = match rng.below(4) {
            0 => -1.0,
            1 => 30.0,
            2 => rng.below(91) as f32,
            _ => rng.range(0.0, 90.0),
        };
        let action = Action {
            tool,
            triangle,
            hit,
            previous: previous_hit,
            camera_mesh: random_camera(rng, case_index + action_index),
            radius: 0.2 * (2 + rng.below(39)) as f32,
            smart_fill_angle: angle,
            height: 0.2,
            highlight: if tool == Tool::Fill || rng.below(3) != 0 {
                0.0
            } else {
                rng.below(91) as f32
            },
            gap_area: 0.0,
            state,
            up: [0.0, 0.0, 1.0],
        };
        previous = Some((triangle, hit));
        actions.push(action);
    }
    actions
}

pub(super) fn oracle_request(case: &Case) -> Value {
    let rows = transform_rows(case.transform);
    let actions: Vec<Value> = case
        .actions
        .iter()
        .map(|action| {
            let camera_world = case
                .transform
                .transform_point(Point3d::new(action.camera_mesh[0] as f64, action.camera_mesh[1] as f64, action.camera_mesh[2] as f64));
            json!({
                "tool": match action.tool {
                    Tool::Circle => "circle",
                    Tool::Sphere => "sphere",
                    Tool::SmartFill => "smartFill",
                    Tool::Fill => "fill",
                    Tool::HeightRange => "heightRange",
                    Tool::GapFill => "gapFill",
                    Tool::EraseAll => "eraseAll",
                },
                "height": action.height,
                "gap_area": action.gap_area,
                "tri": action.triangle,
                "hit": action.hit,
                "previous": action.previous.map(|(tri, hit)| json!({"tri": tri, "hit": hit})),
                "camera": [camera_world.x as f32, camera_world.y as f32, camera_world.z as f32],
                "radius": action.radius,
                "smart_fill_angle": action.smart_fill_angle,
                "highlight": if action.highlight > 0.0 { (action.highlight + 1.0).min(90.0) } else { 0.0 },
                "state": action.state,
                "up": action.up,
                "transform": rows,
            })
        })
        .collect();
    json!({
        "vertices": case.mesh.vertices,
        "indices": case.mesh.triangles,
        "actions": actions,
    })
}
