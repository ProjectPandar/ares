use quick_xml::{Reader, events::Event};

#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct SliceInfo {
    pub header: SliceInfoHeader,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct SliceInfoHeader {
    pub items: Vec<SliceInfoHeaderItem>,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct SliceInfoHeaderItem {
    pub key: String,
    pub value: String,
}

impl SliceInfo {
    /// `bbs_3mf.cpp:1698-1703,2601-2650`: Expat applies handlers while parsing,
    /// so a truncated sidecar keeps every complete header entry read before the
    /// first syntax error; malformed or missing sidecars are non-fatal.
    pub(crate) fn parse(input: &[u8]) -> Self {
        let normalized = crate::project::xml::normalize_xml_tolerant(
            input,
            crate::project::xml::XmlRole::SliceInfo,
        );
        let mut info = Self::default();
        let mut reader = Reader::from_reader(normalized.as_slice());
        let mut buffer = Vec::new();
        while let Ok(event) = reader.read_event_into(&mut buffer) {
            if matches!(event, Event::Eof) {
                break;
            }
            if let Event::Start(element) | Event::Empty(element) = &event
                && element.name().as_ref() == b"header_item"
                && let Some(item) = header_item(element)
            {
                info.header.items.push(item);
            }
            buffer.clear();
        }
        info
    }
}

fn header_item(element: &quick_xml::events::BytesStart<'_>) -> Option<SliceInfoHeaderItem> {
    let mut key = None;
    let mut value = None;
    for attribute in element.attributes().flatten() {
        let raw = std::str::from_utf8(attribute.value.as_ref()).unwrap_or_default();
        let decoded = quick_xml::escape::unescape(raw)
            .map(|value| value.into_owned())
            .unwrap_or_default();
        match attribute.key.as_ref() {
            b"key" => key = Some(decoded),
            b"value" => value = Some(decoded),
            _ => {}
        }
    }
    key.zip(value)
        .map(|(key, value)| SliceInfoHeaderItem { key, value })
}
