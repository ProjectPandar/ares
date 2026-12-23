#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd, serde::Serialize)]
pub enum ExtrusionRole {
    None,
    Perimeter,
    ExternalPerimeter,
    OverhangPerimeter,
    InternalInfill,
    SolidInfill,
    TopSolidInfill,
    BottomSurface,
    Ironing,
    BridgeInfill,
    InternalBridgeInfill,
    GapFill,
    Skirt,
    Brim,
    SupportMaterial,
    SupportMaterialInterface,
    SupportTransition,
    WipeTower,
    Custom,
    Mixed,
}

impl ExtrusionRole {
    pub fn from_name(name: &str) -> Self {
        match name {
            "Inner wall" => Self::Perimeter,
            "Outer wall" => Self::ExternalPerimeter,
            "Overhang wall" => Self::OverhangPerimeter,
            "Sparse infill" => Self::InternalInfill,
            "Internal solid infill" => Self::SolidInfill,
            "Top surface" => Self::TopSolidInfill,
            "Bottom surface" => Self::BottomSurface,
            "Ironing" => Self::Ironing,
            "Bridge" => Self::BridgeInfill,
            "Internal Bridge" => Self::InternalBridgeInfill,
            "Gap infill" => Self::GapFill,
            "Skirt" => Self::Skirt,
            "Brim" => Self::Brim,
            "Support" => Self::SupportMaterial,
            "Support interface" => Self::SupportMaterialInterface,
            "Support transition" => Self::SupportTransition,
            "Prime tower" => Self::WipeTower,
            "Custom" => Self::Custom,
            "Multiple" => Self::Mixed,
            _ => Self::None,
        }
    }

    pub const fn is_perimeter(self) -> bool {
        matches!(
            self,
            Self::Perimeter | Self::ExternalPerimeter | Self::OverhangPerimeter
        )
    }

    pub const fn is_internal_perimeter(self) -> bool {
        matches!(self, Self::Perimeter)
    }

    pub const fn is_external_perimeter(self) -> bool {
        matches!(self, Self::ExternalPerimeter)
    }

    pub const fn is_infill(self) -> bool {
        matches!(
            self,
            Self::InternalInfill
                | Self::SolidInfill
                | Self::TopSolidInfill
                | Self::BottomSurface
                | Self::Ironing
                | Self::BridgeInfill
                | Self::InternalBridgeInfill
        )
    }

    pub const fn is_top_surface(self) -> bool {
        matches!(self, Self::TopSolidInfill)
    }

    pub const fn is_solid_infill(self) -> bool {
        matches!(
            self,
            Self::BridgeInfill
                | Self::InternalBridgeInfill
                | Self::SolidInfill
                | Self::TopSolidInfill
                | Self::BottomSurface
                | Self::Ironing
        )
    }

    pub const fn is_bridge(self) -> bool {
        matches!(
            self,
            Self::BridgeInfill | Self::InternalBridgeInfill | Self::OverhangPerimeter
        )
    }

    pub const fn is_support(self) -> bool {
        matches!(
            self,
            Self::SupportMaterial | Self::SupportMaterialInterface | Self::SupportTransition
        )
    }
}
