use super::XmlRole;

/// Non-namespace-aware Expat handler vocabulary: handlers compare the raw
/// qualified name with `strcmp` (`bbs_3mf.cpp:3556-3605,3650-3720,5126-5136`).
pub(super) fn allows(role: XmlRole, name: &[u8]) -> bool {
    match role {
        XmlRole::Model => matches!(
            name,
            b"model"
                | b"metadata"
                | b"resources"
                | b"object"
                | b"colorgroup"
                | b"color"
                | b"mesh"
                | b"vertices"
                | b"vertex"
                | b"triangles"
                | b"triangle"
                | b"components"
                | b"component"
                | b"build"
                | b"item"
        ),
        XmlRole::ModelSettings => matches!(
            name,
            b"config"
                | b"object"
                | b"volume"
                | b"part"
                | b"mesh_stat"
                | b"metadata"
                | b"slic3rpe:shape"
                | b"slic3rpe:text"
                | b"plate"
                | b"model_instance"
                | b"instance"
                | b"filament"
                | b"mixed_filament"
                | b"warning"
                | b"nozzle"
                | b"assemble"
                | b"assemble_item"
                | b"text_info"
        ),
        XmlRole::Relationships => matches!(name, b"Relationships" | b"Relationship"),
        XmlRole::LayerConfigRanges | XmlRole::CutInformation => matches!(
            name,
            b"objects"
                | b"object"
                | b"range"
                | b"option"
                | b"cut_id"
                | b"connectors"
                | b"connector"
        ),
    }
}
