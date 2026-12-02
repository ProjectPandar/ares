use std::ops::Range;

use ares_core::plugin::PluginError;
use wasmtime::{Config, Engine, Global, Instance, Memory, Module, Store, TypedFunc, Val};

use crate::{ALLOC, FUEL, FUEL_EXPORT, LoadError, MEMORY, POST_PROCESS, execution, guest_trap};

type PostProcess = TypedFunc<(u32, u32, u32, u32), u64>;

pub(super) struct GuestModule(Module);

impl GuestModule {
    pub(super) fn compile(wasm: &[u8]) -> Result<Self, LoadError> {
        let engine = Engine::new(Config::new().max_wasm_stack(512 << 10))
            .map_err(|error| LoadError(format!("WASM engine setup failed: {error}")))?;
        Module::from_binary(&engine, wasm)
            .map(Self)
            .map_err(|error| LoadError(format!("WASM module compilation failed: {error}")))
    }

    pub(super) fn instantiate(&self) -> Result<GuestInstance, PluginError> {
        let mut store = Store::new(self.0.engine(), ());
        let instance = Instance::new(&mut store, &self.0, &[])
            .map_err(|_| execution("WASM plugin instantiation failed"))?;
        let memory = instance
            .get_memory(&mut store, MEMORY)
            .expect("validated memory export");
        let fuel = instance
            .get_global(&mut store, FUEL_EXPORT)
            .expect("injected fuel global");
        fuel.set(&mut store, Val::I64(FUEL))
            .expect("injected mutable i64 fuel global");
        let alloc = instance
            .get_typed_func(&mut store, ALLOC)
            .expect("validated allocator export");
        let process = instance
            .get_typed_func(&mut store, POST_PROCESS)
            .expect("validated post-processing export");
        Ok(GuestInstance {
            store,
            memory,
            fuel,
            alloc,
            process,
        })
    }
}

pub(super) struct GuestInstance {
    store: Store<()>,
    memory: Memory,
    fuel: Global,
    alloc: TypedFunc<u32, u32>,
    process: PostProcess,
}

impl GuestInstance {
    pub(super) fn alloc(&mut self, total: u32) -> Result<u32, PluginError> {
        self.alloc
            .call(&mut self.store, total)
            .map_err(|_| self.trap())
    }

    pub(super) fn process(&mut self, args: (u32, u32, u32, u32)) -> Result<u64, PluginError> {
        self.process
            .call(&mut self.store, args)
            .map_err(|_| self.trap())
    }

    pub(super) fn memory_size(&self) -> usize {
        self.memory.data_size(&self.store)
    }

    pub(super) fn write(&mut self, offset: usize, bytes: &[u8]) {
        self.memory.data_mut(&mut self.store)[offset..offset + bytes.len()].copy_from_slice(bytes);
    }

    pub(super) fn read(&self, range: Range<usize>) -> Vec<u8> {
        self.memory.data(&self.store)[range].to_vec()
    }

    fn trap(&mut self) -> PluginError {
        match self.fuel.get(&mut self.store) {
            Val::I64(status) => guest_trap(status),
            _ => unreachable!("injected i64 fuel global"),
        }
    }
}
