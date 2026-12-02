use wasm_encoder::{
    BlockType, CodeSection, ConstExpr, Encode, ExportKind, GlobalType, Instruction, MemorySection,
    MemoryType, Module, RawSection, SectionId, ValType,
};
use wasmparser::{BinaryReader, CodeSectionReader, Operator, Parser, Payload, Validator};

use crate::{LoadError, admission};

pub(super) const FUEL_EXPORT: &str = "__ares_fuel";
pub(super) const EXHAUSTED: i64 = -1;
pub(super) const DEPTH_EXHAUSTED: i64 = -2;
const NESTED_CALL_LIMIT: i32 = 31;
const MAX_MEMORY_PAGES: u64 = 1_024;
const MEMORY_OPERATION_COST: i64 = 65_536;

pub(super) fn instrument(wasm: &[u8]) -> Result<Vec<u8>, LoadError> {
    admission::validate(wasm)?;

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
                );
            }
            Payload::ExportSection(reader) => {
                let count = reader.count();
                let start = reader.original_position() as usize;
                reject_reserved_export(reader)?;
                let index = *fuel_index.get_or_insert_with(|| {
                    append_meter_globals(&mut module, 0, &[]);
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
                let mut code = CodeSection::new();
                let mut output = Vec::new();
                for function in CodeSectionReader::new(BinaryReader::new(section, range.start))? {
                    let function = function?;
                    let mut ops = function.get_operators_reader()?;
                    output.clear();
                    output.extend_from_slice(
                        &wasm[function.range().start as usize..ops.original_position() as usize],
                    );
                    meter_body(&mut output, &mut ops, wasm, index)?;
                    code.raw(&output);
                }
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
    Validator::new_with_features(admission::FEATURES).validate_all(&bytes)?;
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

fn append_meter_globals(module: &mut Module, count: u32, globals: &[u8]) {
    let mut data = Vec::new();
    (count + 2).encode(&mut data);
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
    ConstExpr::i32_const(NESTED_CALL_LIMIT).encode(&mut data);
    module.section(&RawSection {
        id: SectionId::Global.into(),
        data: &data,
    });
}

fn meter_body(
    output: &mut Vec<u8>,
    ops: &mut wasmparser::OperatorsReader<'_>,
    wasm: &[u8],
    fuel: u32,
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
            Operator::Call { .. } => {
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
            _ => {
                cost += 1;
                continue;
            }
        }
        cost = 0;
        start = end;
    }
    Ok(())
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
