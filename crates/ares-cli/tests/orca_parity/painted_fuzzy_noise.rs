//! Seeded-lane painted fuzzy-skin non-Ripple noise cases.
//! Point placement draws from the thread-local stream, so official repeats
//! differ; these cases are seeded-lane byte witnesses only.

use super::{UPSTREAM, assert_native, input};
use crate::runner::{native_stream_case, seeded_reference_enabled};

const NOISE_CASES: [(&str, &str, &str, &str, &str); 12] = [
    (
        "stock-fuzzy-painted-face-noise-classic",
        "9a390542fe4b2e4273cdc6f42535c31aec24ed8ef8db337315475019f7445c86",
        "classic",
        "displacement",
        "classic",
    ),
    (
        "stock-fuzzy-painted-face-noise-perlin",
        "bec3c68f9f775fd6d05a4f01a1fd80dee548846c9657255a4ce0f2877e7bc010",
        "perlin",
        "displacement",
        "classic",
    ),
    (
        "stock-fuzzy-painted-face-noise-billow",
        "dfd9115598d255b9f8a70824ba4d77aca8d0c605302e721ac8563fef26c23090",
        "billow",
        "displacement",
        "classic",
    ),
    (
        "stock-fuzzy-painted-face-noise-ridgedmulti",
        "eeee058d43ae20731c1a014313e1b2a23481e88fc5940d7269a51f8cd239a11b",
        "ridgedmulti",
        "displacement",
        "classic",
    ),
    (
        "stock-fuzzy-painted-face-noise-voronoi",
        "666c42ba64d2e3e8bcb9885fe485ca84903150654a304fdaf7d0b30f76297be8",
        "voronoi",
        "displacement",
        "classic",
    ),
    (
        "stock-fuzzy-painted-face-noise-classic-extrusion",
        "585dc8c4f1c65ad21cd8646cdbe260e99f6e33362fadd06e8b3dcc9c6404936a",
        "classic",
        "extrusion",
        "classic",
    ),
    (
        "stock-fuzzy-painted-face-arachne-noise-classic",
        "90382af509e0ea889790afa8726ef0a0b26a5b34e1dddccf9d9ef56a8ff3584d",
        "classic",
        "displacement",
        "arachne",
    ),
    (
        "stock-fuzzy-painted-face-arachne-noise-perlin",
        "1d392461be4b73ee98eaea92dfcea8774128db34366f19db2d8656b00c6f24f4",
        "perlin",
        "displacement",
        "arachne",
    ),
    (
        "stock-fuzzy-painted-face-arachne-noise-billow",
        "c80915c6af4e02eaaf9e4cf6c9e6bba1197d3eb499145761d65a1192edcc33fa",
        "billow",
        "displacement",
        "arachne",
    ),
    (
        "stock-fuzzy-painted-face-arachne-noise-ridgedmulti",
        "84a16b3a0cde1b510a7cd5847d3cea0138e589adff6c22194ef37365eb853a05",
        "ridgedmulti",
        "displacement",
        "arachne",
    ),
    (
        "stock-fuzzy-painted-face-arachne-noise-voronoi",
        "892e234c4479820f926254611e2818bfab731e2e909ba035f1fe2179bdbc0736",
        "voronoi",
        "displacement",
        "arachne",
    ),
    (
        "stock-fuzzy-painted-face-arachne-noise-classic-extrusion",
        "33b1b5bebfce777904de8d633bb327154f39409e23155c9bafc30e20fba71fdf",
        "classic",
        "extrusion",
        "arachne",
    ),
];

fn check_seeded_noise(index: usize) {
    if !seeded_reference_enabled() {
        return;
    }
    let (label, digest, noise, mode, generator) = NOISE_CASES[index];
    native_stream_case::check(
        ("painted-fuzzy", UPSTREAM),
        label,
        &input(label),
        digest,
        (false, move |reference, replay| {
            assert_native(reference, replay, noise, (mode, generator, "0", false));
        }),
    );
}

#[test]
fn painted_fuzzy_classic_noise_seeded_oracle_bytes() {
    check_seeded_noise(0);
}

#[test]
fn painted_fuzzy_perlin_noise_seeded_oracle_bytes() {
    check_seeded_noise(1);
}

#[test]
fn painted_fuzzy_billow_noise_seeded_oracle_bytes() {
    check_seeded_noise(2);
}

#[test]
fn painted_fuzzy_ridgedmulti_noise_seeded_oracle_bytes() {
    check_seeded_noise(3);
}

#[test]
fn painted_fuzzy_voronoi_noise_seeded_oracle_bytes() {
    check_seeded_noise(4);
}

#[test]
fn painted_fuzzy_classic_noise_extrusion_mode_seeded_oracle_bytes() {
    check_seeded_noise(5);
}

#[test]
fn painted_fuzzy_arachne_classic_noise_seeded_oracle_bytes() {
    check_seeded_noise(6);
}

#[test]
fn painted_fuzzy_arachne_perlin_noise_seeded_oracle_bytes() {
    check_seeded_noise(7);
}

#[test]
fn painted_fuzzy_arachne_billow_noise_seeded_oracle_bytes() {
    check_seeded_noise(8);
}

#[test]
fn painted_fuzzy_arachne_ridgedmulti_noise_seeded_oracle_bytes() {
    check_seeded_noise(9);
}

#[test]
fn painted_fuzzy_arachne_voronoi_noise_seeded_oracle_bytes() {
    check_seeded_noise(10);
}

#[test]
fn painted_fuzzy_arachne_classic_noise_extrusion_mode_seeded_oracle_bytes() {
    check_seeded_noise(11);
}
