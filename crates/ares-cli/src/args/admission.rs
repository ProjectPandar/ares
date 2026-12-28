use super::{Action, ConflictTiming, DirectSliceArgs, SliceArgs};

impl DirectSliceArgs {
    pub(crate) fn strict_enabled(&self) -> bool {
        self.strict.unwrap_or(false)
    }

    pub(crate) fn strict_present(&self) -> bool {
        self.strict.is_some()
    }

    pub(crate) fn inspected(&self) -> bool {
        self.inspect_mesh.is_some() || self.inspect_paint.is_some()
    }

    pub(crate) fn action_present(&self, action: Action) -> bool {
        self.actions.contains(action)
    }

    pub(crate) fn no_check_enabled(&self) -> bool {
        self.no_check == Some(true)
    }

    pub(crate) fn slice_no_check(&self) -> bool {
        self.no_check_enabled() && self.actions.before_slice(Action::NoCheck)
    }

    pub(crate) fn slice_export_slicedata(&self) -> Option<&std::path::Path> {
        self.actions
            .before_slice(Action::ExportSlicedata)
            .then_some(self.export_slicedata.as_deref())
            .flatten()
    }

    pub(crate) fn slice_load_slicedata(&self) -> Option<&std::path::Path> {
        self.actions
            .before_slice(Action::LoadSlicedata)
            .then_some(self.load_slicedata.as_deref())
            .flatten()
    }

    pub(crate) fn slicedata_conflict(&self) -> Option<ConflictTiming> {
        self.actions
            .slicedata_conflict(self.repetitions.is_some_and(|count| count > 1))
    }

    pub(crate) fn inspect_admission_conflict(&self) -> Option<(String, String)> {
        let checker = if self.action_present(Action::InspectMesh) {
            Action::InspectMesh
        } else if self.action_present(Action::InspectPaint) {
            Action::InspectPaint
        } else {
            return None;
        };
        self.actions
            .ordered()
            .find(|action| {
                *action != checker
                    && !matches!(
                        action,
                        Action::Uptodate
                            | Action::LoadDefaultFila
                            | Action::MinSave
                            | Action::Mtcpp
                            | Action::Mstpp
                            | Action::NoCheck
                            | Action::NormativeCheck
                            | Action::Pipe
                    )
            })
            .map(|action| (checker.flag(), action.flag()))
    }

    pub(crate) fn strict_only_route(&self) -> bool {
        self.strict_present()
            && self.selection.is_none()
            && self.export_settings.is_none()
            && self.export_3mf.is_none()
            && !self.export_stl
            && self.export_stls.is_none()
            && !self.info
            && self.inspect_mesh.is_none()
            && self.inspect_paint.is_none()
            && !self.help
            && !self.assemble
            && self.load_assemble_list.is_none()
    }

    /// `OrcaSlicer.cpp:1389-1457`: global strict/no-check and inspect action admission run
    /// before any model is loaded, transform applied, or action emitted.
    pub(crate) fn early_admission_failure(&self) -> Option<crate::failure::CliFailure> {
        let report = self
            .outputdir
            .as_deref()
            .unwrap_or_else(|| std::path::Path::new(""))
            .join("result.json");
        #[cfg(not(target_os = "linux"))]
        let _ = &report;
        if self.strict_enabled() && self.no_check_enabled() {
            return Some(crate::failure::CliFailure::strict_no_check(
                #[cfg(target_os = "linux")]
                &report,
            ));
        }
        if let Some((checker, action)) = self.inspect_admission_conflict() {
            return Some(crate::failure::CliFailure::invalid_parameters(
                #[cfg(target_os = "linux")]
                &report,
                format!("--{checker} cannot be combined with --{action}\n"),
            ));
        }
        let inspected = if self.action_present(Action::InspectMesh)
            && !self.action_present(Action::InspectPaint)
        {
            Some("inspect-mesh")
        } else if self.action_present(Action::InspectPaint)
            && !self.action_present(Action::InspectMesh)
        {
            Some("inspect-paint")
        } else {
            None
        };
        if let Some(action) = inspected
            && self.inputs.is_empty()
            && self
                .load_assemble_list
                .as_deref()
                .is_none_or(|path| path.as_os_str().is_empty())
        {
            return Some(crate::failure::CliFailure::invalid_parameters(
                #[cfg(target_os = "linux")]
                &report,
                format!("--{action} needs an input file or --load-assemble-list\n"),
            ));
        }
        None
    }

    pub(crate) fn help_only(&self) -> bool {
        self.help
            && self.selection.is_none()
            && self.export_settings.is_none()
            && self.export_3mf.is_none()
            && !self.export_stl
            && self.export_stls.is_none()
            && self.inspect_mesh.is_none()
            && self.inspect_paint.is_none()
            && !self.info
    }
}

impl DirectSliceArgs {
    pub(crate) fn reject_strict_no_check(
        &self,
        _output: &std::path::Path,
    ) -> Result<(), crate::failure::CliFailure> {
        if self.no_check_enabled() && self.strict_enabled() {
            return Err(crate::failure::CliFailure::strict_no_check(
                #[cfg(target_os = "linux")]
                _output,
            ));
        }
        Ok(())
    }
}

impl SliceArgs {
    pub(crate) fn slice_export_slicedata(&self) -> Option<&std::path::Path> {
        self.actions
            .before_slice(Action::ExportSlicedata)
            .then_some(self.export_slicedata.as_deref())
            .flatten()
    }

    pub(crate) fn slice_load_slicedata(&self) -> Option<&std::path::Path> {
        self.actions
            .before_slice(Action::LoadSlicedata)
            .then_some(self.load_slicedata.as_deref())
            .flatten()
    }

    pub(crate) fn slicedata_conflict(&self) -> Option<ConflictTiming> {
        self.actions.slicedata_conflict(false)
    }
}
