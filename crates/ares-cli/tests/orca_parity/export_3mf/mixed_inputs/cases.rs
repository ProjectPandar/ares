use std::path::PathBuf;

use crate::runner::repo_root;

#[derive(Clone, Copy, Debug)]
pub(super) enum Key {
    Stl,
    Obj,
    Step,
    Drc,
    MultiAmf,
    Plain,
    Saved,
    Two,
    BigStl,
    BigObj,
}

#[derive(Clone, Copy, Debug)]
pub(super) enum Printer {
    Mk4,
    X1c,
}

#[derive(Clone, Copy, Debug)]
pub(super) struct Case {
    pub(super) printer: Printer,
    pub(super) files: &'static [Key],
    pub(super) slice: Option<&'static str>,
    pub(super) arrange: Option<&'static str>,
}

const MK4: Printer = Printer::Mk4;
const X1C: Printer = Printer::X1c;

pub(super) const CASES: &[Case] = &[
    Case {
        printer: MK4,
        files: &[Key::BigObj; 5],
        slice: Some("1"),
        arrange: None,
    },
    Case {
        printer: MK4,
        files: &[Key::BigObj; 5],
        slice: Some("2"),
        arrange: None,
    },
    Case {
        printer: MK4,
        files: &[
            Key::BigStl,
            Key::BigStl,
            Key::BigStl,
            Key::BigObj,
            Key::BigObj,
        ],
        slice: Some("1"),
        arrange: None,
    },
    Case {
        printer: MK4,
        files: &[
            Key::BigStl,
            Key::BigStl,
            Key::BigStl,
            Key::BigObj,
            Key::BigObj,
        ],
        slice: Some("2"),
        arrange: None,
    },
    Case {
        printer: MK4,
        files: &[
            Key::BigObj,
            Key::BigObj,
            Key::BigObj,
            Key::BigStl,
            Key::BigStl,
        ],
        slice: Some("1"),
        arrange: None,
    },
    Case {
        printer: MK4,
        files: &[
            Key::BigObj,
            Key::BigObj,
            Key::BigObj,
            Key::BigStl,
            Key::BigStl,
        ],
        slice: Some("2"),
        arrange: None,
    },
    Case {
        printer: MK4,
        files: &[
            Key::BigStl,
            Key::BigStl,
            Key::BigStl,
            Key::BigStl,
            Key::Plain,
            Key::BigStl,
        ],
        slice: Some("1"),
        arrange: None,
    },
    Case {
        printer: MK4,
        files: &[
            Key::BigStl,
            Key::BigStl,
            Key::BigStl,
            Key::BigStl,
            Key::Plain,
            Key::BigStl,
        ],
        slice: Some("2"),
        arrange: None,
    },
    Case {
        printer: MK4,
        files: &[
            Key::Saved,
            Key::BigStl,
            Key::BigStl,
            Key::BigStl,
            Key::BigStl,
            Key::BigStl,
        ],
        slice: Some("0"),
        arrange: None,
    },
    Case {
        printer: MK4,
        files: &[
            Key::Saved,
            Key::BigStl,
            Key::BigStl,
            Key::BigStl,
            Key::BigStl,
            Key::BigStl,
        ],
        slice: Some("1"),
        arrange: None,
    },
    Case {
        printer: MK4,
        files: &[Key::Two, Key::Stl],
        slice: Some("0"),
        arrange: None,
    },
    Case {
        printer: MK4,
        files: &[Key::Two, Key::Stl],
        slice: Some("1"),
        arrange: None,
    },
    Case {
        printer: MK4,
        files: &[Key::Two, Key::Stl],
        slice: Some("2"),
        arrange: None,
    },
    Case {
        printer: MK4,
        files: &[Key::Saved, Key::Plain],
        slice: Some("0"),
        arrange: None,
    },
    Case {
        printer: MK4,
        files: &[Key::Saved, Key::Plain],
        slice: None,
        arrange: Some("0"),
    },
    Case {
        printer: MK4,
        files: &[Key::Saved, Key::Plain],
        slice: Some("2"),
        arrange: Some("0"),
    },
    Case {
        printer: MK4,
        files: &[Key::Plain, Key::Plain],
        slice: Some("0"),
        arrange: None,
    },
    Case {
        printer: MK4,
        files: &[Key::Plain, Key::Plain],
        slice: Some("1"),
        arrange: None,
    },
    Case {
        printer: MK4,
        files: &[Key::Stl, Key::Plain],
        slice: Some("0"),
        arrange: None,
    },
    Case {
        printer: MK4,
        files: &[Key::MultiAmf, Key::Stl],
        slice: None,
        arrange: None,
    },
    Case {
        printer: MK4,
        files: &[Key::MultiAmf, Key::Stl],
        slice: Some("2"),
        arrange: None,
    },
    Case {
        printer: MK4,
        files: &[Key::MultiAmf, Key::Stl],
        slice: Some("3"),
        arrange: None,
    },
    Case {
        printer: MK4,
        files: &[Key::Saved, Key::Stl],
        slice: Some("0"),
        arrange: Some("0"),
    },
    Case {
        printer: MK4,
        files: &[Key::Saved, Key::Stl],
        slice: Some("1"),
        arrange: Some("0"),
    },
    Case {
        printer: MK4,
        files: &[Key::Saved, Key::Obj],
        slice: Some("0"),
        arrange: Some("0"),
    },
    Case {
        printer: MK4,
        files: &[Key::Saved, Key::Plain],
        slice: Some("0"),
        arrange: Some("0"),
    },
    Case {
        printer: MK4,
        files: &[Key::BigObj; 5],
        slice: Some("0"),
        arrange: Some("0"),
    },
    Case {
        printer: MK4,
        files: &[Key::BigObj; 5],
        slice: Some("1"),
        arrange: Some("0"),
    },
    Case {
        printer: MK4,
        files: &[Key::Step],
        slice: Some("0"),
        arrange: None,
    },
    Case {
        printer: MK4,
        files: &[Key::Stl, Key::Step],
        slice: Some("0"),
        arrange: None,
    },
    Case {
        printer: MK4,
        files: &[Key::Stl, Key::Step],
        slice: Some("2"),
        arrange: None,
    },
    Case {
        printer: MK4,
        files: &[Key::Stl, Key::Stl],
        slice: Some("0"),
        arrange: Some("1"),
    },
    Case {
        printer: MK4,
        files: &[Key::Stl, Key::Drc],
        slice: Some("0"),
        arrange: None,
    },
    Case {
        printer: X1C,
        files: &[Key::BigObj; 5],
        slice: Some("1"),
        arrange: None,
    },
    Case {
        printer: X1C,
        files: &[Key::BigObj; 5],
        slice: Some("2"),
        arrange: None,
    },
    Case {
        printer: X1C,
        files: &[
            Key::BigStl,
            Key::BigStl,
            Key::BigStl,
            Key::BigObj,
            Key::BigObj,
        ],
        slice: Some("1"),
        arrange: None,
    },
    Case {
        printer: X1C,
        files: &[
            Key::Saved,
            Key::BigStl,
            Key::BigStl,
            Key::BigStl,
            Key::BigStl,
            Key::BigStl,
        ],
        slice: Some("0"),
        arrange: None,
    },
    Case {
        printer: X1C,
        files: &[Key::Two, Key::Stl],
        slice: Some("1"),
        arrange: None,
    },
    Case {
        printer: X1C,
        files: &[Key::Two, Key::Stl],
        slice: Some("2"),
        arrange: None,
    },
    Case {
        printer: X1C,
        files: &[Key::Saved, Key::Plain],
        slice: Some("0"),
        arrange: None,
    },
    Case {
        printer: X1C,
        files: &[Key::Plain, Key::Plain],
        slice: Some("0"),
        arrange: None,
    },
    Case {
        printer: X1C,
        files: &[Key::MultiAmf, Key::Stl],
        slice: None,
        arrange: None,
    },
    Case {
        printer: X1C,
        files: &[Key::Saved, Key::Stl],
        slice: Some("0"),
        arrange: Some("0"),
    },
    Case {
        printer: X1C,
        files: &[Key::Stl, Key::Step],
        slice: Some("0"),
        arrange: None,
    },
];

pub(super) fn name(key: Key, index: usize) -> String {
    let (base, ext) = match key {
        Key::Stl => ("stl", ".stl"),
        Key::Obj => ("obj", ".obj"),
        Key::Step => ("step", ".step"),
        Key::Drc => ("drc", ".drc"),
        Key::MultiAmf => ("multiamf", ".amf"),
        Key::Plain => ("plain", ".3mf"),
        Key::Saved => ("saved", ".3mf"),
        Key::Two => ("two", ".3mf"),
        Key::BigStl => ("bigstl", ".stl"),
        Key::BigObj => ("bigobj", ".obj"),
    };
    format!("{base}{index}{ext}")
}

pub(super) fn fixture(key: Key) -> PathBuf {
    let root = repo_root().join("tests/parity");
    match key {
        Key::Stl => root.join("two-loaded-filament-arrange/cube10.stl"),
        Key::Obj => root.join("export-stl-direct/cube.obj"),
        Key::Step => root.join("export-stl-direct/cube.step"),
        Key::Drc => root.join("drc/cube_edgebreaker.drc"),
        Key::MultiAmf => root.join("export-stl-direct/multi.amf"),
        Key::Plain => root.join("convert-unit-inputs/plain.3mf"),
        Key::Saved => root.join("bbl-layer-object-labels/one-object.3mf"),
        Key::Two => root.join("custom-gcode-overview/two-plates.3mf"),
        Key::BigStl | Key::BigObj => unreachable!(),
    }
}
