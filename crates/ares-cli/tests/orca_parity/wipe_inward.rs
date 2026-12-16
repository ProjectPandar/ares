//! Public Native premises for beta `WipePathHelpers` and `GCode.cpp:8729-8801`.

use ares_core::GenerationMetadata;
use std::{fs, process::Command};

use crate::{
    OrcaRunner,
    golden::compare_ordered_bytes_generator_only,
    runner::{native_api_cli::NativeCase, native_stream_case},
};

#[path = "wipe_inward/original_targets.rs"]
mod original_targets;

#[derive(Clone)]
struct Wipe {
    role: String,
    wall: Vec<(f64, f64)>,
    moves: Vec<(f64, f64)>,
    inner_before: bool,
    negative_e: bool,
}

impl Wipe {
    fn closed_outer(&self) -> bool {
        self.role == "Outer wall"
            && self.wall.len() >= 4
            && self.wall.first() == self.wall.last()
            && !self.moves.is_empty()
    }

    fn interior_move(&self) -> bool {
        let (min, max) = self.bounds();
        self.moves
            .iter()
            .any(|&(x, y)| x > min.0 && x < max.0 && y > min.1 && y < max.1)
    }

    fn ordinary_boundary_path(&self) -> bool {
        let (min, max) = self.bounds();
        self.moves.iter().all(|&(x, y)| {
            ((x == min.0 || x == max.0) && y >= min.1 && y <= max.1)
                || ((y == min.1 || y == max.1) && x >= min.0 && x <= max.0)
        })
    }

    fn bounds(&self) -> ((f64, f64), (f64, f64)) {
        self.wall.iter().fold(
            (
                (f64::INFINITY, f64::INFINITY),
                (f64::NEG_INFINITY, f64::NEG_INFINITY),
            ),
            |(min, max), &(x, y)| ((min.0.min(x), min.1.min(y)), (max.0.max(x), max.1.max(y))),
        )
    }
}

fn word(line: &str, prefix: char) -> Option<f64> {
    line.split_whitespace()
        .find_map(|word| word.strip_prefix(prefix))
        .map(|value| value.parse().unwrap())
}

#[derive(Default)]
struct Observer<'a> {
    result: Vec<Wipe>,
    active: Option<Wipe>,
    position: (f64, f64),
    role: &'a str,
    wall_role: &'a str,
    wall: Vec<(f64, f64)>,
    inner_seen: bool,
    inner_before: bool,
    contiguous: bool,
}

impl<'a> Observer<'a> {
    fn push(&mut self, line: &'a str) {
        if let Some(value) = line.strip_prefix(";TYPE:") {
            self.role = value;
        }
        if line == ";LAYER_CHANGE" {
            self.inner_seen = false;
        }
        match line {
            ";WIPE_START" => {
                self.active = Some(Wipe {
                    role: self.wall_role.to_owned(),
                    wall: self.wall.clone(),
                    moves: Vec::new(),
                    inner_before: self.inner_before,
                    negative_e: false,
                })
            }
            ";WIPE_END" => {
                self.result.push(self.active.take().unwrap());
                self.contiguous = false;
            }
            _ => {}
        }
        let code = line.split(';').next().unwrap();
        if matches!(code.split_whitespace().next(), Some("G0" | "G1")) {
            self.motion(code);
        }
    }

    fn motion(&mut self, code: &str) {
        let before = self.position;
        let x = word(code, 'X');
        let y = word(code, 'Y');
        let e = word(code, 'E').unwrap_or(0.0);
        self.position = (x.unwrap_or(self.position.0), y.unwrap_or(self.position.1));
        let moved = x.is_some() || y.is_some();
        if let Some(wipe) = &mut self.active {
            if moved {
                wipe.negative_e |= e < 0.0;
                wipe.moves.push(self.position);
            }
        } else if moved && e > 0.0 {
            if !self.contiguous || self.wall_role != self.role {
                self.wall = vec![before];
                self.inner_before = self.inner_seen;
            }
            self.inner_seen |= self.role == "Inner wall";
            self.wall.push(self.position);
            self.wall_role = self.role;
            self.contiguous = true;
        } else if moved {
            self.contiguous = false;
        }
    }
}

fn observe(native: &str) -> Vec<Wipe> {
    let mut observer = Observer::default();
    for line in native.lines() {
        observer.push(line);
    }
    observer.result
}

enum Premise {
    AcceptedOffset,
    Disabled,
    NoEarlierAnchor,
}

fn check(case: (&str, &[u8], &str), premise: Premise) {
    let (label, bytes, hash) = case;
    native_stream_case::check(
        (
            "wipe-inward",
            &[
                "PrintConfig.cpp:6670-6698;WipePathHelpers.cpp:21-884",
                "GCode.cpp:668-756,8494,8729-8801,8847-8854,8903-8929",
            ],
        ),
        label,
        bytes,
        hash,
        (false, |reference, _| {
            let native = &reference.native;
            assert!(native.contains("; wall_generator = classic\n"));
            assert!(native.contains("; use_relative_e_distances = 1\n"));
            assert!(native.contains("; wipe_on_loops = 0\n"));
            assert!(native.contains(if matches!(premise, Premise::Disabled) {
                "; wipe_inward = 0\n"
            } else {
                "; wipe_inward = 1\n"
            }));
            let wipes = observe(native);
            let inward =
                |wipe: &Wipe| wipe.closed_outer() && wipe.inner_before && wipe.interior_move();
            match premise {
                Premise::AcceptedOffset => {
                    assert!(wipes.iter().any(|wipe| inward(wipe) && wipe.negative_e));
                }
                Premise::Disabled | Premise::NoEarlierAnchor => {
                    assert!(!wipes.iter().any(inward));
                    assert!(wipes.iter().any(|wipe| wipe.closed_outer()
                        && wipe.negative_e
                        && wipe.ordinary_boundary_path()));
                    if matches!(premise, Premise::NoEarlierAnchor) {
                        assert!(!native.contains(";TYPE:Inner wall\n"));
                        assert!(
                            !wipes
                                .iter()
                                .any(|wipe| wipe.closed_outer() && wipe.interior_move())
                        );
                    }
                }
            }
        }),
    );
}

fn compare_mk4(label: &str, options: &[&str]) {
    let runner = OrcaRunner::from_env()
        .unwrap()
        .expect("Native slicing oracle");
    let project = include_bytes!("../../../../tests/parity/adaptive-cubic-bodies/mk4-stock.3mf");
    let case = NativeCase::slice_live_with_args(&runner, project, label, options);
    assert!(case.native.contains("; wipe_inward = 1\n"));
    assert!(
        observe(&case.native)
            .iter()
            .any(|wipe| wipe.role == "Outer wall" && wipe.negative_e)
    );

    let output = case.root.join("ares");
    fs::create_dir(&output).unwrap();
    let cli = Command::new(env!("CARGO_BIN_EXE_ares"))
        .args(options.iter().copied())
        .args(["--slice", "0", "--outputdir"])
        .arg(&output)
        .arg(case.root.join("input.3mf"))
        .output()
        .unwrap();
    fs::write(case.root.join("ares.cli.stderr"), &cli.stderr).unwrap();
    assert!(cli.status.success(), "{label} {:?}: {cli:?}", case.root);
    compare_ordered_bytes_generator_only(
        case.native.as_bytes(),
        &fs::read(output.join("plate_1.gcode")).unwrap(),
    )
    .unwrap_or_else(|error| panic!("{label} {:?}: {error}", case.root));
}

#[test]
fn inward_wipe_follows_the_outgoing_wall_at_an_inner_endpoint() {
    compare_mk4("inward-at-endpoint-", &["--wipe-inward=1"]);
}

#[test]
fn short_inward_wipe_uses_local_support_across_the_seam_gap() {
    compare_mk4(
        "inward-short-offset-",
        &["--wipe-inward=1", "--wipe-inward-distance=0.1"],
    );
}

#[test]
fn closed_seam_wipe_uses_the_nearest_inner_wall() {
    compare_mk4("inward-closed-", &["--wipe-inward=1", "--seam-gap=0"]);
}

#[test]
fn outer_first_wipe_uses_an_inner_wall_printed_later() {
    compare_mk4(
        "inward-outer-first-",
        &["--wipe-inward=1", "--wall-sequence=outer wall/inner wall"],
    );
}

#[test]
fn sandwich_wipe_limits_a_literal_offset_to_half_the_outer_width() {
    compare_mk4(
        "inward-sandwich-literal-",
        &[
            "--wipe-inward=1",
            "--wall-sequence=inner-outer-inner wall",
            "--wipe-inward-distance=1",
        ],
    );
}

#[test]
fn classic_sandwich_wipe_limits_a_percentage_to_half_the_outer_width() {
    compare_mk4(
        "inward-classic-sandwich-",
        &[
            "--wipe-inward=1",
            "--wall-generator=classic",
            "--wall-sequence=inner-outer-inner wall",
            "--wipe-inward-distance=80%",
        ],
    );
}

#[test]
fn inner_first_wipe_can_exceed_half_the_outer_width() {
    compare_mk4(
        "inward-inner-first-",
        &["--wipe-inward=1", "--wipe-inward-distance=80%"],
    );
}

#[test]
fn enabled_inner_outer_offset_matches_native_complete_output() {
    check(
        (
            "enabled-inner-outer",
            include_bytes!("../../../../tests/parity/wipe-inward/enabled-inner-outer.3mf"),
            "e160622e1c76a54796dee510a8970e65d28c145960b20315f0a32ec88db432bf",
        ),
        Premise::AcceptedOffset,
    );
}

#[test]
fn larger_offset_moves_inward_wipe_farther_from_the_outer_wall() {
    let runner = OrcaRunner::from_env()
        .unwrap()
        .expect("Native slicing oracle");
    let control = NativeCase::slice_live(
        &runner,
        include_bytes!("../../../../tests/parity/wipe-inward/enabled-inner-outer.3mf"),
        "inward-wipe-default-distance-",
    );
    let larger = NativeCase::slice_live(
        &runner,
        include_bytes!("../../../../tests/parity/wipe-inward/larger-offset.3mf"),
        "inward-wipe-larger-distance-",
    );
    let inset = |native: &str| {
        let wipes = observe(native);
        let wipe = wipes
            .iter()
            .find(|wipe| {
                wipe.closed_outer() && wipe.inner_before && wipe.interior_move() && wipe.negative_e
            })
            .expect("outer wall with an inward retraction path");
        let (min, max) = wipe.bounds();
        wipe.moves
            .iter()
            .map(|&(x, y)| (x - min.0).min(max.0 - x).min(y - min.1).min(max.1 - y))
            .fold(0.0, f64::max)
    };
    assert!(inset(&larger.native) > inset(&control.native));
    let metadata = GenerationMetadata::deterministic(2026, 8, 27, 0, 0, 0);
    control.compare(metadata);
    larger.compare(metadata);
}

#[test]
fn disabled_wipe_inward_matches_native_complete_output() {
    check(
        (
            "disabled-control",
            include_bytes!("../../../../tests/parity/wipe-inward/disabled-control.3mf"),
            "2c904340328ca20f97e29d046a0b211730db12f1683238ca093842da49b95ed1",
        ),
        Premise::Disabled,
    );
}

#[test]
fn single_wall_keeps_ordinary_stored_wipe_path() {
    check(
        (
            "single-wall-no-anchor",
            include_bytes!("../../../../tests/parity/wipe-inward/single-wall-no-anchor.3mf"),
            "b11d24c6414ddefd57e6a31452dd1d5e197f3864cdb5ad57e18a017c2a1b2a12",
        ),
        Premise::NoEarlierAnchor,
    );
}
