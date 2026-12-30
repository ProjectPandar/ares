use crate::project::ProjectArchive;
use crate::project::domain::SliceInfoPlate;

const PATH: &str = "Metadata/slice_info.config";

pub(in crate::project) fn parse(archive: &mut ProjectArchive) -> Vec<SliceInfoPlate> {
    let Ok(Some(bytes)) = super::read_optional(archive, PATH) else {
        return Vec::new();
    };
    let mut reader = quick_xml::Reader::from_reader(bytes.as_slice());
    reader.config_mut().trim_text(true);
    let mut plates = Vec::new();
    let mut current: Option<(SliceInfoPlate, usize, bool)> = None;
    let mut buf = Vec::new();
    loop {
        match reader.read_event_into(&mut buf) {
            Ok(quick_xml::events::Event::Start(element)) => {
                open(&element, &mut current, &mut plates, false);
            }
            Ok(quick_xml::events::Event::Empty(element)) => {
                open(&element, &mut current, &mut plates, true);
            }
            Ok(quick_xml::events::Event::End(element))
                if element.local_name().as_ref() == b"plate" =>
            {
                finish(&mut current, &mut plates);
            }
            Ok(quick_xml::events::Event::Eof) | Err(_) => {
                finish(&mut current, &mut plates);
                break;
            }
            _ => {}
        }
        buf.clear();
    }
    plates
}

fn finish(current: &mut Option<(SliceInfoPlate, usize, bool)>, plates: &mut Vec<SliceInfoPlate>) {
    if let Some((mut plate, count, valid)) = current.take() {
        plate.has_valid_filament_info = count > 0 && valid;
        plate.filament_count = count;
        plates.push(plate);
    }
}

fn open(
    element: &quick_xml::events::BytesStart<'_>,
    current: &mut Option<(SliceInfoPlate, usize, bool)>,
    plates: &mut Vec<SliceInfoPlate>,
    empty: bool,
) {
    match element.local_name().as_ref() {
        b"plate" => {
            if empty {
                plates.push(SliceInfoPlate::default());
            } else {
                *current = Some((SliceInfoPlate::default(), 0, true));
            }
        }
        b"nozzle" => {
            if let Some((plate, _, _)) = current {
                plate.has_nozzle = true;
            }
        }
        b"filament" => {
            if let Some((_, count, valid)) = current {
                *count += 1;
                let groups = attribute(element, b"group_id").unwrap_or_default();
                let text = String::from_utf8_lossy(&groups);
                let mut values: Vec<i32> = text
                    .split([' ', ','])
                    .filter(|token| !token.is_empty())
                    .filter_map(|token| token.parse().ok())
                    .collect();
                values.sort_unstable();
                values.dedup();
                if values.len() != 1 {
                    *valid = false;
                }
            }
        }
        b"metadata" => {
            if let Some((plate, _, _)) = current
                && attribute(element, b"key").as_deref() == Some(b"index")
                && let Some(value) = attribute(element, b"value")
            {
                plate.index = String::from_utf8_lossy(&value).trim().parse().ok();
            }
        }
        _ => {}
    }
}

fn attribute(element: &quick_xml::events::BytesStart<'_>, name: &[u8]) -> Option<Vec<u8>> {
    element
        .attributes()
        .flatten()
        .find(|attribute| attribute.key.local_name().as_ref() == name)
        .map(|attribute| attribute.value.into_owned())
}
