//! `repair_unit` (`MeshRepair.cpp:1028-1074`).

use super::{
    Face, Failure, OPEN_SHELL, cracks, degenerate, merge_vertices, orient, oriented_manifold,
    planar,
    shells::{compact_faces, split_shells},
    soup::{Shell, extract_group},
    surface::Surface,
    unsupported,
};

/// Orient, close and split one unit. `tolerance` belongs to the whole soup.
pub(super) fn repair_unit(
    soup: &Shell,
    unit: &[usize],
    tolerance: f64,
) -> Result<Vec<Shell>, Failure> {
    let faces: Vec<Face> = unit.iter().map(|&f| soup.faces[f]).collect();
    let sources = unit.iter().map(|&f| soup.sources[f].clone()).collect();
    let mut mesh = extract_group(&soup.vertices, &faces, sources);
    let open_shell = || Failure::from(unsupported(OPEN_SHELL));
    if oriented_manifold(&mesh.faces).is_none() {
        // orient_polygon_soup takes over when a cut stays invalid (`:1050-1056`).
        mesh.faces = orient::orient_soup(&mut mesh.vertices, &mesh.faces).ok_or_else(open_shell)?;
    }
    let mut surface = Surface::new(mesh.faces).ok_or_else(open_shell)?;
    if !surface.borders.is_empty() {
        cracks::close(
            &mut mesh.vertices,
            &mut surface,
            &mut mesh.sources,
            tolerance,
        );
    }
    if surface.borders.is_empty() && !degenerate::any(&mesh.vertices, &surface.faces) {
        mesh.faces = surface.faces;
        return split_shells(mesh);
    }
    let mut work = surface.to_mesh(std::mem::take(&mut mesh.vertices));
    degenerate::remove(&mut work);
    if !work.is_closed() {
        merge_vertices::rejoin(&mut work);
        planar::fill_holes(&mut work, tolerance)?;
        degenerate::remove(&mut work);
    }
    if !work.is_closed() {
        return Err(open_shell());
    }
    let mut slots = work.live_faces();
    compact_faces(&mut slots);
    let source = |&f: &usize| mesh.sources.get(work.origins[f]).cloned();
    mesh.sources = slots
        .iter()
        .map(|f| source(f).unwrap_or_default())
        .collect();
    mesh.faces = slots.into_iter().map(|f| work.face_vertices(f)).collect();
    mesh.vertices = work.points;
    split_shells(mesh)
}
