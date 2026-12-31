use super::super::cases::{Case, CaseCall, Sequence};
use super::super::tokens::Rng;
use super::random::random_value_facts;

pub fn sequence_cases(count: usize) -> Vec<Sequence> {
    let mut rng = Rng::new(0x6655_2026_1229);
    let answer_words = ["ok", "yes", "no", "cancel"];
    let edit_keys = [
        "layer_height",
        "enable_support",
        "detect_overhang_wall",
        "support_filament",
        "support_interface_filament",
        "enable_mixed_color_sublayer",
        "spiral_mode",
        "enable_prime_tower",
        "enable_wrapping_detection",
        "precise_z_height",
        "timelapse_type",
        "wipe_tower_no_sparse_layers",
        "print_sequence",
        "sparse_infill_rotate_template",
        "make_overhang_printable",
        "alternate_extra_wall",
    ];
    let mut sequences = Vec::with_capacity(count);
    for index in 0..count {
        let facts = random_value_facts(&mut rng, index);
        let step_count = 3 + (rng.next() % 4) as usize;
        let mut steps = Vec::with_capacity(step_count);
        for step in 0..step_count {
            let key = edit_keys[(rng.next() % edit_keys.len() as u64) as usize];
            let value = match key {
                "layer_height" => ["0", "0.01", "0.1", "0.2", "1"][(rng.next() % 5) as usize],
                "support_filament" | "support_interface_filament" => {
                    ["0", "1", "2", "3"][(rng.next() % 4) as usize]
                }
                "sparse_infill_rotate_template" => ["", "45", "30,60"][(rng.next() % 3) as usize],
                "timelapse_type" => ["0", "1"][(rng.next() % 2) as usize],
                "print_sequence" => ["by layer", "by object"][(rng.next() % 2) as usize],
                _ => ["0", "1"][(rng.next() % 2) as usize],
            };
            let answer_count = (rng.next() % 4) as usize;
            let answers = (0..answer_count)
                .map(|_| answer_words[(rng.next() % 4) as usize])
                .collect::<Vec<_>>();
            let checkboxes = (0..answer_count).map(|_| rng.next() & 1 == 0).collect();
            steps.push(Case {
                label: format!("sequence {index} step {step}"),
                config: Default::default(),
                facts: facts.clone(),
                call: CaseCall::Change {
                    opt_key: key,
                    value,
                    answers,
                    checkboxes,
                },
            });
        }
        sequences.push(Sequence {
            label: format!("sequence {index}"),
            steps,
        });
    }
    // A deterministic latch sequence: support turns detect_overhang_wall on once, then the user
    // turns it off; mixed sublayer warns once per enabling and resets when it is turned off.
    let mut latch_facts = random_value_facts(&mut rng, 0);
    latch_facts.has_variable_layer = true;
    latch_facts.no_warn_mixed_sublayer_variable_layer = false;
    let latch_values = [
        ("detect_overhang_wall", "0"),
        ("enable_support", "1"),
        ("detect_overhang_wall", "0"),
        ("enable_support", "0"),
        ("enable_support", "1"),
        ("enable_mixed_color_sublayer", "1"),
        ("enable_mixed_color_sublayer", "1"),
        ("enable_mixed_color_sublayer", "0"),
        ("enable_mixed_color_sublayer", "1"),
    ];
    sequences.push(Sequence {
        label: "latch sequence".to_owned(),
        steps: latch_values
            .into_iter()
            .enumerate()
            .map(|(step, (opt_key, value))| Case {
                label: format!("latch step {step}"),
                config: Default::default(),
                facts: latch_facts.clone(),
                call: CaseCall::Change {
                    opt_key,
                    value,
                    answers: vec!["ok", "ok", "ok"],
                    checkboxes: vec![false, false, false],
                },
            })
            .collect(),
    });
    sequences
}
