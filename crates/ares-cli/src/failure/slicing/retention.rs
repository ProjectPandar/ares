use ares_core::SliceError;

/// Whether a failed slice reaches `result.json` after `OrcaSlicer.cpp:7142-7178`
/// has drained `g_slicing_warnings` into `sliced_info.warnings`. Exceptions from
/// `Print::process()` or before the warning loop leave the report empty; export
/// and post-export failures keep the warnings already recorded.
pub(crate) fn keeps_slicing_warnings(error: &SliceError) -> bool {
    use ares_core::plugin::SlicingPipelineStep;
    match error {
        SliceError::Slicing { export_started, .. } => *export_started,
        SliceError::CustomGCode { .. }
        | SliceError::ToolpathOutsidePrintableArea { .. }
        | SliceError::NonFiniteFeedrate { .. }
        | SliceError::SlicingWarningsRejected => true,
        SliceError::Plugin { step, .. } => matches!(
            step,
            SlicingPipelineStep::SimplifyPath | SlicingPipelineStep::GCodePostProcess
        ),
        SliceError::EmptyInput
        | SliceError::MissingProjectPlate(_)
        | SliceError::InvalidPlateSelection { .. }
        | SliceError::NozzleManualAdmission
        | SliceError::InvalidInput(_)
        | SliceError::LoadedFilamentsExceedProject { .. }
        | SliceError::DownwardCheckRequiresSavedPlates
        | SliceError::EmbeddedFilamentPresetEmptyId
        | SliceError::EmbeddedPresetIni(_)
        | SliceError::InvalidScaleRatio(_)
        | SliceError::InvalidRotationAngle(_)
        | SliceError::StlRepairCycle
        | SliceError::NonFiniteStlGeometry
        | SliceError::ColoredObjMissingFilaments
        | SliceError::ColoredObjFilamentColourOverride
        | SliceError::FlowSpacing(_)
        | SliceError::HubAms(_)
        | SliceError::AssemblyArrangeFailed
        | SliceError::InvalidPresetFile(_)
        | SliceError::UnsupportedPresetSource { .. }
        | SliceError::VendorVersionInvalid { .. }
        | SliceError::PresetScalarOverflow(_)
        | SliceError::FilamentSupportCount { .. }
        | SliceError::ModelRead(_)
        | SliceError::PresetAdmission(_)
        | SliceError::FileVersionNotSupported
        | SliceError::FileListInvalidOrder
        | SliceError::FilamentSupportPaletteMismatch { .. }
        | SliceError::InvalidPrinterTechnology
        | SliceError::PostProcessNotSupported
        | SliceError::NewMachineNotSupported { .. }
        | SliceError::ProcessNotCompatible
        | SliceError::MachineSwitchDefaultProcess { .. }
        | SliceError::PrintableSizeExceedsDefault { .. }
        | SliceError::EmptySelectedPlate
        | SliceError::NoSuitableObjects(_)
        | SliceError::EmptyVolumeBeforeApply
        | SliceError::PartlyOutside(_)
        | SliceError::NoPrintableObjectsAfterSkip { .. }
        | SliceError::GroundFacePointMiss
        | SliceError::EmptyVolumeAfterUnrotatedArrange { .. }
        | SliceError::TriangleCountExceedsLimit { .. }
        | SliceError::InvalidValuesInProject(_)
        | SliceError::Validate { .. }
        | SliceError::SequentialPrintCollision { .. }
        | SliceError::FilamentsDifferentTemperature { .. }
        | SliceError::LayeredPrintCollision { .. }
        | SliceError::FilamentHeadGrouping { .. }
        | SliceError::BedExcludeCoversBed { .. }
        | SliceError::EmptyFirstLayers { .. }
        | SliceError::WipeTowerOutsidePrintableArea { .. }
        | SliceError::FilamentNotSupportedByMappedExtruder { .. }
        | SliceError::MixedFilamentInvalid { .. }
        | SliceError::FilamentCanNotMap { .. }
        | SliceError::Canceled
        | SliceError::CliPrecheckComplete
        | SliceError::GcodePathConflict(_)
        | SliceError::UnsupportedProjectFeature(_)
        | SliceError::StlRepairOrderDependentHole
        | SliceError::UnsupportedModelFormat { .. }
        | SliceError::SliceData(_) => false,
    }
}
