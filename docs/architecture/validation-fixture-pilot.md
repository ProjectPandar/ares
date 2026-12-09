# Validation fixture assembly pilot

## Scope

This is the settings-only pilot of [ARD-0116](ard-0116-generated-model-fixtures.md).
It changes the ZIP container but preserves the exact member names and payloads
of 34 top-level projects in `tests/parity/validation`. It does not regenerate
geometry or change test names, output comparisons, or diagnostic assertions.

Keep these 14 archives at their original paths:

- `bbl-object-boundary`, `bbl-toolchange-boundary`,
  `multi-filament-bridge-anchor-narrowed`, `print-bed-multi-used`, and
  `print-bed-two-plates` contain PNG images.
- `print-volume-circle-sparse-input-read-failure` and
  `print-volume-circle-sparse-no-brim-input-read-failure` preserve the
  original input-read failures.
- `template-errors-flsun-qqs-template` and `template-errors-ginger-g1-template`
  are retained template-error witnesses.
- `exclude-outline-identity`, `exclude-outline-jitter`,
  `k3m-bridge-over-infill-filament`, `semm-m104-k3m`, and
  `print-bed-two-plates-min` lack confirmed synthetic provenance.

## Assembly sources

A case's `.fixture.json` names a base recipe in `tests/fixtures/bases/` and
contains a per-key `project_settings` overlay. The base selects a shared
canonical settings profile from `tests/fixtures/profiles/` and specifies
one of the original JSON serializations: tabs with or without a final LF,
four spaces without a final LF, or compact JSON. Project setting keys are
sorted; `null` deletes the named key and arrays replace the original arrays.
The delta cannot alter the fixed members. A different object, range, or plate
layout uses a different base with the exact original member bytes.

The base maps each fixed ZIP member to a SHA-256-named source. Legacy object
XML is deduplicated by content in `tests/fixtures/legacy-meshes/`. Other fixed
members are UTF-8 text in `tests/fixtures/fixed-members/`. Checkout preserves
all of these source bytes. The assembler writes sorted `ZIP_STORED` members
with DOS timestamp `1980-01-01 00:00:00`, Unix mode `0100644`, UTF-8 names,
and no comments, extra fields, or explicit directory entries. Its only
runtime dependency is Python 3.12; this pilot does not need OpenSCAD or zlib.

## Restore boundary

From a fresh checkout, run `bash scripts/gen-fixtures` before building,
linting, or running tests. It generates into a staging directory, verifies
all outputs, and publishes `.generated-fixtures/` by rename. An existing
output directory is verified, not repaired: a missing, extra, or corrupt
file fails setup. To rebuild after a manifest change, remove the stale
ignored output directory and run the command again. `--check` requires the
complete output tree. A missing interpreter, invalid recipe, or input or
output hash mismatch fails before compilation. Cargo has no build script
for fixture generation.

CI uses a Linux fixture producer with a content-addressed cache of the
assembler, recipes, deltas, fixed members, and manifest. The producer
publishes the verified tree as a workflow artifact. Every consumer restores
and checks that artifact before using Cargo or reading a fixture: the parity
archive builder and both shard lanes, native Clippy and non-parity tests,
MSVC and macOS Clippy, wasm32 checks, web builds and E2E, and Pages. Test
paths use the old relative hierarchy beneath `.generated-fixtures/`.
Existing fixture generators use the same restored tree for their inputs.

## Size and identity

The pilot removes 473,876 tracked archive bytes. Text recipes, settings
profiles, deltas, retained source members, and manifest total 321,571 bytes
before assembler and CI wiring. The measurement prototype gave roughly 32%
net savings relative to candidate bytes. Applied to the 20,974,412-byte
whole-tree structural candidate estimate in ARD-0116, that ratio would save
about 6.7 MB before accounting for different provenance and recipe costs.

The manifest records assembler, case delta, base, settings profile, legacy
mesh, and generated archive identities. Historical SHAs in other
architecture records stay unchanged. Rust input identity checks and active
provenance input references use the new SHAs where they refer to the
restored project. The inward circle pair still differs only in the root
model member, and its mesh SHA is unchanged. Official and seeded parity
compare the restored project with the original test assertions.

| Project (`tests/parity/validation`) | Original SHA-256 | Generated SHA-256 |
|---|---|---|
| `layer-reset-dremel-3d40-absolute.3mf` | `9bede932e95c6e2a1c558667e233c75c3d467ac0f8ed3c3628c03be1e7a9ae01` | `4f4e04a19cad67ec55e470bba3cd15ebf998bb7ac589614ba229ed411c693a30` |
| `layer-reset-kobra-plus-relative.3mf` | `0919c79bc4f84dd0fdaffd237645a0e91124fa12cf07a24da6376d4eeeca9093` | `235d3f5511f6c476a82828bfc1dc1ec89141ba1e7afa6643f4e3aacc2c5a9bee` |
| `minimum-width-cr10se-0.2.3mf` | `dcaf990d1563fb43f91eecdd1e97dd9212da4a37d734cef6a551219e49350c0c` | `d2ee61aafbcdcc1309e4d647ceae8437b88730c2bf05bc1b1a833d8b5661c120` |
| `minimum-width-ender3-0.2.3mf` | `741badc6fd0024dea8473f81f48beb4940c590d4c6e9d221341f9f7423ac16d6` | `64b1078d290227f33e133b275bf5f85d96aaeb3bf84ae7f147898c4eb01ebe8f` |
| `minimum-width-ender3pro-0.2.3mf` | `e8d7c006d42f6ae5079e1e093836f96c263d854f4e3d9660cc603e67da025751` | `d139349e4db217bc08eaecf6a2584186fb93637ed854d52b994ccf5a1ae81a06` |
| `minimum-width-ender3s1plus-0.2.3mf` | `edb48192a609ede526e8e09e805b845ff99494c0d2d2b31a8655ca9b0ac89110` | `4de8e901f28ab9512a95f553ef2c8e6e082bcf09776a2775f2a171f42906b506` |
| `minimum-width-ender3v3ke-0.2.3mf` | `e2d577d48b05b2238f00d7fdb3fdd707efdac05580ae71d37be70e6e9c11a3d8` | `12bce451a996ed62d19056a292647e99f74548c5f02fd2d503b54dfe4651c1dc` |
| `minimum-width-ender3v3se-0.2.3mf` | `4da4853ebdbfeeb2770552341dbb756ec0d1fdd95c8f0c9bf2fe80f1dbe232a2` | `8bc16f77ea7594820f8fc78e648251465925f3ca0a8d54ac334d5b32ec243d1d` |
| `minimum-width-lk10-0.2.3mf` | `93a1a1639f38a3e4c419472c8be00c06004d2e73e6254fbf34834f4d2acb68c7` | `63279a329ca1bb31f56a36aedd7fd0569ffdbc37e4ec8efdaddeed75110c41fb` |
| `minimum-width-lk10plus-0.2.3mf` | `36021e556f2c003fcbf965bd8802c57bbe2e8c39e63d9370edf2023e4603d699` | `edf4f49adae5be4250d5562686ff45e3990c0a1e55f7a154ad5f8a94ecb3d3bc` |
| `modifier-wall-loops-arachne.3mf` | `b208aa90d3b5039927a2bfa92472c12b6b71008e2a5d71d57ff058789333b90a` | `d93ed3fe5cbe6ef7b7724b11f5dd6193e41d0e195b5ef008f255384c8f82dd54` |
| `modifier-wall-loops-classic.3mf` | `66e398caa9286359051e0af158bc6ca393bb022671679642f1aa251b851cb7cf` | `307b3313d07239bb6cf2ec353c514b284556584426a4bf17fb81054efa9381b1` |
| `object-range-epsilon-complex-control.3mf` | `a87aeac6381050174c3f64e8a45dba786a3138b9e59cb77df4dce9ef989782a6` | `f86f0dd9d3f57dc3c5be7a03d0d5915a3768d08c6b3839bdd6f3357b891634a5` |
| `object-range-epsilon-complex-within.3mf` | `c2b912f1ea521f25e05a6251ac95a6a5545a467eccc71f5fee7255f839f21b32` | `2f382d34417724cdcff508c6413938c061f63bb07eea632e81f407d13c6ad35e` |
| `object-range-layer-height-epsilon.3mf` | `ea1ebb3e63343fb0ff3140623a15ea3553995093dbadbec670199778d4ab4099` | `a28749b6c4386b9e6edaeeafc4335b8f43fde072cf2e38015ac62634fff77a97` |
| `object-range-layer-height-gap-top.3mf` | `9a03a0528b31b292a0494c76fdb985c788c91b3928f6176eadf6a85eeefc65c7` | `8447e4ec88a437bea683cf4283cf23feb4bcaf4a72e62292afd38de614a59b8a` |
| `object-range-layer-height-mixed.3mf` | `3cfaef750f9eb7c2a1baae910fd919ae63339364f2269907aa5116cd7ace6c1f` | `f24e673affadc3268b1ada5407f340784455c4fab82c54349be28f9bd78e3b9c` |
| `object-range-layer-height-overlap.3mf` | `7f078c18fa8eb8119f2215a5c98afbaa629e9946c430259ca962cd1c929bab11` | `24800e0230c63aad5bda090939c5ebe87807e140aa5349860983b655a6f48f3e` |
| `object-range-layer-height.3mf` | `fc938f743bed802de2691134f232015e715d525fc87f9f4b33ce6a51785b9b5f` | `3ec731e53adf384f224ce7fa8cb498288f56c6d42a225a148bad6edde6a4c7ce` |
| `object-range-wall-loops.3mf` | `53050d3c87aa45b0eb66677237b49b7d900bcaa03b65541c4416bed5b19920ae` | `f5c3579a40272c5385840b22a58d8bf0685a8b50c248c46b3f8fb9c96ceac547` |
| `post-process-mk3s-postprocess.3mf` | `24ffe4549a93d004293b3bd812fafa59c68a2af81c7910ec9c5e1670cb6a538f` | `f94d24867b44a5fd16fbae63958f4f24b769bfac634c3eb49eefa103f9f3f2ca` |
| `preset-json-ender3-0.2.3mf` | `741badc6fd0024dea8473f81f48beb4940c590d4c6e9d221341f9f7423ac16d6` | `64b1078d290227f33e133b275bf5f85d96aaeb3bf84ae7f147898c4eb01ebe8f` |
| `print-bridge-region-upper.3mf` | `e385145d47ec818770a1b7bb142c6fd6ac5e9f577d89830269f8fcfc79275909` | `20abf290300713da9757b07f1ea8fc9dc9698580922df7ad0e722ff2e457f603` |
| `print-volume-kobra3-off-bed.3mf` | `fb6cd4d77bc8666107da375405797e2ce8c6fa86c92b9aca36d8dd5f7cb66cc2` | `a1125fcc4db32a600d70a84c347b012d34a5a096639373029c7c61999ef0a9b1` |
| `print-volume-stock-circle-cylinder.3mf` | `446e19e8f8dc9443c68774bc31fca6d0187798e41031882919cf0930362be8f6` | `8416b975f992529054d07b048cfb7a4443308a8082c9e8adb47dd54a655175be` |
| `print-volume-stock-circle-inward.3mf` | `8958ba6462946f57d1fc2d6443e6c7fac736a87be5e89dc68d2bbfc8837c1b13` | `48cccb206064cecfeb5aaa8470427a67c22af5b547f29fc80b81394263444a9d` |
| `project-array.3mf` | `4340f67aa575d6aefc41613cdcbae1a9a585076d0239bfedecec3feb75158756` | `7911b0219be5ee8659a6fea0aba2dce32daa766d1cddf12cbe175d879f9224f1` |
| `seam-aligned-back-single-control.3mf` | `08f309f90e688f48d1cf0a012e45dff6ff484d40bca28cbb6adeff603c3285cc` | `7cd4ea76d148c5a46d312bf383c245732b8a34394201a50784d56f20be3a13db` |
| `seam-mixed-object-bias.3mf` | `3ab40b2ea7cf55598aecf52b0de61404c7b890737a2b8e638a47f6e2acd2c9f8` | `325bc9d78a1369bf6383c343f01dd7080a0c1df1e082d168a3936766a8973f77` |
| `seam-overhang-nonuniform-height.3mf` | `699e9effa47a72c0de5292532aed8b1966813705f55fd0b4b22fdca661b04ee6` | `286639043056e210b43139d4861d334604a36e6ec89ca02b39e13ec318cdb5d5` |
| `seam-two-nearest-control.3mf` | `9df9c0de9faf1ab6854c74b58d372f4f78e9a4d773987edd481b428ddf522115` | `452ccadf7d1b4d956aeb08225ab610927fba5984b88d0ed71c9d768bc8768ec3` |
| `timelapse-unprintable-gcode.3mf` | `67a27bafcda838742db058b1edb812055c9470608e47dc83a314357a8e9b233d` | `592aae1dd76277c3bfaeb0eb4783d567e8c14aacc1bc6e26487478b994a455a1` |
| `tiq2-dumbbell-long-loop.3mf` | `90288cb1f8904fc245a792be9cc8d30e5ea2762f6faff4b573d362fec231bc23` | `cff0d4b04c4861acf1aa1f6ee701d4acfc9fbe3a7c9f306ac12d03131d45fc95` |
| `tiq2-type2-enabled.3mf` | `0435346ed81fff32acdae7a3a3f2c9e880f4f1efe37d99d3427833836b901942` | `1636d6ddb9e3c6aa89c76c506ad28abe830a2c15898eb46243401331284f7b54` |
