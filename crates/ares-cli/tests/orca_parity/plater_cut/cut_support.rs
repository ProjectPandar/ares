use ares_core::{
    CutConnector, CutConnectorAttributes, CutConnectorShape, CutConnectorStyle, CutConnectorType,
};

pub(super) fn plug_template() -> CutConnector {
    CutConnector {
        position: [0.0; 3],
        rotation: [1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0],
        radius: 1.25,
        height: 3.0,
        radius_tolerance: 0.0,
        height_tolerance: 0.1,
        z_angle: 0.0,
        attributes: CutConnectorAttributes {
            kind: CutConnectorType::Plug,
            style: CutConnectorStyle::Prism,
            shape: CutConnectorShape::Circle,
        },
        space_proportion: 0.3,
        bulge_proportion: 0.15,
    }
}
