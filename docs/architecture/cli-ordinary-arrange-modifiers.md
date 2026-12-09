# Forward modifiers through ordinary CLI arrangement

Native's ordinary positional `--assemble --arrange 1` route reads the same three arrangement booleans as its assembly-list route. This slice covers only that ordinary positional route; saved-project force arrangement remains deferred.

## Shared CLI options

`libslic3r/PrintConfig.cpp:13197–13216` defines `allow_multicolor_oneplate`, `allow_rotations`, and `align_to_y_axis`. `OrcaSlicer.cpp:1597–1603,1670` reads the values and `:5957–5992` writes them into the ordinary `ArrangeParams`: color mixing defaults true, rotations default false, and Y alignment follows printer structure unless explicitly overridden.

The three assembly flags in `args.rs:275–288` currently require `load_assemble_list`. Remove that requirement so ordinary positional assembly and assembly-list runs use the same `SliceArgs` values. Preserve Native-style bool parsing, bare flags and last-occurrence precedence.

Pass the values through `Assembly::with_arrange_options` into the existing CLI `ArrangeSettings`. Resolve unspecified values against the existing defaults and use the shared packer's filament-set policy. Saved-project force arrangement is a separate slice.

## Verification

Run Native before Ares in official and seeded lanes with two STL operands, matched presets and `--assemble --arrange 1 --slice 0 --outputdir`.

- `--allow-rotations` fits a horizontal assembly onto a narrow CoreXY bed. Native's rotation-off control exits 206.
- `--allow-multicolor-oneplate=0` is accepted and Native logs `allow_multi_materials_on_same_plate:0`. Both volumes belong to one assembly, so the fixture exercises option admission without requiring a color-based split.
- `--align-to-y-axis=OFF` changes the arranged output compared with the omitted option on an i3 printer.

Compare exit status, output inventory, normalized report and full G-code. The failing-first Ares cases should exit 2 at argument admission.
