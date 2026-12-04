use wasmparser::types::TypesRef;
use wasmparser::{
    ExportSectionReader, ExternalKind, FuncToValidate, FuncValidatorAllocations, FunctionBody,
    Operator, Parser, Payload, ValType, ValidPayload, Validator, ValidatorResources, WasmFeatures,
};

use crate::{ALLOC, Entry, LoadError, MAX_MODULE_BYTES, MEMORY, PERIMETERS, POST_PROCESS};

const FEATURES: WasmFeatures = WasmFeatures::WASM1
    .union(WasmFeatures::BULK_MEMORY)
    .union(WasmFeatures::SIGN_EXTENSION)
    .difference(WasmFeatures::FLOATS);
const MAX_FUNCTION_SLOTS: u32 = 128;
const MAX_CONTROL_FRAMES: u32 = 128;

#[derive(Clone, Copy)]
pub(super) enum Profile {
    Guest,
    Runner,
}

impl Profile {
    pub(super) const fn features(self) -> WasmFeatures {
        match self {
            Self::Guest => FEATURES,
            Self::Runner => FEATURES
                .union(WasmFeatures::FLOATS)
                .union(WasmFeatures::SATURATING_FLOAT_TO_INT)
                .union(WasmFeatures::CALL_INDIRECT_OVERLONG),
        }
    }
}

pub(super) fn validate(wasm: &[u8], profile: Profile, entry: Entry) -> Result<(), LoadError> {
    let max_bytes = match profile {
        Profile::Guest => MAX_MODULE_BYTES,
        Profile::Runner => crate::javascript::MAX_RUNNER_BYTES,
    };
    if wasm.len() > max_bytes {
        return Err(LoadError("WASM module exceeds the size limit".into()));
    }
    if !Parser::is_core_wasm(wasm) {
        return Err(LoadError("expected a binary core WASM module".into()));
    }
    let mut validator = Validator::new_with_features(profile.features());
    let mut allocations = FuncValidatorAllocations::default();
    let mut exports = GuestExports::default();
    for payload in Parser::new(0).parse_all(wasm) {
        let payload = payload?;
        match &payload {
            Payload::StartSection { .. } => {
                return Err(LoadError(
                    "WASM guest cannot define a start function".into(),
                ));
            }
            Payload::ImportSection(reader) if reader.count() != 0 => {
                return Err(LoadError("WASM guest cannot import external values".into()));
            }
            Payload::TableSection(reader) => check_tables(reader.clone(), profile)?,
            Payload::ElementSection(reader) if matches!(profile, Profile::Runner) => {
                check_elements(reader.clone())?;
            }
            Payload::ExportSection(reader) => exports.read(reader.clone())?,
            _ => {}
        }
        match validator.payload(&payload)? {
            ValidPayload::Func(function, body) => {
                allocations = validate_function(function, body, allocations, profile)?;
            }
            ValidPayload::End(types) => exports.check(types.as_ref(), entry)?,
            _ => {}
        }
    }
    Ok(())
}

fn check_tables(
    reader: wasmparser::TableSectionReader<'_>,
    profile: Profile,
) -> Result<(), LoadError> {
    if reader.count() == 0 {
        return Ok(());
    }
    if matches!(profile, Profile::Guest) {
        return Err(LoadError("WASM guest cannot define tables".into()));
    }
    if reader.count() == 1 {
        let ty = reader.into_iter().next().unwrap()?.ty;
        if ty.element_type == wasmparser::RefType::FUNCREF
            && ty.initial <= 1_024
            && ty.maximum == Some(ty.initial)
        {
            return Ok(());
        }
    }
    Err(LoadError(
        "WASM runner requires a fixed function table".into(),
    ))
}

fn check_elements(reader: wasmparser::ElementSectionReader<'_>) -> Result<(), LoadError> {
    for element in reader {
        if !matches!(element?.kind, wasmparser::ElementKind::Active { .. }) {
            return Err(LoadError(
                "WASM runner requires active table elements".into(),
            ));
        }
    }
    Ok(())
}

fn validate_function(
    function: FuncToValidate<ValidatorResources>,
    body: FunctionBody<'_>,
    allocations: FuncValidatorAllocations,
    profile: Profile,
) -> Result<FuncValidatorAllocations, LoadError> {
    let max_controls = match profile {
        Profile::Guest => MAX_CONTROL_FRAMES,
        Profile::Runner => 320,
    };
    let mut function = function.into_validator(allocations);
    function.read_locals(&mut body.get_binary_reader())?;
    let locals = function.len_locals();
    if locals > MAX_FUNCTION_SLOTS {
        return Err(LoadError(
            "WASM guest function exceeds the slot limit".into(),
        ));
    }
    let mut operators = body.get_operators_reader()?;
    while !operators.eof() {
        let offset = operators.original_position();
        let op = operators.read()?;
        if matches!(profile, Profile::Runner)
            && matches!(
                op,
                Operator::TableInit { .. } | Operator::ElemDrop { .. } | Operator::TableCopy { .. }
            )
        {
            return Err(LoadError("WASM guest cannot mutate tables".into()));
        }
        function.op(offset, &op)?;
        if locals + function.operand_stack_height() > MAX_FUNCTION_SLOTS {
            return Err(LoadError(
                "WASM guest function exceeds the slot limit".into(),
            ));
        }
        if function.control_stack_height() > max_controls {
            return Err(LoadError(
                "WASM guest function exceeds the control frame limit".into(),
            ));
        }
    }
    operators.finish()?;
    Ok(function.into_allocations())
}

#[derive(Default)]
struct GuestExports {
    memory: bool,
    alloc: Option<u32>,
    process: Option<u32>,
    perimeters: Option<u32>,
}

impl GuestExports {
    fn read(&mut self, exports: ExportSectionReader<'_>) -> Result<(), LoadError> {
        for export in exports {
            let export = export?;
            match (export.name, export.kind) {
                (MEMORY, ExternalKind::Memory) => self.memory = true,
                (ALLOC, ExternalKind::Func) => self.alloc = Some(export.index),
                (POST_PROCESS, ExternalKind::Func) => self.process = Some(export.index),
                (PERIMETERS, ExternalKind::Func) => self.perimeters = Some(export.index),
                _ => {}
            }
        }
        Ok(())
    }

    fn check(&self, types: TypesRef<'_>, entry: Entry) -> Result<(), LoadError> {
        if !self.memory {
            return Err(LoadError("WASM guest must export memory".into()));
        }
        for (name, index, params, result) in [
            (ALLOC, self.alloc, &[ValType::I32][..], ValType::I32),
            (
                POST_PROCESS,
                self.process,
                &[ValType::I32; 4][..],
                ValType::I64,
            ),
        ]
        .into_iter()
        .chain(matches!(entry, Entry::Perimeters).then_some((
            PERIMETERS,
            self.perimeters,
            &[ValType::I32; 4][..],
            ValType::I64,
        ))) {
            let matches = index.is_some_and(|index| {
                let signature = types[types.core_function_at(index)].unwrap_func();
                signature.params() == params && signature.results() == [result]
            });
            if !matches {
                return Err(LoadError(format!(
                    "WASM guest has no {name} export with the required signature"
                )));
            }
        }
        Ok(())
    }
}
