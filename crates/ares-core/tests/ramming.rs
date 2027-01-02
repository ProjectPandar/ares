//! Texts the original's window stores (`WipeTowerDialog.cpp:222-235`).

use ares_core::{Ramming, RammingEdit};

const SPEEDS: &str = "120 100 6.6 6.8 7.2 7.6 7.9 8.2 8.7 9.4 9.9 10.0|";
const POINTS: &str = " 0.05 6.6 0.45 6.8 0.95 7.8 1.45 8.3 1.95 9.7 2.45 10 2.95 7.6 3.45 7.6 3.95 7.6 4.45 7.6 4.95 7.6";
/// The third point pulled up by 106 pixels.
const LIFTED: f64 = 7.8 + 106.0 / 310.0 * 60.0;

fn drag(constant: bool) -> RammingEdit {
    RammingEdit::Drag {
        point: 2,
        speed: LIFTED,
        constant,
    }
}

#[test]
fn stores_the_texts_of_the_original_window() {
    let cases: [(Option<RammingEdit>, &str, Option<i32>); 7] = [
        (
            None,
            "120 100 6.67742 6.87097 7.16129 7.64516 7.93548 8.12903 8.70968 9.48387 9.96774 10.0645| 0.05 6.6 0.45 6.8 0.95 7.8 1.45 8.3 1.95 9.7 2.45 10 2.95 7.6 3.45 7.6 3.95 7.6 4.45 7.6 4.95 7.6",
            None,
        ),
        (
            Some(drag(false)),
            "120 100 6 6.87097 14.7097 24.6774 23.7097 13.4516 7.16129 8.22581 10.1613 10.2581| 0.05 6.6 0.45 6.8 0.95 28.3161 1.45 8.3 1.95 9.7 2.45 10 2.95 7.6 3.45 7.6 3.95 7.6 4.45 7.6 4.95 7.6",
            Some(31),
        ),
        (
            Some(drag(true)),
            "120 100 28.2581 28.2581 28.2581 28.2581 28.2581 28.2581 28.2581 28.2581 28.2581 28.2581| 0.05 28.3161 0.45 28.3161 0.95 28.3161 1.45 28.3161 1.95 28.3161 2.45 28.3161 2.95 28.3161 3.45 28.3161 3.95 28.3161 4.45 28.3161 4.95 28.3161",
            Some(70),
        ),
        (
            Some(RammingEdit::Time { milliseconds: 2000 }),
            "120 100 6.67742 6.87097 7.25806 7.74194 7.93548 8.12903 8.80645 9.48387| 0.05 6.6 0.45 6.8 0.95 7.8 1.45 8.3 1.95 9.7 2.45 10 2.95 7.6 3.45 7.6 3.95 7.6 4.45 7.6 4.95 7.6",
            None,
        ),
        (
            Some(RammingEdit::Time { milliseconds: 3000 }),
            "120 100 6.67742 6.87097 7.16129 7.64516 7.93548 8.12903 8.6129 9.3871 10.0645 10.1613 9.3871 8.22581| 0.05 6.6 0.45 6.8 0.95 7.8 1.45 8.3 1.95 9.7 2.45 10 2.95 7.6 3.45 7.6 3.95 7.6 4.45 7.6 4.95 7.6",
            None,
        ),
        (
            Some(RammingEdit::Width { percent: 121.0 }),
            "121 100 6.67742 6.87097 7.16129 7.64516 7.93548 8.12903 8.70968 9.48387 9.96774 10.0645| 0.05 6.6 0.45 6.8 0.95 7.8 1.45 8.3 1.95 9.7 2.45 10 2.95 7.6 3.45 7.6 3.95 7.6 4.45 7.6 4.95 7.6",
            None,
        ),
        (
            Some(RammingEdit::Time { milliseconds: 0 }),
            "120 100| 0.05 6.6 0.45 6.8 0.95 7.8 1.45 8.3 1.95 9.7 2.45 10 2.95 7.6 3.45 7.6 3.95 7.6 4.45 7.6 4.95 7.6",
            Some(0),
        ),
    ];
    for (edit, text, volume) in cases {
        let mut ramming = Ramming::parse(&format!("{SPEEDS}{POINTS}"));
        if let Some(edit) = edit {
            ramming.edit(edit);
        }
        assert_eq!(ramming.text(), text, "{edit:?}");
        if let Some(volume) = volume {
            assert_eq!(ramming.volume() as i32, volume, "{edit:?}");
        }
    }
}

/// A line whose pixels depend on the original's mix of `float` and `double` (`RammingChart.cpp:281-293`);
/// reference: these functions of the original compiled alone (`tools/chain-probe/ramming-chart.cpp`).
#[test]
fn rounds_the_line_like_the_original() {
    let points = [
        (0.05, 11.365817807122935),
        (0.45, 57.0099623607678),
        (0.95, 8.730453789623676),
        (1.45, 2.9057072367140258),
        (1.95, 17.747643664419122),
        (2.45, 55.295930459877916),
        (2.95, 27.629576638045826),
        (3.45, 44.57395215559744),
        (3.95, 43.70396056227089),
        (4.45, 13.947853695162797),
        (4.95, 1.835913206464399),
    ];
    let ramming = Ramming {
        width: 163.0,
        spacing: 164.0,
        samples: 20,
        points: points.to_vec(),
    };
    assert_eq!(
        ramming.text(),
        "163 164 21.2903 44.8064 47.6129 21.2903 2.90323 1.83871 5.51613 13.0645 30 48.3871 49.5484 35.8064 29.4194 37.2581 46.4516 47.2258 38.5161 24.2903 11.3226 3.96774| 0.05 11.3658 0.45 57.01 0.95 8.73045 1.45 2.90571 1.95 17.7476 2.45 55.2959 2.95 27.6296 3.45 44.574 3.95 43.704 4.45 13.9479 4.95 1.83591"
    );
}
