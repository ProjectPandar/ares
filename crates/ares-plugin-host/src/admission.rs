use wasmparser::types::TypesRef;
use wasmparser::{
    ExportSectionReader, ExternalKind, FuncToValidate, FuncValidatorAllocations, FunctionBody,
    Parser, Payload, ValType, ValidPayload, Validator, ValidatorResources, WasmFeatures,
};

use crate::{ALLOC, LoadError, MAX_MODULE_BYTES, MEMORY, POST_PROCESS};

pub(super) const FEATURES: WasmFeatures = WasmFeatures::WASM1
    .union(WasmFeatures::BULK_MEMORY)
    .union(WasmFeatures::SIGN_EXTENSION)
    .difference(WasmFeatures::FLOATS);
const MAX_FUNCTION_SLOTS: u32 = 128;
const MAX_CONTROL_FRAMES: u32 = 128;

pub(super) fn validate(wasm: &[u8]) -> Result<(), LoadError> {
    if wasm.len() > MAX_MODULE_BYTES {
        return Err(LoadError("WASM module exceeds the size limit".into()));
    }
    if !Parser::is_core_wasm(wasm) {
        return Err(LoadError("expected a binary core WASM module".into()));
    }
    let mut validator = Validator::new_with_features(FEATURES);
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
            Payload::TableSection(reader) if reader.count() != 0 => {
                return Err(LoadError("WASM guest cannot define tables".into()));
            }
            Payload::ExportSection(reader) => exports.read(reader.clone())?,
            _ => {}
        }
        match validator.payload(&payload)? {
            ValidPayload::Func(function, body) => {
                allocations = validate_function(function, body, allocations)?;
            }
            ValidPayload::End(types) => exports.check(types.as_ref())?,
            _ => {}
        }
    }
    Ok(())
}

fn validate_function(
    function: FuncToValidate<ValidatorResources>,
    body: FunctionBody<'_>,
    allocations: FuncValidatorAllocations,
) -> Result<FuncValidatorAllocations, LoadError> {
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
        function.op(offset, &operators.read()?)?;
        if locals + function.operand_stack_height() > MAX_FUNCTION_SLOTS {
            return Err(LoadError(
                "WASM guest function exceeds the slot limit".into(),
            ));
        }
        if function.control_stack_height() > MAX_CONTROL_FRAMES {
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
}

impl GuestExports {
    fn read(&mut self, exports: ExportSectionReader<'_>) -> Result<(), LoadError> {
        for export in exports {
            let export = export?;
            match (export.name, export.kind) {
                (MEMORY, ExternalKind::Memory) => self.memory = true,
                (ALLOC, ExternalKind::Func) => self.alloc = Some(export.index),
                (POST_PROCESS, ExternalKind::Func) => self.process = Some(export.index),
                _ => {}
            }
        }
        Ok(())
    }

    fn check(&self, types: TypesRef<'_>) -> Result<(), LoadError> {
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
        ] {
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
