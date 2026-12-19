use std::fmt;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SliceDataFormat {
    Compact,
    Tab,
}

#[derive(Clone, Debug, PartialEq)]
pub enum SliceDataError {
    /// Non-empty `support_layers` are deferred (`Print.cpp:6760-6820`).
    UnsupportedSupportLayers,
    /// Non-empty `unsupported_bridge_edges` are deferred (`Print.cpp:6209-6220`).
    UnsupportedBridgeEdges,
    NonFinite(String),
    MalformedJson(String),
    MissingField(String),
    WrongType(String),
    UnknownEntityType(String),
    /// A layer region's `config_hash` does not occur on the target object (`Print.cpp:7015-7032`).
    RegionHashMismatch {
        layer: usize,
        region: usize,
        print_z: f64,
        hash: u64,
    },
    /// A first-layer group volume index is outside the target object's volumes (`Print.cpp:7075-7110`).
    InvalidVolumeIndex {
        index: usize,
        volume_count: usize,
    },
}

impl fmt::Display for SliceDataError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::UnsupportedSupportLayers => f.write_str(
                "slicedata support_layers are not supported: Native adds support layers with \
                 slice_z -1 and never restores it (Print.cpp:7055-7056, 7050-7068; \
                 PrintObject.cpp:1443-1446)",
            ),
            Self::UnsupportedBridgeEdges => f.write_str(
                "slicedata unsupported_bridge_edges are not supported (Print.cpp:6209-6220)",
            ),
            Self::NonFinite(field) => write!(f, "non-finite slicedata number in {field}"),
            Self::MalformedJson(reason) => write!(f, "malformed slicedata JSON: {reason}"),
            Self::MissingField(field) => write!(f, "missing slicedata field '{field}'"),
            Self::WrongType(reason) => write!(f, "invalid slicedata type: {reason}"),
            Self::UnknownEntityType(kind) => write!(f, "unknown slicedata entity type '{kind}'"),
            Self::RegionHashMismatch {
                layer,
                region,
                print_z,
                hash,
            } => write!(
                f,
                "can not find print region of layer {layer}, print_z {print_z}, layer_region {region}, config_hash {hash}"
            ),
            Self::InvalidVolumeIndex {
                index,
                volume_count,
            } => write!(
                f,
                "can not find volume index {index} in firstlayer groups, volume_count {volume_count}"
            ),
        }
    }
}

impl std::error::Error for SliceDataError {}
