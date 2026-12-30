use crate::config_rules::value_change::session::{
    DialogAnswer, DialogButtons, DialogSpec, PairFactory, Session,
};

fn ask_no_restores(session: &mut Session<'_>, text: &str, key: &'static str) {
    session.ask(
        DialogSpec {
            text: text.to_owned(),
            title: "Warning",
            buttons: DialogButtons::YesNo,
            ok_label: None,
            yes_label: None,
            no_label: None,
            dsa: false,
            apply_guard: false,
        },
        vec![
            (DialogAnswer::Yes, Vec::new()),
            (DialogAnswer::No, vec![PairFactory::bool(key, true)]),
            (DialogAnswer::Ok, Vec::new()),
            (DialogAnswer::Cancel, Vec::new()),
        ],
        None,
    );
}

fn ask_no_disables(session: &mut Session<'_>, text: &str, key: &'static str) {
    session.ask(
        DialogSpec {
            text: text.to_owned(),
            title: "Warning",
            buttons: DialogButtons::YesNo,
            ok_label: None,
            yes_label: None,
            no_label: None,
            dsa: false,
            apply_guard: false,
        },
        vec![
            (DialogAnswer::Yes, Vec::new()),
            (DialogAnswer::No, vec![PairFactory::bool(key, false)]),
            (DialogAnswer::Ok, Vec::new()),
            (DialogAnswer::Cancel, Vec::new()),
        ],
        None,
    );
}

pub(super) fn enable_prime_tower(session: &mut Session<'_>) {
    let value = session.boolean("enable_prime_tower");
    let timelapse_enabled = session.enum_is("timelapse_type", "1");
    if !value {
        let has_multiple_nozzle = session
            .facts
            .printer
            .extruder_max_nozzle_count
            .iter()
            .flatten()
            .any(|count| *count > 1);
        if has_multiple_nozzle {
            ask_no_restores(
                session,
                "Prime tower is required for nozzle changing. There may be flaws on the model without prime tower. Are you sure you want to disable prime tower?",
                "enable_prime_tower",
            );
        }
    }
    let enable_wrapping = session.boolean("enable_wrapping_detection");
    if !value && (timelapse_enabled || enable_wrapping) {
        let mut set_enable_prime_tower = false;
        if timelapse_enabled {
            ask_no_restores(
                session,
                "A prime tower is required for smooth timelapse mode. There may be flaws on the model without a prime tower. Are you sure you want to disable the prime tower?",
                "enable_prime_tower",
            );
            if session.boolean("enable_prime_tower") {
                set_enable_prime_tower = true;
            }
        }
        if enable_wrapping && !set_enable_prime_tower {
            ask_no_restores(
                session,
                "A prime tower is required for clumping detection. There may be flaws on the model without prime tower. Are you sure you want to disable prime tower?",
                "enable_prime_tower",
            );
        }
    }
    let is_precise_z_height = session.boolean("precise_z_height");
    if value && is_precise_z_height {
        ask_no_disables(
            session,
            "Enabling both precise Z height and the prime tower may cause slicing errors. Do you still want to enable?",
            "enable_prime_tower",
        );
    }
}

pub(super) fn enable_wrapping_detection(session: &mut Session<'_>) {
    let value = session.boolean("enable_wrapping_detection");
    let wipe_tower_enabled = session.boolean("enable_prime_tower");
    if value && !wipe_tower_enabled {
        ask_no_disables(
            session,
            "A prime tower is required for clumping detection. There may be flaws on the model without prime tower. Do you still want to enable clumping detection?",
            "enable_wrapping_detection",
        );
    }
}

pub(super) fn precise_z_height(session: &mut Session<'_>) {
    let value = session.boolean("precise_z_height");
    let wipe_tower_enabled = session.boolean("enable_prime_tower");
    if value && wipe_tower_enabled {
        ask_no_disables(
            session,
            "Enabling both precise Z height and the prime tower may cause slicing errors. Do you still want to enable precise Z height?",
            "precise_z_height",
        );
    }
}
