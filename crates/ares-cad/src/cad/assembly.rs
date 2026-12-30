//! Product/occurrence assembly traversal, transform composition, and
//! `isSplitCompound` naming mirroring `OrcaSlicer/src/libslic3r/Format/STEP.cpp:204-275`.

use std::collections::{HashMap, HashSet};

use cadmpeg_ir::{
    CadIr,
    ids::{BodyId, OccurrenceId, ProductDefinitionId},
    products::{Occurrence, OccurrenceParent, ProductDefinition, PrototypeReference},
    topology::{Body, BodyKind},
    transform::Transform,
};

use super::{CadImportOptions, NamedMesh, tessellate::CadTessContext};
use crate::SliceError;

pub(super) fn extract_named_meshes(
    ir: &CadIr,
    options: CadImportOptions,
    normalize_name: &dyn Fn(&str) -> Option<String>,
) -> Result<Vec<NamedMesh>, SliceError> {
    let bodies: HashMap<&BodyId, &Body> = ir.model.bodies.iter().map(|b| (&b.id, b)).collect();
    let products: HashMap<&ProductDefinitionId, &ProductDefinition> = ir
        .model
        .product_definitions
        .iter()
        .map(|p| (&p.id, p))
        .collect();

    let mut children: HashMap<&OccurrenceId, Vec<&Occurrence>> = HashMap::new();
    let mut roots: Vec<&Occurrence> = Vec::new();
    for occ in &ir.model.occurrences {
        match &occ.parent {
            OccurrenceParent::Root {} => roots.push(occ),
            OccurrenceParent::Occurrence { occurrence } => {
                children.entry(occurrence).or_default().push(occ);
            }
        }
    }
    sort_occurrences(&mut roots);
    for list in children.values_mut() {
        sort_occurrences(list);
    }

    let mut ctx = CadTessContext::new(ir, options);
    let mut visited_bodies: HashSet<&BodyId> = HashSet::new();
    let mut visited_occs: HashSet<&OccurrenceId> = HashSet::new();
    let mut next_id = 1u32;
    let mut out = Vec::new();

    if !roots.is_empty() {
        for root in roots {
            walk_occurrence(
                root,
                Transform::identity(),
                &products,
                &bodies,
                &children,
                &mut ctx,
                options,
                normalize_name,
                &mut visited_occs,
                &mut visited_bodies,
                &mut next_id,
                &mut out,
            )?;
        }
    }

    // Any bodies not reached via occurrences (e.g., standalone root B-rep bodies).
    // Bodies owned by a product referenced by any occurrence (including hidden occurrences)
    // are intentionally excluded so hidden occurrences never leak at identity transform.
    let referenced_bodies: HashSet<&BodyId> = ir
        .model
        .occurrences
        .iter()
        .filter_map(|occ| match &occ.prototype {
            PrototypeReference::Local { definition } => products.get(definition).copied(),
            PrototypeReference::External { .. } | PrototypeReference::Unresolved {} => None,
        })
        .flat_map(|prod| prod.bodies.iter())
        .collect();
    let mut orphan_bodies: Vec<&Body> = ir
        .model
        .bodies
        .iter()
        .filter(|b| !visited_bodies.contains(&b.id) && !referenced_bodies.contains(&b.id))
        .collect();
    orphan_bodies.sort_by_key(|b| entity_order_key(b.id.as_str()));
    for body in orphan_bodies {
        if body.visible == Some(false) {
            continue;
        }
        let name = resolve_name(body.name.as_deref(), normalize_name, &mut next_id);
        emit_single_body(
            body,
            Transform::identity(),
            &name,
            &mut ctx,
            options,
            &mut out,
        );
    }

    Ok(out)
}

#[allow(clippy::too_many_arguments)]
fn walk_occurrence<'ir>(
    occ: &'ir Occurrence,
    parent_transform: Transform,
    products: &HashMap<&'ir ProductDefinitionId, &'ir ProductDefinition>,
    bodies: &HashMap<&'ir BodyId, &'ir Body>,
    children: &HashMap<&'ir OccurrenceId, Vec<&'ir Occurrence>>,
    ctx: &mut CadTessContext<'ir>,
    options: CadImportOptions,
    normalize_name: &dyn Fn(&str) -> Option<String>,
    visited_occs: &mut HashSet<&'ir OccurrenceId>,
    visited_bodies: &mut HashSet<&'ir BodyId>,
    next_id: &mut u32,
    out: &mut Vec<NamedMesh>,
) -> Result<(), SliceError> {
    if !visited_occs.insert(&occ.id) {
        return Err(SliceError::InvalidInput(
            "cyclic assembly occurrence reference".to_owned(),
        ));
    }
    if occ.visible == Some(false) {
        visited_occs.remove(&occ.id);
        return Ok(());
    }

    let local = compose_occurrence_transform(parent_transform, occ);
    let product = match &occ.prototype {
        PrototypeReference::Local { definition } => products.get(definition).copied(),
        PrototypeReference::External { .. } | PrototypeReference::Unresolved {} => None,
    };

    let product_name = product
        .and_then(|p| p.label.as_deref().or(p.source_name.as_deref()))
        .or(occ.name.as_deref());

    // Emit bodies owned directly by this product definition.
    if let Some(prod) = product
        && !prod.bodies.is_empty()
    {
        let mut owned: Vec<&Body> = prod
            .bodies
            .iter()
            .filter_map(|bid| bodies.get(bid).copied())
            .filter(|b| b.visible != Some(false))
            .collect();
        owned.sort_by_key(|b| entity_order_key(b.id.as_str()));
        for b in &owned {
            visited_bodies.insert(&b.id);
        }
        emit_product_bodies(
            &owned,
            local,
            product_name,
            ctx,
            options,
            normalize_name,
            next_id,
            out,
        );
    }

    if let Some(kids) = children.get(&occ.id) {
        for child in kids {
            walk_occurrence(
                child,
                local,
                products,
                bodies,
                children,
                ctx,
                options,
                normalize_name,
                visited_occs,
                visited_bodies,
                next_id,
                out,
            )?;
        }
    }

    visited_occs.remove(&occ.id);
    Ok(())
}

#[allow(clippy::too_many_arguments)]
fn emit_product_bodies<'ir>(
    owned: &[&'ir Body],
    parent_transform: Transform,
    product_name: Option<&str>,
    ctx: &mut CadTessContext<'ir>,
    options: CadImportOptions,
    normalize_name: &dyn Fn(&str) -> Option<String>,
    next_id: &mut u32,
    out: &mut Vec<NamedMesh>,
) {
    if owned.is_empty() {
        return;
    }
    if owned.len() == 1 {
        let body = owned[0];
        let chosen = body.name.as_deref().or(product_name);
        let name = resolve_name(chosen, normalize_name, next_id);
        emit_single_body(body, parent_transform, &name, ctx, options, out);
        return;
    }

    // Multiple bodies under one product definition:
    // - If any body carries its own distinct name, keep each body as its own volume;
    // - Otherwise follow STEP.cpp `isSplitCompound` semantics (merge when false,
    //   split into `<name>-SOLID-<i>` / `<name>-SHELL-<i>` when true).
    let has_named_bodies = owned.iter().any(|b| b.name.is_some());
    if has_named_bodies {
        for body in owned {
            let chosen = body.name.as_deref().or(product_name);
            let name = resolve_name(chosen, normalize_name, next_id);
            emit_single_body(body, parent_transform, &name, ctx, options, out);
        }
        return;
    }

    let base_name = resolve_name(product_name, normalize_name, next_id);
    if !options.split_compound {
        let mut combined = Vec::new();
        for body in owned {
            let tr = compose_body_transform(parent_transform, body);
            tessellate_body_into(body, tr, ctx, &mut combined);
        }
        if !combined.is_empty() {
            out.push(NamedMesh {
                name: base_name,
                triangles: combined,
            });
        }
    } else {
        let mut solid_idx = 0usize;
        let mut shell_idx = 0usize;
        for body in owned {
            let tr = compose_body_transform(parent_transform, body);
            let mut tris = Vec::new();
            tessellate_body_into(body, tr, ctx, &mut tris);
            if tris.is_empty() {
                continue;
            }
            let suffix = match body.kind {
                BodyKind::Solid => {
                    solid_idx += 1;
                    format!("{base_name}-SOLID-{solid_idx}")
                }
                BodyKind::Sheet | BodyKind::General => {
                    shell_idx += 1;
                    format!("{base_name}-SHELL-{shell_idx}")
                }
                BodyKind::Wire => continue,
            };
            out.push(NamedMesh {
                name: suffix,
                triangles: tris,
            });
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn emit_single_body<'ir>(
    body: &'ir Body,
    parent_transform: Transform,
    name: &str,
    ctx: &mut CadTessContext<'ir>,
    options: CadImportOptions,
    out: &mut Vec<NamedMesh>,
) {
    let tr = compose_body_transform(parent_transform, body);
    let shells = ctx.body_shells(body);
    if options.split_compound && shells.len() > 1 && body.kind != BodyKind::Solid {
        for (idx, shell) in shells.iter().enumerate() {
            let mut tris = Vec::new();
            ctx.tessellate_shell(shell, tr, &mut tris);
            if !tris.is_empty() {
                out.push(NamedMesh {
                    name: format!("{name}-SHELL-{}", idx + 1),
                    triangles: tris,
                });
            }
        }
        return;
    }
    let mut tris = Vec::new();
    tessellate_body_into(body, tr, ctx, &mut tris);
    if !tris.is_empty() {
        out.push(NamedMesh {
            name: name.to_owned(),
            triangles: tris,
        });
    }
}

fn tessellate_body_into<'ir>(
    body: &'ir Body,
    transform: Transform,
    ctx: &mut CadTessContext<'ir>,
    out: &mut Vec<[[f64; 3]; 3]>,
) {
    for shell in ctx.body_shells(body) {
        ctx.tessellate_shell(shell, transform, out);
    }
}

fn compose_occurrence_transform(parent: Transform, occ: &Occurrence) -> Transform {
    let [sx, sy, sz] = occ.scale.map(|s| s.get());
    let local = if (sx - 1.0).abs() > 1e-12 || (sy - 1.0).abs() > 1e-12 || (sz - 1.0).abs() > 1e-12
    {
        let mut r = occ.transform.affine_rows();
        for row in &mut r {
            row[0] *= sx;
            row[1] *= sy;
            row[2] *= sz;
        }
        Transform::affine(r).unwrap_or(occ.transform)
    } else {
        occ.transform
    };
    parent.compose(local).unwrap_or(parent)
}

fn compose_body_transform(parent: Transform, body: &Body) -> Transform {
    match body.transform {
        Some(tr) => parent.compose(tr).unwrap_or(parent),
        None => parent,
    }
}

fn resolve_name(
    raw: Option<&str>,
    normalize_name: &dyn Fn(&str) -> Option<String>,
    next_id: &mut u32,
) -> String {
    if let Some(s) = raw
        && let Some(clean) = normalize_name(s)
        && !clean.is_empty()
    {
        return clean;
    }
    let id = *next_id;
    *next_id += 1;
    id.to_string()
}

fn sort_occurrences(occs: &mut Vec<&Occurrence>) {
    occs.sort_by(|a, b| {
        a.ordinal
            .cmp(&b.ordinal)
            .then_with(|| entity_order_key(a.id.as_str()).cmp(&entity_order_key(b.id.as_str())))
            .then_with(|| a.id.as_str().cmp(b.id.as_str()))
    });
}

/// Extracts trailing STEP entity number (e.g. `definition-5` -> `(0, 5)` vs
/// `definition-353` -> `(0, 353)`) so arena iteration matches file order.
fn entity_order_key(id: &str) -> (u8, u64) {
    let tail = id
        .rsplit(|c: char| !c.is_ascii_digit())
        .next()
        .unwrap_or("");
    match tail.parse::<u64>() {
        Ok(num) => (0, num),
        Err(_) => (1, 0),
    }
}
