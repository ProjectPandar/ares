use std::{collections::BTreeMap, fs};

use crate::{cli_retained_input::normalize_generator, runner::OrcaRunner};

use super::support::{compare_case, save_mk4};

#[test]
fn export_3mf_before_after_slice_keeps_archive_and_embedded_gcode_matches_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let (_, saved) = save_mk4(&runner);
    for (name, args) in [
        (
            "before",
            vec![
                "--debug",
                "0",
                "--export-3mf",
                "out.3mf",
                "--slice",
                "1",
                "--outputdir",
                "out",
                "saved.3mf",
            ],
        ),
        (
            "after",
            vec![
                "--debug",
                "0",
                "--slice",
                "1",
                "--outputdir",
                "out",
                "--export-3mf",
                "out.3mf",
                "saved.3mf",
            ],
        ),
    ] {
        let root = compare_case(
            &runner,
            &format!("export-3mf-{name}"),
            &saved,
            &|_| {},
            (&args, 0),
        );
        let members = |path| -> BTreeMap<String, Vec<u8>> {
            let mut zip = zip::ZipArchive::new(fs::File::open(path).unwrap()).unwrap();
            (0..zip.len())
                .map(|index| {
                    let mut entry = zip.by_index(index).unwrap();
                    let name = entry.name().to_owned();
                    let mut data = Vec::new();
                    std::io::Read::read_to_end(&mut entry, &mut data).unwrap();
                    (name, data)
                })
                .collect()
        };
        let native = members(root.join("native/out/out.3mf"));
        let ares = members(root.join("ares/out/out.3mf"));
        assert_eq!(
            native.keys().collect::<Vec<_>>(),
            ares.keys().collect::<Vec<_>>(),
            "{name}"
        );
        let embedded = |members: &BTreeMap<String, Vec<u8>>, producer: &str| {
            normalize_generator(
                &String::from_utf8_lossy(&members["Metadata/plate_1.gcode"]),
                producer,
            )
        };
        assert_eq!(
            embedded(&native, "OrcaSlicer"),
            embedded(&ares, "Ares"),
            "{name}: embedded G-code"
        );
    }
}
