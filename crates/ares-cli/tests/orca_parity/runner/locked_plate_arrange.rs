#![cfg(target_os = "linux")]

#[path = "locked_plate_arrange/fixtures.rs"]
mod fixtures;

use fixtures::{Placement, ProjectSpec, build_project, run_matrix};

#[test]
fn locked_arrange_geometric_membership_matches_native() {
    let cases = vec![
        (
            "locked_p2_omitted",
            build_project(&ProjectSpec {
                placements: &[
                    Placement::on(1, 110.0, 110.0),
                    Placement::on(2, 269.5, 110.0).listed(None),
                ],
                locked_plates: &[2],
                plate_names: &[],
            }),
        ),
        (
            "locked_p4_gap_x",
            build_project(&ProjectSpec {
                placements: &[
                    Placement::on(1, 110.0, 110.0),
                    Placement::on(2, 375.2, 214.4),
                    Placement::on(3, 640.4, 214.4),
                    Placement::on(4, -5.6, -155.2),
                    Placement::on(5, 479.6, -155.2),
                    Placement::on(6, 524.8, -155.2).listed(None),
                ],
                locked_plates: &[4],
                plate_names: &[],
            }),
        ),
    ];
    let rows: &[(&str, &str, &[&str])] = &[
        (
            "locked_p2_omitted",
            "arrange_1_slice_0",
            &["--arrange", "1", "--slice", "0", "--outputdir", "out"],
        ),
        (
            "locked_p2_omitted",
            "arrange_1_export_3mf",
            &[
                "--arrange",
                "1",
                "--export-3mf",
                "o.3mf",
                "--outputdir",
                "out",
            ],
        ),
        (
            "locked_p4_gap_x",
            "arrange_1_slice_0",
            &["--arrange", "1", "--slice", "0", "--outputdir", "out"],
        ),
    ];
    let results = run_matrix("locked-arrange-geom-", cases, rows);
    if results.is_empty() {
        return;
    }
    assert_eq!(results[0].2.rc, Some(154));
    assert!(results[0].2.files.contains(&"out/plate_1.gcode".to_owned()));
    assert!(results[0].2.files.contains(&"out/plate_2.gcode".to_owned()));
    assert_eq!(results[2].2.rc, Some(0));
}

#[test]
fn locked_arrange_compaction_preserves_plate_metadata_matches_native() {
    let cases = vec![
        (
            "locked_p2_to_p5_stale",
            build_project(&ProjectSpec {
                placements: &[
                    Placement::on(1, 110.0, 110.0),
                    Placement::on(2, 375.2, 214.4).listed(Some(1)),
                    Placement::on(3, 640.4, 110.0),
                    Placement::on(4, -5.6, -155.2).listed(None),
                    Placement::on(5, 375.2, -260.9),
                ],
                locked_plates: &[2, 3, 4, 5],
                plate_names: &[],
            }),
        ),
        (
            "locked_p4_compacted",
            build_project(&ProjectSpec {
                placements: &[
                    Placement::on(1, 110.0, 110.0),
                    Placement::on(2, 374.0, 110.0),
                    Placement::on(3, 638.0, 110.0),
                    Placement::on(4, 110.0, -154.0),
                    Placement::on(5, 374.0, -260.0),
                ],
                locked_plates: &[4, 5],
                plate_names: &[(4, "KeepLock")],
            }),
        ),
    ];
    let rows: &[(&str, &str, &[&str])] = &[
        (
            "locked_p2_to_p5_stale",
            "arrange_1_export_3mf",
            &[
                "--arrange",
                "1",
                "--export-3mf",
                "o.3mf",
                "--outputdir",
                "out",
            ],
        ),
        (
            "locked_p4_compacted",
            "arrange_1_export_3mf",
            &[
                "--arrange",
                "1",
                "--export-3mf",
                "o.3mf",
                "--outputdir",
                "out",
            ],
        ),
    ];
    let results = run_matrix("locked-arrange-compact-", cases, rows);
    if results.is_empty() {
        return;
    }
    for (_, _, obs) in &results {
        assert_eq!(obs.rc, Some(0));
    }
}

#[test]
fn multi_plate_unprintable_retains_failing_plate_gcode_matches_native() {
    let cases = vec![(
        "p2_unprintable_border",
        build_project(&ProjectSpec {
            placements: &[
                Placement::on(1, 110.0, 110.0),
                Placement::on(2, 269.5, 110.0),
            ],
            locked_plates: &[1, 2],
            plate_names: &[],
        }),
    )];
    let rows: &[(&str, &str, &[&str])] = &[
        (
            "p2_unprintable_border",
            "slice_0_outputdir",
            &["--slice", "0", "--outputdir", "out"],
        ),
        (
            "p2_unprintable_border",
            "slice_0_no_outdir",
            &["--slice", "0"],
        ),
    ];
    let results = run_matrix("multi-plate-rc154-", cases, rows);
    if results.is_empty() {
        return;
    }
    assert_eq!(results[0].2.rc, Some(154));
    assert!(results[0].2.files.contains(&"out/plate_1.gcode".to_owned()));
    assert!(results[0].2.files.contains(&"out/plate_2.gcode".to_owned()));
    assert_eq!(results[1].2.rc, Some(154));
    assert!(results[1].2.files.iter().all(|f| !f.ends_with(".gcode")));
}
