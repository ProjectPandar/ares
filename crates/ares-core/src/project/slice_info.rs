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
        let mut info = Self::default();
        let mut reader = Reader::from_reader(input);
        let mut buffer = Vec::new();
        loop {
            let event = match reader.read_event_into(&mut buffer) {
                Ok(event) => event,
                Err(_) => break,
            };
            match event {
                Event::Eof => break,
                Event::Start(element) | Event::Empty(element)
                    if element.name().as_ref() == b"header_item" =>
                {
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
                    if let (Some(key), Some(value)) = (key, value) {
                        info.header.items.push(SliceInfoHeaderItem { key, value });
                    }
                }
                _ => {}
            }
            buffer.clear();
        }
        info
    }
}
