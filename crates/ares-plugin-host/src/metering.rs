use wasm_encoder::{
    BlockType, CodeSection, ConstExpr, Encode, ExportKind, GlobalType, Instruction, MemorySection,
    MemoryType, Module, RawSection, SectionId, ValType,
};
use wasmparser::{BinaryReader, CodeSectionReader, Operator, Parser, Payload, Validator};

use crate::{
    Entry, LoadError,
    admission::{self, Profile},
};

pub(super) const FUEL_EXPORT: &str = "__ares_fuel";
pub(super) const EXHAUSTED: i64 = -1;
pub(super) const DEPTH_EXHAUSTED: i64 = -2;
const MAX_METERED_GUEST_BYTES: usize = 2 << 20;
const MAX_METERED_RUNNER_BYTES: usize = 4 << 20;
const MAX_MEMORY_PAGES: u64 = 1_024;
const MEMORY_OPERATION_COST: i64 = 65_536;

const fn max_metered_bytes(profile: Profile) -> usize {
    match profile {
        Profile::Guest => MAX_METERED_GUEST_BYTES,
        Profile::Runner => MAX_METERED_RUNNER_BYTES,
    }
}

fn metered_size_error(profile: Profile) -> LoadError {
    LoadError(match profile {
        Profile::Guest => "metered WASM guest exceeds the size limit".into(),
        Profile::Runner => "metered WASM runner exceeds the size limit".into(),
    })
}

pub(super) fn instrument(
    wasm: &[u8],
    profile: Profile,
    entry: Entry,
) -> Result<Vec<u8>, LoadError> {
    admission::validate(wasm, profile, entry)?;

    let mut module = Module::new();
    let mut fuel_index = None;
    let mut exported = false;
    for payload in Parser::new(0).parse_all(wasm) {
        let payload = payload?;
        let Some((id, range)) = payload.as_section() else {
            continue;
        };
        let section = &wasm[range.start as usize..range.end as usize];
        match payload {
            Payload::MemorySection(reader) => {
                module.section(&capped_memory(reader)?);
            }
            Payload::GlobalSection(reader) => {
                fuel_index = Some(reader.count());
                append_meter_globals(
                    &mut module,
                    reader.count(),
                    &wasm[reader.original_position() as usize..range.end as usize],
                    profile,
                );
            }
            Payload::ExportSection(reader) => {
                let count = reader.count();
                let start = reader.original_position() as usize;
                reject_reserved_export(reader)?;
                let index = *fuel_index.get_or_insert_with(|| {
                    append_meter_globals(&mut module, 0, &[], profile);
                    0
                });
                let mut data = Vec::new();
                (count + 1).encode(&mut data);
                data.extend_from_slice(&wasm[start..range.end as usize]);
                FUEL_EXPORT.encode(&mut data);
                ExportKind::Global.encode(&mut data);
                index.encode(&mut data);
                module.section(&RawSection { id, data: &data });
                exported = true;
            }
            Payload::CodeSectionStart { .. } => {
                let index = fuel_index
                    .filter(|_| exported)
                    .ok_or_else(missing_exports)?;
                let code = meter_code_section(section, range.start, wasm, index, profile)?;
                module.section(&code);
            }
            Payload::CustomSection(_) => {}
            _ => {
                module.section(&RawSection { id, data: section });
            }
        }
    }
    if !exported {
        return Err(missing_exports());
    }
    let bytes = module.finish();
    if bytes.len() > max_metered_bytes(profile) {
        return Err(metered_size_error(profile));
    }
    Validator::new_with_features(profile.features()).validate_all(&bytes)?;
    Ok(bytes)
}

fn capped_memory(reader: wasmparser::MemorySectionReader<'_>) -> Result<MemorySection, LoadError> {
    let mut memory = MemorySection::new();
    for ty in reader {
        let ty = ty?;
        let maximum = ty.maximum.unwrap_or(MAX_MEMORY_PAGES).min(MAX_MEMORY_PAGES);
        if ty.initial > maximum {
            return Err(LoadError(
                "WASM guest initial memory exceeds the limit".into(),
            ));
        }
        memory.memory(MemoryType {
            minimum: ty.initial,
            maximum: Some(maximum),
            memory64: false,
            shared: false,
            page_size_log2: None,
        });
    }
    Ok(memory)
}

fn reject_reserved_export(reader: wasmparser::ExportSectionReader<'_>) -> Result<(), LoadError> {
    for export in reader {
        if export?.name == FUEL_EXPORT {
            return Err(LoadError("WASM guest uses a reserved export name".into()));
        }
    }
    Ok(())
}

fn missing_exports() -> LoadError {
    LoadError("WASM guest has no ABI exports".into())
}

fn append_meter_globals(module: &mut Module, count: u32, globals: &[u8], profile: Profile) {
    let runner = matches!(profile, Profile::Runner);
    let mut data = Vec::new();
    (count + if runner { 4 } else { 2 }).encode(&mut data);
    data.extend_from_slice(globals);
    GlobalType {
        val_type: ValType::I64,
        mutable: true,
        shared: false,
    }
    .encode(&mut data);
    ConstExpr::i64_const(0).encode(&mut data);
    GlobalType {
        val_type: ValType::I32,
        mutable: true,
        shared: false,
    }
    .encode(&mut data);
    ConstExpr::i32_const(if runner { 127 } else { 31 }).encode(&mut data);
    if runner {
        for (val_type, init) in [
            (ValType::F32, ConstExpr::f32_const(0.0.into())),
            (ValType::F64, ConstExpr::f64_const(0.0.into())),
        ] {
            GlobalType {
                val_type,
                mutable: true,
                shared: false,
            }
            .encode(&mut data);
            init.encode(&mut data);
        }
    }
    module.section(&RawSection {
        id: SectionId::Global.into(),
        data: &data,
    });
}

fn meter_code_section(
    section: &[u8],
    offset: u64,
    wasm: &[u8],
    fuel: u32,
    profile: Profile,
) -> Result<CodeSection, LoadError> {
    let max_bytes = max_metered_bytes(profile);
    let mut code = CodeSection::new();
    let mut output = Vec::new();
    let mut metered_code_bytes = 0usize;
    for function in CodeSectionReader::new(BinaryReader::new(section, offset))? {
        let function = function?;
        let mut ops = function.get_operators_reader()?;
        output.clear();
        output.extend_from_slice(
            &wasm[function.range().start as usize..ops.original_position() as usize],
        );
        let remaining = max_bytes
            .checked_sub(metered_code_bytes)
            .ok_or_else(|| metered_size_error(profile))?;
        meter_body(&mut output, &mut ops, wasm, fuel, (profile, remaining))?;
        metered_code_bytes = metered_code_bytes.saturating_add(output.len());
        if metered_code_bytes > max_bytes {
            return Err(metered_size_error(profile));
        }
        code.raw(&output);
    }
    Ok(code)
}

fn meter_body(
    output: &mut Vec<u8>,
    ops: &mut wasmparser::OperatorsReader<'_>,
    wasm: &[u8],
    fuel: u32,
    (profile, max_body_bytes): (Profile, usize),
) -> Result<(), LoadError> {
    let mut start = ops.original_position() as usize;
    let mut cost = 0;
    while !ops.eof() {
        let op = ops.read()?;
        let end = ops.original_position() as usize;
        match op {
            // Branches land after the loop header, else, or end delimiter.
            Operator::Block { .. } | Operator::Loop { .. } | Operator::Else | Operator::End => {
                debit(output, fuel, cost);
                output.extend_from_slice(&wasm[start..end]);
            }
            Operator::Call { .. } | Operator::CallIndirect { .. } => {
                debit(output, fuel, cost + 1);
                let depth = fuel + 1;
                enter_call(output, fuel, depth);
                output.extend_from_slice(&wasm[start..end]);
                adjust_depth(output, depth, 1);
            }
            Operator::If { .. }
            | Operator::Br { .. }
            | Operator::BrIf { .. }
            | Operator::BrTable { .. }
            | Operator::Return
            | Operator::Unreachable => {
                debit(output, fuel, cost + 1);
                output.extend_from_slice(&wasm[start..end]);
            }
            Operator::MemoryCopy { .. }
            | Operator::MemoryFill { .. }
            | Operator::MemoryInit { .. }
            | Operator::MemoryGrow { .. } => {
                cost += MEMORY_OPERATION_COST;
                continue;
            }
            _ if matches!(profile, Profile::Runner)
                && let Some(ty) = nan_result(&op) =>
            {
                debit(output, fuel, cost + 1);
                output.extend_from_slice(&wasm[start..end]);
                canonicalize(output, fuel + 2, ty);
            }
            _ => {
                cost += 1;
                continue;
            }
        }
        if output.len() > max_body_bytes {
            return Err(metered_size_error(profile));
        }
        cost = 0;
        start = end;
    }
    Ok(())
}

fn nan_result(op: &Operator<'_>) -> Option<ValType> {
    use Operator::*;
    match op {
        F32Add | F32Sub | F32Mul | F32Div | F32Min | F32Max | F32Sqrt | F32Ceil | F32Floor
        | F32Trunc | F32Nearest | F32DemoteF64 => Some(ValType::F32),
        F64Add | F64Sub | F64Mul | F64Div | F64Min | F64Max | F64Sqrt | F64Ceil | F64Floor
        | F64Trunc | F64Nearest | F64PromoteF32 => Some(ValType::F64),
        _ => None,
    }
}

fn canonicalize(output: &mut Vec<u8>, scratch: u32, ty: ValType) {
    let (global, ne, nan) = if ty == ValType::F32 {
        (
            scratch,
            Instruction::F32Ne,
            Instruction::F32Const(f32::NAN.into()),
        )
    } else {
        (
            scratch + 1,
            Instruction::F64Ne,
            Instruction::F64Const(f64::NAN.into()),
        )
    };
    for instruction in [
        Instruction::GlobalSet(global),
        Instruction::GlobalGet(global),
        Instruction::GlobalGet(global),
        ne,
        Instruction::If(BlockType::Result(ty)),
        nan,
        Instruction::Else,
        Instruction::GlobalGet(global),
        Instruction::End,
    ] {
        instruction.encode(output);
    }
}

fn enter_call(output: &mut Vec<u8>, fuel: u32, depth: u32) {
    for instruction in [
        Instruction::GlobalGet(depth),
        Instruction::I32Eqz,
        Instruction::If(BlockType::Empty),
        Instruction::I64Const(DEPTH_EXHAUSTED),
        Instruction::GlobalSet(fuel),
        Instruction::Unreachable,
        Instruction::End,
    ] {
        instruction.encode(output);
    }
    adjust_depth(output, depth, -1);
}

fn adjust_depth(output: &mut Vec<u8>, depth: u32, delta: i32) {
    for instruction in [
        Instruction::GlobalGet(depth),
        Instruction::I32Const(delta),
        Instruction::I32Add,
        Instruction::GlobalSet(depth),
    ] {
        instruction.encode(output);
    }
}

fn debit(output: &mut Vec<u8>, fuel: u32, cost: i64) {
    if cost == 0 {
        return;
    }
    for instruction in [
        Instruction::GlobalGet(fuel),
        Instruction::I64Const(cost),
        Instruction::I64LtU,
        Instruction::If(BlockType::Empty),
        Instruction::I64Const(EXHAUSTED),
        Instruction::GlobalSet(fuel),
        Instruction::Unreachable,
        Instruction::End,
        Instruction::GlobalGet(fuel),
        Instruction::I64Const(cost),
        Instruction::I64Sub,
        Instruction::GlobalSet(fuel),
    ] {
        instruction.encode(output);
    }
}

impl From<wasmparser::BinaryReaderError> for LoadError {
    fn from(error: wasmparser::BinaryReaderError) -> Self {
        Self(format!("invalid WASM module: {error}"))
    }
}
