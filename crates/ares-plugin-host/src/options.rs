use std::io::{self, Write};

use ares_core::plugin::{
    PluginError, PluginOption, PluginOptionScope, PluginOptionValue, PluginOptions,
};
use serde::ser::{Serialize, SerializeMap, Serializer};

use crate::execution;

const MAX_OPTION_BYTES: usize = 64 << 10;
pub(super) const SCOPES: [(PluginOptionScope, &str); 3] = [
    (PluginOptionScope::Filament, "filament"),
    (PluginOptionScope::Print, "print"),
    (PluginOptionScope::Printer, "printer"),
];

pub(super) struct OptionKeys([Vec<String>; SCOPES.len()]);

impl OptionKeys {
    pub(super) fn from_declarations(declarations: &[PluginOption]) -> Self {
        Self(SCOPES.map(|(scope, _)| {
            let mut keys: Vec<_> = declarations
                .iter()
                .filter(|option| option.scope == scope)
                .map(|option| option.key.clone())
                .collect();
            keys.sort_unstable();
            keys
        }))
    }

    pub(super) fn encode(&self, options: &PluginOptions) -> Result<Vec<u8>, PluginError> {
        let write = || {
            let mut output = CappedOptions(Vec::new());
            let mut serializer = serde_json::Serializer::new(&mut output);
            let mut map = serializer.serialize_map(Some(SCOPES.len()))?;
            for ((scope, name), keys) in SCOPES.into_iter().zip(&self.0) {
                map.serialize_entry(
                    name,
                    &ScopedOptions {
                        scope,
                        keys,
                        options,
                    },
                )?;
            }
            map.end()?;
            Ok::<_, serde_json::Error>(output.0)
        };
        write().map_err(|error| {
            if error.io_error_kind() == Some(io::ErrorKind::FileTooLarge) {
                execution("WASM plugin options exceed the size limit")
            } else {
                execution("WASM plugin could not encode resolved options")
            }
        })
    }
}

struct ScopedOptions<'a> {
    scope: PluginOptionScope,
    keys: &'a [String],
    options: &'a PluginOptions,
}

impl Serialize for ScopedOptions<'_> {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let mut map = serializer.serialize_map(Some(self.keys.len()))?;
        for key in self.keys {
            match self.options.get(self.scope, key) {
                Some(PluginOptionValue::Boolean(value)) => map.serialize_entry(key, value)?,
                Some(PluginOptionValue::Integer(value)) => {
                    map.serialize_entry(key, &value.to_string())?
                }
                Some(PluginOptionValue::Number(value)) => map.serialize_entry(key, value)?,
                Some(PluginOptionValue::Text(value)) => map.serialize_entry(key, value)?,
                _ => {
                    return Err(serde::ser::Error::custom(
                        "missing or unsupported option value",
                    ));
                }
            }
        }
        map.end()
    }
}

struct CappedOptions(Vec<u8>);

impl Write for CappedOptions {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        if bytes.len() > MAX_OPTION_BYTES - self.0.len() {
            return Err(io::ErrorKind::FileTooLarge.into());
        }
        self.0.write(bytes)
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}
