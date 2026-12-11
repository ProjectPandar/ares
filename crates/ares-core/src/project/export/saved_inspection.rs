use super::{SliceError, invalid};

// Single admitted-kind lists shared by both saved-export routes
// (bbs_3mf.cpp:355-363,7763-7810 writes every paint_* kind).
// Unsliced admits colour, seam and fuzzy skin; the sliced route
// admits colour and seam (its slice pipeline consumes both).
// The sliced-route support-paint exception from the other accepted
// chain adds paint_supports to SLICED_ADMITTED at assembly.
const UNSLICED_ADMITTED: [&[u8]; 3] = [b"paint_color", b"paint_seam", b"paint_fuzzy_skin"];
const SLICED_ADMITTED: [&[u8]; 2] = [b"paint_color", b"paint_seam"];

pub(super) fn has_painted_triangles(
    model: &[u8],
    full_cli_slice: bool,
) -> Result<bool, SliceError> {
    use quick_xml::events::Event;

    let admitted: &[&[u8]] = if full_cli_slice {
        &SLICED_ADMITTED
    } else {
        &UNSLICED_ADMITTED
    };
    let mut reader = quick_xml::Reader::from_reader(model);
    loop {
        let element = match reader
            .read_event()
            .map_err(|err| invalid(err.to_string()))?
        {
            Event::Start(element) | Event::Empty(element) => element,
            Event::Eof => return Ok(false),
            _ => continue,
        };
        if element.local_name().as_ref() != b"triangle" {
            continue;
        }
        for attribute in element.attributes() {
            let attribute = attribute.map_err(|err| invalid(err.to_string()))?;
            let name = attribute.key.local_name();
            if name.as_ref().starts_with(b"paint_")
                && !attribute.value.is_empty()
                && !admitted.contains(&name.as_ref())
            {
                return Ok(true);
            }
        }
    }
}
