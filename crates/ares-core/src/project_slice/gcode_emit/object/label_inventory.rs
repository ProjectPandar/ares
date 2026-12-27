//! GCode.cpp:2585-2601,5139-5203,7318-7347: global IDs and layer skip sets.

pub(in crate::project_slice::gcode_emit) struct LabelInventory {
    ids: Vec<u32>,
    registered: bool,
}

#[derive(Clone, Copy)]
pub(in crate::project_slice::gcode_emit) enum LabelMaskError {
    UnknownObjectId,
    EmptyBitset,
}

impl LabelMaskError {
    pub(in crate::project_slice::gcode_emit) const fn message(self) -> &'static str {
        match self {
            Self::UnknownObjectId => "Unknown label object id!",
            Self::EmptyBitset => "Label object id error!",
        }
    }
}

impl LabelInventory {
    pub(in crate::project_slice::gcode_emit) fn new(
        ids: impl Iterator<Item = u32>,
        registered: bool,
    ) -> Self {
        let mut ids = ids.collect::<Vec<_>>();
        ids.sort_unstable();
        Self { ids, registered }
    }

    pub(in crate::project_slice::gcode_emit) fn ids(&self) -> &[u32] {
        &self.ids
    }

    fn find_index(&self, id: u32) -> Option<usize> {
        let index = self.ids.partition_point(|&label| label < id);
        (self.ids.get(index) == Some(&id)).then_some(index)
    }

    fn index(&self, id: u32) -> usize {
        self.find_index(id).expect("unknown label object id")
    }

    pub(in crate::project_slice::gcode_emit) fn encode_one(
        &self,
        id: u32,
    ) -> Result<Option<[u8; 12]>, LabelMaskError> {
        if !self.registered {
            return Err(LabelMaskError::UnknownObjectId);
        }
        let index = self.find_index(id).ok_or(LabelMaskError::UnknownObjectId)?;
        let Some(bitset) = 1_u64.checked_shl(index as u32) else {
            return Ok(None);
        };
        Ok(Some(super::encode_base64(bitset.to_le_bytes())))
    }

    pub(in crate::project_slice::gcode_emit) fn encode(
        &self,
        ids: impl Iterator<Item = u32>,
    ) -> [u8; 12] {
        assert!(self.ids.len() < 64);
        let bitset = ids.fold(0_u64, |bits, id| bits | (1_u64 << self.index(id)));
        assert_ne!(bitset, 0, "label object id error");
        super::encode_base64(bitset.to_le_bytes())
    }

    pub(in crate::project_slice::gcode_emit) fn encode_skip_flush(
        &self,
        ids: impl Iterator<Item = u32>,
    ) -> Result<Option<[u8; 12]>, LabelMaskError> {
        let mut ids = ids.peekable();
        if ids.peek().is_none() {
            return Ok(None);
        }
        if !self.registered {
            return Err(LabelMaskError::UnknownObjectId);
        }
        assert!(self.ids.len() < 64);
        let mut bitset = 0_u64;
        for id in ids {
            let index = self.find_index(id).ok_or(LabelMaskError::UnknownObjectId)?;
            bitset |= 1_u64 << index;
        }
        if bitset == 0 {
            return Err(LabelMaskError::EmptyBitset);
        }
        Ok(Some(super::encode_base64(bitset.to_le_bytes())))
    }

    pub(in crate::project_slice::gcode_emit) fn layer(
        &self,
        ids: impl Iterator<Item = u32>,
    ) -> Option<LayerLabels> {
        // GCode.cpp:5182-5186; calibration jobs are not exposed by this API.
        if !(2..=64).contains(&self.ids.len()) {
            return None;
        }
        let mut ids = ids.collect::<Vec<_>>();
        ids.sort_unstable();
        ids.dedup();
        if ids.is_empty() {
            return None;
        }
        let encoded = if self.registered {
            Ok(self.encode(ids.iter().copied()))
        } else {
            Err(LabelMaskError::UnknownObjectId)
        };
        Some(LayerLabels { ids, encoded })
    }
}

pub(in crate::project_slice::gcode_emit) struct LayerLabels {
    ids: Vec<u32>,
    encoded: Result<[u8; 12], LabelMaskError>,
}

impl LayerLabels {
    pub(in crate::project_slice::gcode_emit) fn append_start(
        &self,
        output: &mut Vec<u8>,
        number: usize,
    ) -> Result<(), LabelMaskError> {
        let encoded = self.encoded?;
        self.append_ids(output, &format!("; object ids of layer {number} start: "));
        output.extend_from_slice(b"M624 ");
        output.extend_from_slice(&encoded);
        output.push(b'\n');
        Ok(())
    }

    pub(in crate::project_slice::gcode_emit) fn append_end(
        &self,
        output: &mut Vec<u8>,
        number: usize,
    ) {
        self.append_ids(output, &format!("; object ids of this layer{number} end: "));
        output.extend_from_slice(b"M625\n");
    }

    fn append_ids(&self, output: &mut Vec<u8>, prefix: &str) {
        output.extend_from_slice(prefix.as_bytes());
        for (index, id) in self.ids.iter().enumerate() {
            if index != 0 {
                output.push(b',');
            }
            output.extend_from_slice(id.to_string().as_bytes());
        }
        output.push(b'\n');
    }
}
