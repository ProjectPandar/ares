use super::{SliceError, invalid};

// Single admitted-kind list shared by both saved-export routes.
// The writer emits support, seam, colour and fuzzy-skin painting on
// both routes (bbs_3mf.cpp:7763-7798), and the slice pipeline consumes
// all four. Texture painting (bbs_3mf.cpp:7800-7812) has no destination
// here and stays refused on both routes.
const ADMITTED: [&[u8]; 12] = [
    b"paint_color",
    b"paint_seam",
    b"paint_fuzzy_skin",
    b"paint_supports",
    b"paint_texture_0",
    b"paint_texture_1",
    b"paint_texture_2",
    b"paint_texture_3",
    b"paint_texture_4",
    b"paint_texture_5",
    b"paint_texture_6",
    b"paint_texture_7",
];

pub(super) fn has_painted_triangles(model: &[u8]) -> Result<bool, SliceError> {
    use quick_xml::events::Event;

    let normalized =
        crate::project::xml::normalize_xml(model, crate::project::xml::XmlRole::Model)?;
    let mut reader = quick_xml::Reader::from_reader(normalized.as_ref());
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
                && !ADMITTED.contains(&name.as_ref())
            {
                return Ok(true);
            }
        }
    }
}
