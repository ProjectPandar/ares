//! `Print.cpp:1587-1652::layered_print_cleareance_valid` instance loop:
//! per-instance wrapping and bed-exclusion rejection plus the object-object
//! proximity warning.
use crate::ProjectObject;
use crate::{
    ObjectRef, ProcessPrintSequence, Project, ProjectSettings, SliceError, WarningLink,
    geometry::{CoordinateScale, Polygon},
    project::effective_config::types::{BoundedResolvedProjectConfig, ResolvedProjectObject},
};

pub(super) struct Context<'a> {
    pub(super) project: &'a Project,
    pub(super) resolved: &'a BoundedResolvedProjectConfig,
    pub(super) plate_number: u32,
    pub(super) is_bbl: bool,
    pub(super) scale: CoordinateScale,
}

pub(super) fn applies(resolved: &BoundedResolvedProjectConfig) -> bool {
    if resolved.views.full.process.print.print_sequence != ProcessPrintSequence::ByObject {
        return true;
    }
    resolved.print_object_count <= 1
        && resolved
            .objects
            .iter()
            .flat_map(|object| &object.print_objects)
            .next()
            .is_none_or(|object| object.instance_indices.len() <= 1)
}

impl Context<'_> {
    pub(super) fn validate(
        &self,
        warning: &mut String,
        warning_link: &mut Option<ObjectRef>,
    ) -> Result<Vec<Polygon>, SliceError> {
        let settings = &self.resolved.views.full;
        let wrapping = if settings.process.gcode.enable_wrapping_detection.0 {
            Some(super::layered_wrapping::area(
                self.project,
                settings,
                self.scale,
            )?)
        } else {
            None
        };
        let exclusion =
            super::layered_exclusion::prepare(self.project, self.resolved, self.is_bbl)?;
        let mut walk = Walk {
            context: self,
            wrapping,
            exclusion,
            warning,
            warning_link,
            previous: Vec::new(),
        };
        walk.run()
    }
}

struct Walk<'a, 'b> {
    context: &'b Context<'a>,
    wrapping: Option<Polygon>,
    exclusion: Option<super::layered_exclusion::Exclusion>,
    warning: &'b mut String,
    warning_link: &'b mut Option<ObjectRef>,
    previous: Vec<Polygon>,
}

impl Walk<'_, '_> {
    fn run(&mut self) -> Result<Vec<Polygon>, SliceError> {
        let context = self.context;
        let mut instances: Vec<_> = context
            .resolved
            .objects
            .iter()
            .flat_map(|object| {
                let source = &context.project.objects()[object.source_object_index];
                object.print_objects.iter().flat_map(move |print_object| {
                    print_object
                        .instance_indices
                        .iter()
                        .map(move |&index| (object.source_object_index, index, object, source))
                })
            })
            .collect();
        instances.sort_unstable_by_key(|(object_index, index, _, _)| (*object_index, *index));
        for (_, index, object, source) in instances {
            self.check_instance(object, source, index)?;
        }
        Ok(std::mem::take(&mut self.previous))
    }

    fn check_instance(
        &mut self,
        object: &ResolvedProjectObject,
        source: &ProjectObject,
        index: usize,
    ) -> Result<(), SliceError> {
        let context = self.context;
        let instance = &source.instances()[index];
        if !instance.printable() {
            return Ok(());
        }
        let hulls = super::layered_wrapping::instance_hulls(source, instance, context.scale)?;
        self.check_wrapping(source, instance, &hulls)?;
        if let Some(exclusion) = &self.exclusion {
            exclusion.check(context, object, index)?;
        }
        if super::layered_wrapping::intersects(&self.previous, &hulls)? {
            if self.warning_link.is_none() {
                *self.warning_link = Some(ObjectRef::from_instance(source, instance));
            }
            append_warning(self.warning, source.name());
        }
        self.previous.extend(hulls);
        Ok(())
    }

    fn check_wrapping(
        &self,
        source: &ProjectObject,
        instance: &crate::ProjectInstance,
        hulls: &[Polygon],
    ) -> Result<(), SliceError> {
        let Some(area) = &self.wrapping else {
            return Ok(());
        };
        if !super::layered_wrapping::intersects(std::slice::from_ref(area), hulls)? {
            return Ok(());
        }
        Err(collision(
            &self.context.resolved.views.full,
            self.context.plate_number,
            &format!(
                "{} is too close to the clumping detection area. There may be collisions when printing.\n",
                source.name()
            ),
            Some(WarningLink::object(ObjectRef::from_instance(
                source, instance,
            ))),
        ))
    }
}

fn append_warning(warning: &mut String, name: &str) {
    if !warning.is_empty() {
        warning.push('\n');
    }
    warning.push_str(&format!(
        "{name} is too close to others, and collisions may be caused."
    ));
}

pub(super) fn collision(
    settings: &ProjectSettings,
    plate_index: u32,
    text: &str,
    link: Option<WarningLink>,
) -> SliceError {
    SliceError::LayeredPrintCollision {
        message: text.to_owned(),
        plate_index,
        layer_height: f64::from(settings.process.object.layer_height.0 as f32),
        wall_loops: settings.process.region.wall_loops.0,
        sparse_infill_density: f64::from(settings.process.region.sparse_infill_density.0 as f32),
        validation: Box::new(crate::ValidationData::new(link)),
    }
}
