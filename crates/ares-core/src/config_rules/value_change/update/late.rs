use crate::config_rules::value_change::session::{
    AppConfigWrite, DialogAnswer, DialogButtons, DialogSpec, Pair, PairFactory, Session,
};

fn ok_dialog(session: &mut Session<'_>, text: impl Into<String>, pairs: Vec<Pair>) {
    session.ask(
        DialogSpec {
            text: text.into(),
            title: "",
            buttons: DialogButtons::Ok,
            ok_label: None,
            yes_label: None,
            no_label: None,
            dsa: false,
            apply_guard: true,
        },
        vec![(DialogAnswer::Ok, pairs)],
        Some(DialogAnswer::Ok),
    );
}

fn is_tree(session: &Session<'_>) -> bool {
    session.enum_is("support_type", "tree(auto)") || session.enum_is("support_type", "tree(manual)")
}

fn reset_invalid_filament(session: &mut Session<'_>, key: &'static str, allow_mixed: bool) {
    let filament_cnt = session.facts.filaments.len() as i64;
    let val = session.int(key);
    let out_of_range = val > filament_cnt;
    let is_mixed = !allow_mixed
        && val > 0
        && val <= filament_cnt
        && session
            .facts
            .mixed_filaments
            .get((val - 1) as usize)
            .copied()
            .unwrap_or(false);
    if !out_of_range && !is_mixed {
        return;
    }
    let new_value = if out_of_range {
        session
            .facts
            .plate_filament_ids
            .get(key)
            .copied()
            .unwrap_or(0)
    } else {
        0
    };
    session.apply_pairs(vec![PairFactory::int(key, new_value)]);
}

pub(super) fn run(session: &mut Session<'_>, is_global: bool, layer_height: f64) {
    if session.boolean("alternate_extra_wall")
        && session.enum_is("ensure_vertical_shell_thickness", "ensure_all")
    {
        let mut text = String::from(
            "Alternate extra wall doesn't work well when ensure vertical shell thickness is set to All.",
        );
        if is_global {
            text.push_str("\n\nChange these settings automatically?\nYes - Change ensure vertical shell thickness to Moderate and enable alternate extra wall\nNo  - Don't use alternate extra wall");
        }
        let yes_pairs = vec![
            PairFactory::enum_token("ensure_vertical_shell_thickness", "ensure_moderate"),
            PairFactory::bool("alternate_extra_wall", true),
        ];
        let no_pairs = vec![
            PairFactory::enum_token("ensure_vertical_shell_thickness", "ensure_all"),
            PairFactory::bool("alternate_extra_wall", false),
        ];
        let (buttons, effects, forced) = if is_global {
            (
                DialogButtons::YesNo,
                vec![
                    (DialogAnswer::Yes, yes_pairs),
                    (DialogAnswer::No, no_pairs.clone()),
                    (DialogAnswer::Ok, no_pairs.clone()),
                    (DialogAnswer::Cancel, no_pairs),
                ],
                None,
            )
        } else {
            (
                DialogButtons::Ok,
                vec![(DialogAnswer::Ok, yes_pairs)],
                Some(DialogAnswer::Ok),
            )
        };
        session.ask(
            DialogSpec {
                text,
                title: "",
                buttons,
                ok_label: None,
                yes_label: None,
                no_label: None,
                dsa: false,
                apply_guard: false,
            },
            effects,
            forced,
        );
    }

    if session.boolean("enable_prime_tower")
        && session.facts.is_bbl_printer
        && session.enum_is("wipe_tower_wall_type", "cone")
    {
        session.apply_pairs(vec![PairFactory::enum_token(
            "wipe_tower_wall_type",
            "rectangle",
        )]);
    }

    if is_global && session.boolean("enable_support") {
        if !session.state.support_material_overhangs_queried {
            session.state.support_material_overhangs_queried = true;
            if !session.boolean("detect_overhang_wall") {
                session.apply_pairs(vec![PairFactory::bool("detect_overhang_wall", true)]);
            }
        }
    } else {
        session.state.support_material_overhangs_queried = false;
    }

    if session.boolean("enable_support") {
        let style = [
            "default",
            "grid",
            "snug",
            "organic",
            "tree_slim",
            "tree_strong",
            "tree_hybrid",
        ]
        .into_iter()
        .find(|style| session.enum_is("support_style", style));
        let allowed = if is_tree(session) {
            matches!(
                style,
                Some("default" | "tree_slim" | "tree_strong" | "tree_hybrid" | "organic")
            )
        } else {
            matches!(style, Some("default" | "grid" | "snug"))
        };
        if !allowed {
            session.apply_pairs(vec![PairFactory::enum_token("support_style", "default")]);
        }
    }

    for key in [
        "support_filament",
        "support_interface_filament",
        "wipe_tower_filament",
    ] {
        reset_invalid_filament(session, key, false);
    }
    for key in [
        "outer_wall_filament_id",
        "inner_wall_filament_id",
        "sparse_infill_filament_id",
        "internal_solid_filament_id",
        "top_surface_filament_id",
        "bottom_surface_filament_id",
    ] {
        reset_invalid_filament(session, key, true);
    }

    let sublayer_on = session.boolean("enable_mixed_color_sublayer");
    if sublayer_on
        && !session.state.mixed_sublayer_warned
        && !session.facts.no_warn_mixed_sublayer_variable_layer
        && session.facts.has_variable_layer
    {
        let response = session.ask(
            DialogSpec {
                text: "Using variable layer height together with mixed color sublayer may result in poor color mixing quality.".to_owned(),
                title: "",
                buttons: DialogButtons::Ok,
                ok_label: None,
                yes_label: None,
                no_label: None,
                dsa: true,
                apply_guard: true,
            },
            vec![(DialogAnswer::Ok, Vec::new())],
            None,
        );
        if response.checkbox {
            session.app_config_writes.push(AppConfigWrite {
                key: "no_warn_mixed_sublayer_variable_layer".to_owned(),
                value: "1".to_owned(),
            });
        }
        session.state.mixed_sublayer_warned = true;
    }
    if !sublayer_on {
        session.state.mixed_sublayer_warned = false;
    }

    if !session.enum_is("seam_slope_type", "none")
        && session.abs_value("seam_slope_start_height") >= layer_height
    {
        ok_dialog(
            session,
            "seam_slope_start_height needs to be smaller than layer_height.\nReset to 0.",
            vec![PairFactory::float_or_percent(
                "seam_slope_start_height",
                0.0,
                false,
            )],
        );
    }

    let skin_depth = session.float("skin_infill_depth") as f32;
    if session.float("infill_lock_depth") > f64::from(skin_depth) {
        ok_dialog(
            session,
            "Lock depth should be smaller than skin depth.\nReset to 50% of skin depth.",
            vec![PairFactory::float(
                "infill_lock_depth",
                f64::from(skin_depth / 2.0),
            )],
        );
    }

    let have_arachne = session.enum_is("wall_generator", "arachne");
    if !session.enum_is("fuzzy_skin_mode", "displacement") && !have_arachne {
        let text = "Both [Extrusion] and [Combined] modes of Fuzzy Skin require the Arachne Wall Generator to be enabled.\n\nChange these settings automatically?\nYes - Enable Arachne Wall Generator\nNo  - Disable Arachne Wall Generator and set [Displacement] mode of the Fuzzy Skin";
        session.ask(
            DialogSpec {
                text: text.to_owned(),
                title: "",
                buttons: DialogButtons::YesNo,
                ok_label: None,
                yes_label: None,
                no_label: None,
                dsa: false,
                apply_guard: true,
            },
            vec![
                (
                    DialogAnswer::Yes,
                    vec![PairFactory::enum_token("wall_generator", "arachne")],
                ),
                (
                    DialogAnswer::No,
                    vec![PairFactory::enum_token("fuzzy_skin_mode", "displacement")],
                ),
                (
                    DialogAnswer::Ok,
                    vec![PairFactory::enum_token("fuzzy_skin_mode", "displacement")],
                ),
                (
                    DialogAnswer::Cancel,
                    vec![PairFactory::enum_token("fuzzy_skin_mode", "displacement")],
                ),
            ],
            None,
        );
    }
}
