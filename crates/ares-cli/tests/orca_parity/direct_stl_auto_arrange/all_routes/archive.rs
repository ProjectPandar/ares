use std::{fs, io::Write, path::Path};

use md5::{Digest, Md5};
use regex::{Match, Regex};
use zip::{ZipWriter, write::SimpleFileOptions};

pub(super) type Member = (String, Vec<u8>);

const MODEL: &str = "3D/3dmodel.model";
const LINEAR: &str = "1 0 0 0 1 0 0 0 1 ";

pub(super) fn translation(members: &[Member]) -> &str {
    transform(member(members, MODEL))
        .as_str()
        .strip_prefix(LINEAR)
        .expect("axis-aligned build transform")
}

pub(super) fn restore_input_pose(members: &[Member], path: &Path) {
    let settings = std::str::from_utf8(member(members, "Metadata/model_settings.config")).unwrap();
    assert_eq!(settings.matches("<model_instance>").count(), 1);
    let mut archive = ZipWriter::new(fs::File::create(path).unwrap());
    for (name, bytes) in members {
        archive
            .start_file(name, SimpleFileOptions::default())
            .unwrap();
        if name == MODEL {
            let pose = transform(bytes);
            archive.write_all(&bytes[..pose.start()]).unwrap();
            archive
                .write_all(format!("{LINEAR}0 0 0").as_bytes())
                .unwrap();
            archive.write_all(&bytes[pose.end()..]).unwrap();
        } else {
            archive.write_all(bytes).unwrap();
        }
    }
    archive.finish().unwrap();
}

pub(super) fn checked_gcode(members: &[Member]) -> &[u8] {
    let bytes = member(members, "Metadata/plate_1.gcode");
    assert!(!bytes.is_empty(), "empty embedded G-code");
    assert_eq!(
        member(members, "Metadata/plate_1.gcode.md5"),
        format!("{:X}", Md5::digest(bytes)).as_bytes(),
        "archived G-code checksum",
    );
    bytes
}

fn member<'a>(members: &'a [Member], name: &str) -> &'a [u8] {
    &members
        .iter()
        .find(|(path, _)| path == name)
        .unwrap_or_else(|| panic!("missing archive member {name}"))
        .1
}

fn transform(model: &[u8]) -> Match<'_> {
    let re = Regex::new(r#"<item\b[^>]*\btransform="([^"]+)""#).unwrap();
    let mut items = re.captures_iter(std::str::from_utf8(model).unwrap());
    let pose = items.next().expect("one build item").get(1).unwrap();
    assert!(items.next().is_none(), "expected exactly one build item");
    pose
}
