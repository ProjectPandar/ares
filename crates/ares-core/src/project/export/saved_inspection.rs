use super::{SliceError, invalid};

// Single admitted-kind lists shared by both saved-export routes.
// The writer emits support, seam, colour and fuzzy-skin painting on
// both routes (bbs_3mf.cpp:7763-7798). Unsliced admits all four kinds;
// the sliced route admits colour, seam and support paint (its slice
// pipeline consumes all three) and keeps refusing fuzzy skin. Texture
// painting (bbs_3mf.cpp:7800-7812) has no destination here and stays
// refused on both routes.
const UNSLICED_ADMITTED: [&[u8]; 4] = [
    b"paint_color",
    b"paint_seam",
    b"paint_fuzzy_skin",
    b"paint_supports",
];
const SLICED_ADMITTED: [&[u8]; 3] = [b"paint_color", b"paint_seam", b"paint_supports"];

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
