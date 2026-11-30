use super::{compare, fixtures::*};
use serde_json::{Value, json};

#[test]
fn overwrite_shrinks_palette_and_resets_both_support_selectors() {
    let mut first = tray(2, "pla", "PLA", "#112233");
    first.1["filament_multi_colour"] = json!(["#112233", "#445566"]);
    let mut second = tray(12, "petg", "PETG", "#222222");
    second.1["filament_multi_colour"] = json!(["#ABCDEF"]);
    compare(
        "overwrite-shrink",
        &catalog(),
        &request(
            SINGLE,
            state(&[USER, USER, ABS], 1),
            vec![second, first],
            overwrite(),
        ),
    );
}

#[test]
fn placeholder_merge_preserves_existing_slots_and_fills_new_empty_positions() {
    let mut before = state(&[USER, PETG], 1);
    before["support_filament"] = json!(4);
    before["support_interface_filament"] = json!(5);
    compare(
        "placeholder-merge",
        &catalog(),
        &request(
            SINGLE,
            before,
            vec![
                empty(0, true),
                tray(1, "abs", "ABS", "#112233"),
                empty(2, true),
                empty(3, true),
            ],
            overwrite(),
        ),
    );
    compare(
        "all-placeholders",
        &catalog(),
        &request(
            SINGLE,
            state(&[USER], 1),
            vec![empty(1, true), empty(2, true)],
            overwrite(),
        ),
    );
    compare(
        "all-empty",
        &catalog(),
        &request(
            SINGLE,
            state(&[USER], 1),
            vec![empty(1, false), empty(2, false)],
            overwrite(),
        ),
    );
}

#[test]
fn mapped_prunes_empty_references_and_returns_hints_without_merging_slots() {
    let mut external = tray(65_790, "petg", "PETG", "#001122");
    external.1["ams_id"] = json!("254");
    let mut alias = tray(65_540, "abs", "ABS", "#334455");
    alias.1["ams_id"] = json!("4");
    let trays = vec![
        external,
        empty(12, false),
        alias,
        tray(4, "pla", "PLA", "#010203"),
        tray(255, "abs", "ABS", "#0000AA"),
    ];
    let map = json!({"-1": reference(4), "0": reference(4), "1": reference(4),
        "2": reference(12), "15": reference(99)});
    for (label, append) in [("mapped-no-append", false), ("mapped-append", true)] {
        compare(
            label,
            &catalog(),
            &request(
                DUAL,
                state(&[USER, PETG, PLA], 2),
                trays.clone(),
                mapped(map.clone(), append),
            ),
        );
    }
}

#[test]
fn colour_only_uses_index_fallback_only_without_an_applied_mapping() {
    let mut second = tray(12, "petg", "PETG", "#222222");
    second.1["filament_multi_colour"] = json!(["#222222", "#777777"]);
    let trays = vec![
        second,
        tray(2, "pla", "PLA", ""),
        tray(100, "abs", "ABS", "#AAAABB"),
    ];
    for (label, map) in [
        ("colour-mapped", json!({"0":reference(12),"2":reference(2)})),
        ("colour-stale", json!({"0":reference(99),"1":reference(2)})),
        ("colour-direct", Value::Null),
    ] {
        compare(
            label,
            &catalog(),
            &request(
                DUAL,
                state(&[PLA, PETG, ABS], 2),
                trays.clone(),
                colour_only(map),
            ),
        );
    }
}

#[test]
fn append_limit_neither_truncates_existing_slots_nor_caps_overwrite() {
    let trays: Vec<_> = (0..20)
        .rev()
        .map(|key| tray(key, "pla", "PLA", &format!("#{:06X}", key + 32)))
        .collect();
    let map = json!({"0": reference(10)});
    for (label, count) in [
        ("append-to-cap", 2),
        ("append-at-cap", 16),
        ("append-over-cap", 18),
    ] {
        compare(
            label,
            &catalog(),
            &request(
                SINGLE,
                state(&vec![PLA; count], 1),
                trays.clone(),
                mapped(map.clone(), true),
            ),
        );
    }
    compare(
        "overwrite-over-cap",
        &catalog(),
        &request(SINGLE, state(&[PLA], 1), trays, overwrite()),
    );
}

#[test]
fn append_deduplicates_a_retained_user_preset_by_id_and_primary_colour() {
    let trays = vec![
        tray(0, "pla", "PLA", "#000000"),
        tray(1, "pla", "PLA", "#000001"),
        tray(2, "petg", "PETG", "#000000"),
    ];
    compare(
        "append-dedup-user",
        &catalog(),
        &request(SINGLE, state(&[USER], 1), trays, mapped(json!({}), true)),
    );
}
