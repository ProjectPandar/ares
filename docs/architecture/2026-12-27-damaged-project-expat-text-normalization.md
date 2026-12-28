# Expat Text, Attribute and Entity Rules for Damaged Projects

## Upstream Boundary

- XML 1.0 line-end normalization (Expat input layer): raw CRLF and a lone CR in every part become one LF before parsing; character references such as `&#13;` are not line-end normalized.
- XML 1.0 attribute-value normalization (Expat): after line-end normalization, each raw tab, LF or CR in an attribute value becomes one space (`a<CR><CR>b` stays two spaces), and whitespace in an entity's replacement text used inside an attribute is also normalized to spaces; character references written directly in the attribute keep tab/LF/CR.
- XML 1.0 character data: raw CRLF/CR become one LF, `&#13;` stays CR; `]]>` in character data is not well-formed; whitespace-only character data is retained.
- Expat billion-laughs accounting: protection activates only after 8 MiB of expanded output and compares against a factor of 100; a 2 MB expansion is accepted.
- `OrcaSlicer/src/libslic3r/Format/bbs_3mf.cpp` model/settings/relationships handlers consume the Expat-normalized attribute and text values, including object and part names and build transforms.

## Rust Destination

- `crates/ares-core/src/project/xml/expat.rs` and `expat/entities.rs`: normalize input line endings before parsing; separate attribute expansion (raw and entity replacement whitespace to one space, direct character references preserved) from text expansion (raw LF, character-reference CR preserved); reject `]]>` in character data; preserve whitespace-only leaf text; enforce Expat's 8 MiB activation threshold and 100x amplification ratio.
- `crates/ares-core/src/project/xml/encoding.rs`: decode without altering character references; line-end normalization belongs to the Expat pass.

## Included Behavior

- Object and part names with raw tab/LF/CRLF/CR/CRCR become spaces in `model_settings.config`, G-code and exported object member names; entity replacement `&#10;` in an attribute becomes one space; build transforms with raw CRLF/tab between numbers slice.
- Title/Description raw CRLF and CR export as one LF; `&#13;` exports as CR; `a]]>b` exits 250 with Native's load stderr; two blanks in Title/Description survive export.
- A 100x nested entity expanded ten times (about 2 MB) loads like Native.

## Deferred Behavior

- Character data outside the Expat-parsed parts is unchanged; Boost property_tree own numeric/entity quirks remain in `property_tree`.
