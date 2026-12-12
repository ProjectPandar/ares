use super::{SliceError, invalid};

pub(super) fn has_painted_triangles(
    model: &[u8],
    full_cli_slice: bool,
) -> Result<bool, SliceError> {
    use quick_xml::events::Event;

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
        // bbs_3mf.cpp:355-363,7763-7807: upstream writes every paint_*
        // attribute. Ares ports paint_color, paint_seam and
        // paint_fuzzy_skin on the unsliced route; the other kinds and
        // the slice route stay deferred.
        for attribute in element.attributes() {
            let attribute = attribute.map_err(|err| invalid(err.to_string()))?;
            let name = attribute.key.local_name();
            let name: &[u8] = name.as_ref();
            if name == b"paint_supports" && full_cli_slice {
                continue;
            }
            if !full_cli_slice
                && (name == b"paint_color" || name == b"paint_seam" || name == b"paint_fuzzy_skin")
            {
                continue;
            }
            if name.starts_with(b"paint_") && !attribute.value.is_empty() {
                return Ok(true);
            }
        }
    }
}
