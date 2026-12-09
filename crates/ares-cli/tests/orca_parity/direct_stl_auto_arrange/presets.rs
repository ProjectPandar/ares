use std::{ffi::OsString, fs, os::unix::fs::symlink, path::Path};

use serde_json::Value;

#[derive(Clone, Copy)]
pub(super) struct Presets {
    vendor: &'static str,
    machine: &'static str,
    process: &'static str,
    filament: &'static str,
}

pub(super) const KOBRA_02: Presets = Presets {
    vendor: "Anycubic",
    machine: "Anycubic Kobra 3 0.2 nozzle.json",
    process: "0.10mm Detail @Anycubic Kobra 3 0.2 nozzle.json",
    filament: "Anycubic/filament/Anycubic PLA @Anycubic Kobra 3 0.2 nozzle.json",
};
pub(super) const KOBRA_04: Presets = Presets {
    vendor: "Anycubic",
    machine: "Anycubic Kobra 3 0.4 nozzle.json",
    process: "0.16mm Optimal @Anycubic Kobra 3 0.4 nozzle.json",
    filament: "Anycubic/filament/Anycubic PLA @Anycubic Kobra 3 0.4 nozzle.json",
};
pub(super) const KOBRA_06: Presets = Presets {
    vendor: "Anycubic",
    machine: "Anycubic Kobra 3 0.6 nozzle.json",
    process: "0.30mm Standard @Anycubic Kobra 3 0.6 nozzle.json",
    filament: "Anycubic/filament/Anycubic PLA @Anycubic Kobra 3 0.6 nozzle.json",
};
pub(super) const KOBRA_08: Presets = Presets {
    vendor: "Anycubic",
    machine: "Anycubic Kobra 3 0.8 nozzle.json",
    process: "0.40mm Standard @Anycubic Kobra 3 0.8 nozzle.json",
    filament: "Anycubic/filament/Anycubic PLA @Anycubic Kobra 3 0.8 nozzle.json",
};
pub(super) const CONSTRUCT: Presets = Presets {
    vendor: "CONSTRUCT3D",
    machine: "Construct 1 0.4 nozzle.json",
    process: "0.14mm Quality @Construct 1.json",
    filament: "OrcaFilamentLibrary/filament/3D-Fuel/3D-Fuel PET CF @System.json",
};
pub(super) const SNAPMAKER: Presets = Presets {
    vendor: "Snapmaker",
    machine: "Snapmaker U1 (0.4 nozzle).json",
    process: "0.20 Standard @Snapmaker U1 (0.4 nozzle).json",
    filament: "Snapmaker/filament/Generic PETG @U1 0.4 nozzle.json",
};

impl Presets {
    pub(super) fn stock_args(self) -> [OsString; 4] {
        self.args(&crate::runner::repo_root().join("OrcaSlicer/resources/profiles"))
    }

    pub(super) fn stage(
        self,
        root: &Path,
        kind: &str,
        (key, value): (&str, Value),
    ) -> [OsString; 4] {
        let profiles = root.join("profiles");
        let source = crate::runner::repo_root().join("OrcaSlicer/resources/profiles");
        let filename = match kind {
            "machine" => self.machine,
            "process" => self.process,
            _ => panic!("no fixture override for {kind}"),
        };
        let vendor = profiles.join(self.vendor);
        fs::create_dir_all(vendor.join(kind)).unwrap();
        // Keep both manifests so the edited preset still resolves its stock inheritance.
        for name in [
            format!("{}.json", self.vendor),
            "OrcaFilamentLibrary.json".into(),
            "OrcaFilamentLibrary".into(),
        ] {
            symlink(source.join(&name), profiles.join(&name)).unwrap();
        }
        let source = source.join(self.vendor);
        for entry in fs::read_dir(&source).unwrap() {
            let entry = entry.unwrap();
            if entry.file_name() != kind {
                symlink(entry.path(), vendor.join(entry.file_name())).unwrap();
            }
        }
        for entry in fs::read_dir(source.join(kind)).unwrap() {
            let entry = entry.unwrap();
            let target = vendor.join(kind).join(entry.file_name());
            if entry.file_name() == filename {
                let mut fields: Value =
                    serde_json::from_slice(&fs::read(entry.path()).unwrap()).unwrap();
                fields[key] = value.clone();
                fs::write(target, serde_json::to_vec_pretty(&fields).unwrap()).unwrap();
            } else {
                symlink(entry.path(), target).unwrap();
            }
        }
        self.args(&profiles)
    }

    fn args(self, profiles: &Path) -> [OsString; 4] {
        let vendor = profiles.join(self.vendor);
        let machine = vendor.join("machine").join(self.machine);
        let process = vendor.join("process").join(self.process);
        [
            "--load-settings".into(),
            format!("{};{}", machine.display(), process.display()).into(),
            "--load-filaments".into(),
            profiles.join(self.filament).into_os_string(),
        ]
    }
}
