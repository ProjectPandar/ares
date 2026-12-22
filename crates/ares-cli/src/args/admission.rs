use clap::{ArgMatches, parser::ValueSource};

use super::DirectSliceArgs;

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

    pub(crate) fn action_present(&self, action: &str) -> bool {
        self.action_order.contains(&action)
    }

    pub(crate) fn inspect_admission_conflict(&self) -> Option<(&'static str, &'static str)> {
        let checker = if self.action_present("inspect_mesh") {
            "inspect_mesh"
        } else if self.action_present("inspect_paint") {
            "inspect_paint"
        } else {
            return None;
        };
        self.action_order
            .iter()
            .copied()
            .find(|action| {
                let action = *action;
                action != checker
                    && !matches!(
                        action,
                        "uptodate"
                            | "load_defaultfila"
                            | "min_save"
                            | "mtcpp"
                            | "mstpp"
                            | "no_check"
                            | "normative_check"
                            | "pipe"
                    )
            })
            .map(|action| (checker, action))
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
        if self.strict_enabled() && self.no_check {
            return Some(crate::failure::CliFailure::strict_no_check(
                #[cfg(target_os = "linux")]
                &report,
            ));
        }
        if let Some((checker, action)) = self.inspect_admission_conflict() {
            let checker = checker.replace('_', "-");
            let action = action.replace('_', "-");
            return Some(crate::failure::CliFailure::invalid_parameters(
                #[cfg(target_os = "linux")]
                &report,
                format!("--{checker} cannot be combined with --{action}\n"),
            ));
        }
        let inspected =
            if self.action_present("inspect_mesh") && !self.action_present("inspect_paint") {
                Some("inspect-mesh")
            } else if self.action_present("inspect_paint") && !self.action_present("inspect_mesh") {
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

    pub(crate) fn action_order(matches: &ArgMatches) -> Vec<&'static str> {
        const ACTIONS: [(&str, &str); 20] = [
            ("export_3mf", "export_3mf"),
            ("export_slicedata", "export_slicedata"),
            ("load_slicedata", "load_slicedata"),
            ("export_stl", "export_stl"),
            ("export_stls", "export_stls"),
            ("selection", "slice"),
            ("help", "help"),
            ("uptodate", "uptodate"),
            ("load_defaultfila", "load_defaultfila"),
            ("min_save", "min_save"),
            ("mtcpp", "mtcpp"),
            ("mstpp", "mstpp"),
            ("no_check", "no_check"),
            ("strict", "strict"),
            ("normative_check", "normative_check"),
            ("info", "info"),
            ("inspect_mesh", "inspect_mesh"),
            ("inspect_paint", "inspect_paint"),
            ("export_settings", "export_settings"),
            ("pipe", "pipe"),
        ];
        let mut present: Vec<(usize, &'static str)> = ACTIONS
            .into_iter()
            .filter_map(|(id, action)| {
                (matches.value_source(id) == Some(ValueSource::CommandLine))
                    .then(|| matches.index_of(id).map(|index| (index, action)))
                    .flatten()
            })
            .collect();
        present.sort_unstable_by_key(|(index, _)| *index);
        present.into_iter().map(|(_, action)| action).collect()
    }
}
