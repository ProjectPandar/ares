//! `repair_unit` (`MeshRepair.cpp:1028-1074`).

use super::{
    Face, Failure, OPEN_SHELL, cracks, degenerate, merge_vertices, orient, oriented_manifold,
    planar,
    shells::split_shells,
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
    degenerate::remove(&mesh.vertices, &mut surface, &mut mesh.sources);
    if !surface.borders.is_empty() {
        let loops = merge_vertices::rejoin(&mesh.vertices, &mut surface);
        let target = |edge: usize| surface.ends(edge).1;
        let rings = loops
            .into_iter()
            .map(|cycle| cycle.into_iter().map(target).collect())
            .collect();
        let Surface {
            mut faces,
            mut free_vertices,
            ..
        } = surface;
        planar::fill_holes(
            &mut mesh.vertices,
            &mut free_vertices,
            &mut faces,
            rings,
            tolerance,
        )?;
        mesh.sources.resize_with(faces.len(), Vec::new);
        surface = Surface::new(faces).ok_or_else(open_shell)?;
        degenerate::remove(&mesh.vertices, &mut surface, &mut mesh.sources);
    }
    if !surface.borders.is_empty() {
        return Err(open_shell());
    }
    mesh.faces = surface.faces;
    split_shells(mesh)
}
