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
}

impl fmt::Display for SliceDataError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::UnsupportedSupportLayers => {
                f.write_str("slicedata support_layers are not supported (Print.cpp:6760-6820)")
            }
            Self::UnsupportedBridgeEdges => f.write_str(
                "slicedata unsupported_bridge_edges are not supported (Print.cpp:6209-6220)",
            ),
            Self::NonFinite(field) => write!(f, "non-finite slicedata number in {field}"),
        }
    }
}

impl std::error::Error for SliceDataError {}
