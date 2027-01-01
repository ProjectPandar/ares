//! `GLGizmoCut.cpp:3513-3663` cut identity rules.

use ares_core::{
    ConfigOverrides, CutFrame, CutGroove, CutGrooveCut, CutPlacement, CutPlug, CutPlugShape,
    CutPlugStyle, PlaterSession,
};
use serde_json::json;

use super::keep_paint_support::{
    PRISM, Probe, TWO_OBJECTS, cut_entries, identities_match, plane_request, plane_request_at,
    probe_identities, read, request, with_cut_information,
};

#[test]
fn cut_identity_updates_and_invalidation_follow_original() {
    let probe = Probe::from_env().unwrap();
    let plain = read(PRISM);

    // Fresh plain cut: InvalidateCutInfo keeps the source invalid identity.
    let (native, _) = probe.run(&plain, plane_request(false, false));
    let mut fresh = PlaterSession::load(plain.clone()).unwrap();
    fresh.cut((0, 0), 5.0, [true, true], false).unwrap();
    let fresh_saved = fresh.save_project(&ConfigOverrides::default()).unwrap();
    identities_match(false, probe_identities(&native), cut_entries(&fresh_saved));

    // Re-cut keep both preserves the id and increments the checksum.
    let recut = with_cut_information(&plain, &[(7, 1, 0)]);
    let (native, _) = probe.run(&recut, plane_request(false, false));
    let mut session = PlaterSession::load(recut.clone()).unwrap();
    session.cut((0, 0), 5.0, [true, true], false).unwrap();
    let saved = session.save_project(&ConfigOverrides::default()).unwrap();
    identities_match(true, probe_identities(&native), cut_entries(&saved));

    // Keep only upper from a re-cut leaves the existing identity unchanged.
    let mut only_upper = plane_request(false, false);
    only_upper["lower"]["keep"] = json!(false);
    let (native, _) = probe.run(&recut, only_upper);
    let mut session = PlaterSession::load(recut).unwrap();
    session.cut((0, 0), 5.0, [true, false], false).unwrap();
    let saved = session.save_project(&ConfigOverrides::default()).unwrap();
    identities_match(true, probe_identities(&native), cut_entries(&saved));
}

#[test]
fn cut_identity_connector_dowel_and_groove_re_cut_rules() {
    let probe = Probe::from_env().unwrap();
    let plain = read(PRISM);
    let recut = with_cut_information(&plain, &[(7, 1, 0)]);

    for (input, keep_id) in [(&plain, false), (&recut, true)] {
        let mut connector_request = request("plane", 5.0);
        connector_request["connectors"] = json!([{
            "type": "plug", "style": "prism", "shape": "circle",
            "position": [0.0, 0.0, -1.0], "radius": 2.0, "height": 2.0,
            "radius_tolerance": 0.1, "height_tolerance": 0.1, "z_angle": 0.0,
        }]);
        connector_request["keep_paint"] = json!(false);
        let (native, _) = probe.run(input, connector_request);
        let mut session = PlaterSession::load(input.to_vec()).unwrap();
        session
            .cut_with_plug(
                (0, 0),
                5.0,
                CutPlug {
                    style: CutPlugStyle::Prism,
                    shape: CutPlugShape::Circle,
                    center: [135.5, 136.0],
                    radius: 2.0,
                    depth: 2.0,
                    radius_tolerance: 0.1,
                    height_tolerance: 0.1,
                    z_angle: 0.0,
                },
                false,
            )
            .unwrap();
        let saved = session.save_project(&ConfigOverrides::default()).unwrap();
        identities_match(keep_id, probe_identities(&native), cut_entries(&saved));
    }

    for (input, keep_id) in [(&plain, false), (&recut, true)] {
        let mut dowel_request = request("plane", 5.0);
        dowel_request["connectors"] = json!([{
            "type": "dowel", "style": "prism", "shape": "circle",
            "position": [0.0, 0.0, -1.0],
            "radius": 2.0,
            "height": 2.0,
            "radius_tolerance": 0.1,
            "height_tolerance": 0.1,
            "z_angle": 0.0,
        }]);
        let (native, _) = probe.run(input, dowel_request);
        let mut session = PlaterSession::load(input.to_vec()).unwrap();
        session
            .cut_with_dowel(
                (0, 0),
                5.0,
                ares_core::CutDowel {
                    center: [135.5, 136.0],
                    radius: 2.0,
                    depth_per_side: 2.0,
                    radius_tolerance: 0.1,
                    height_tolerance: 0.1,
                    shape: ares_core::CutDowelShape::Circle,
                    z_angle: 0.0,
                },
                false,
            )
            .unwrap();
        let saved = session.save_project(&ConfigOverrides::default()).unwrap();
        let probe_entries = probe_identities(&native);
        let ares_entries = cut_entries(&saved);
        assert_eq!(probe_entries.len(), 3);
        assert_eq!(ares_entries.len(), 3);
        assert!(ares_entries.iter().all(|entry| *entry == ares_entries[0]));
        assert!(probe_entries.iter().all(|entry| *entry == probe_entries[0]));
        let (probe_id, probe_sum, probe_conn) = probe_entries[0];
        let (ares_id, ares_sum, ares_conn) = ares_entries[0];
        if keep_id {
            assert_eq!(ares_id, probe_id);
        } else {
            assert_ne!(ares_id, 0);
        }
        assert_eq!((ares_sum, ares_conn), (probe_sum, probe_conn));
    }

    for (input, keep_id) in [(&plain, false), (&recut, true)] {
        let mut groove_request = request("groove", 5.0);
        groove_request["groove"] = json!({
            "inverse_zoom": 1.0,
            "depth": 1.0, "width": 4.0, "flaps_angle_degrees": 60.0,
            "angle_degrees": 0.0, "depth_tolerance": 0.1, "width_tolerance": 0.1,
            "count": 1, "gap": 10.0,
        });
        let (native, _) = probe.run(input, groove_request);
        let mut session = PlaterSession::load(input.to_vec()).unwrap();
        session
            .cut_with_groove(
                (0, 0),
                CutFrame {
                    center: [135.5, 136.0, 5.0],
                    rotation: [1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0],
                },
                CutGrooveCut {
                    groove: CutGroove {
                        depth: 1.0,
                        width: 4.0,
                        flap_angle_degrees: 60.0,
                        groove_angle_degrees: 0.0,
                        depth_tolerance: 0.1,
                        width_tolerance: 0.1,
                        count: 1,
                        gap: 10.0,
                    },
                    keep: [true, true],
                    placement: CutPlacement::default(),
                },
                false,
            )
            .unwrap();
        let saved = session.save_project(&ConfigOverrides::default()).unwrap();
        identities_match(keep_id, probe_identities(&native), cut_entries(&saved));
    }
}

#[test]
fn cut_identity_synchronizes_related_objects() {
    let probe = Probe::from_env().unwrap();
    let input = with_cut_information(&read(TWO_OBJECTS), &[(7, 1, 0), (7, 1, 0)]);
    let request = plane_request_at([80.0, 50.0, -5.0], false, false);
    let (native, _) = probe.run(&input, request);
    let mut session = PlaterSession::load(input).unwrap();
    session.cut((0, 0), -5.0, [true, true], false).unwrap();
    let saved = session.save_project(&ConfigOverrides::default()).unwrap();
    identities_match(true, probe_identities(&native), cut_entries(&saved));
}
