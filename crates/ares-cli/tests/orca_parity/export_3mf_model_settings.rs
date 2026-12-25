use quick_xml::{
    Reader,
    events::{BytesStart, Event},
};

pub(crate) fn object_record_permutation(name: &str, left: &[u8], right: &[u8]) -> bool {
    name == "Metadata/model_settings.config"
        && model_settings_parts(left)
            .zip(model_settings_parts(right))
            .is_some_and(|(left, right)| left == right)
}

#[derive(PartialEq, Eq)]
struct ModelSettingsParts<'a> {
    records: Vec<&'a [u8]>,
    assemble_groups: Vec<(Vec<u8>, Vec<&'a [u8]>)>,
    outside: Vec<&'a [u8]>,
}

fn attr_value(tag: &BytesStart<'_>, key: &[u8]) -> Option<Vec<u8>> {
    tag.attributes().find_map(|attr| {
        attr.ok()
            .filter(|a| a.key.as_ref() == key)
            .map(|a| a.value.into_owned())
    })
}

fn push_assemble_item<'a>(
    groups: &mut Vec<(Vec<u8>, Vec<&'a [u8]>)>,
    object_order: &[Vec<u8>],
    last_pos: &mut Option<usize>,
    object_id: Vec<u8>,
    item: &'a [u8],
) -> Option<()> {
    if let Some((_, items)) = groups.last_mut().filter(|(id, _)| *id == object_id) {
        items.push(item);
        return Some(());
    }
    let pos = object_order.iter().position(|id| *id == object_id)?;
    if last_pos.is_some_and(|prev| pos <= prev) {
        return None;
    }
    *last_pos = Some(pos);
    groups.push((object_id, vec![item]));
    Some(())
}

fn model_settings_parts(bytes: &[u8]) -> Option<ModelSettingsParts<'_>> {
    // bbs_3mf.cpp:6218,8306,8620: Native iterates complete object records and their
    // assemble_item groups in the same ObjectToObjectDataMap pointer order.
    let mut reader = Reader::from_reader(bytes);
    let mut records = Vec::new();
    let mut object_order = Vec::new();
    let mut assemble_groups: Vec<(Vec<u8>, Vec<&[u8]>)> = Vec::new();
    let mut outside = Vec::new();
    let mut saw_config = false;
    let mut saw_assemble = false;
    let mut in_assemble = false;
    let mut depth = 0usize;
    let mut start = None;
    let mut last_end = 0;
    let mut last_assemble_pos: Option<usize> = None;
    loop {
        let offset = reader.buffer_position() as usize;
        match (depth, reader.read_event().ok()?) {
            (0, Event::Start(tag)) if !saw_config && tag.name().as_ref() == b"config" => {
                saw_config = true;
                depth = 1;
            }
            (0, Event::Start(_)) => return None,
            (1, Event::Start(tag)) if tag.name().as_ref() == b"object" => {
                object_order.push(attr_value(&tag, b"id")?);
                start = Some(offset);
                depth = 2;
            }
            (1, Event::Start(tag)) if !saw_assemble && tag.name().as_ref() == b"assemble" => {
                saw_assemble = true;
                in_assemble = true;
                depth = 2;
            }
            (2, Event::Empty(tag)) if in_assemble && tag.name().as_ref() == b"assemble_item" => {
                let object_id = attr_value(&tag, b"object_id")?;
                let gap = &bytes[last_end..offset];
                if !assemble_groups.is_empty() && !gap.iter().all(u8::is_ascii_whitespace) {
                    return None;
                }
                let end = reader.buffer_position() as usize;
                outside.push(gap);
                push_assemble_item(
                    &mut assemble_groups,
                    &object_order,
                    &mut last_assemble_pos,
                    object_id,
                    &bytes[offset..end],
                )?;
                last_end = end;
            }
            (_, Event::Start(_)) => depth += 1,
            (2, Event::End(_)) if start.is_some() => {
                let start = start.take()?;
                let gap = &bytes[last_end..start];
                if !records.is_empty() && !gap.iter().all(u8::is_ascii_whitespace) {
                    return None;
                }
                let end = reader.buffer_position() as usize;
                outside.push(gap);
                records.push(&bytes[start..end]);
                last_end = end;
                depth = 1;
            }
            (2, Event::End(_)) if in_assemble => {
                in_assemble = false;
                depth = 1;
            }
            (_, Event::End(_)) => depth = depth.checked_sub(1)?,
            (_, Event::Eof) => break,
            _ => {}
        }
    }
    if depth != 0 || records.len() < 2 {
        return None;
    }
    outside.push(&bytes[last_end..]);
    records.sort_unstable();
    assemble_groups.sort_unstable_by(|a, b| a.0.cmp(&b.0));
    Some(ModelSettingsParts {
        records,
        assemble_groups,
        outside,
    })
}
