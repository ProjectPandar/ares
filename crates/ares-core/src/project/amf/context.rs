use std::collections::{BTreeMap, BTreeSet};

use super::{
    AmfLoadError, AmfRead,
    instance::{Field, Instance},
    model::{Document, InstanceEntry, Object, Volume, compactify},
    parse_error,
    xml::{attr, c_atof, c_atoi},
};
use crate::ProjectVolume;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Node {
    Unknown,
    Amf,
    Material,
    Object,
    Mesh,
    Vertices,
    Vertex,
    Coordinates,
    Coordinate(usize),
    Volume,
    Triangle,
    Face(usize),
    Metadata,
    Constellation,
    Instance,
    Field(Field),
    Scale,
    Printable,
}

pub(super) struct Context<'a> {
    filename: &'a str,
    path: Vec<Node>,
    values: [String; 5],
    vertices: Vec<[f32; 3]>,
    volume: Option<Volume>,
    objects: Vec<Object>,
    materials: BTreeSet<String>,
    instances: BTreeMap<String, InstanceEntry>,
    current_object: Option<usize>,
    current_instance: Option<(String, usize)>,
    use_inches: bool,
    add_default_instances: bool,
    line: usize,
}

impl<'a> Context<'a> {
    pub(super) fn new(filename: &'a str, add_default_instances: bool) -> Self {
        Self {
            filename,
            path: Vec::new(),
            values: std::array::from_fn(|_| String::new()),
            vertices: Vec::new(),
            volume: None,
            objects: Vec::new(),
            materials: BTreeSet::new(),
            instances: BTreeMap::new(),
            current_object: None,
            current_instance: None,
            use_inches: false,
            add_default_instances,
            line: 1,
        }
    }

    pub(super) fn set_line(&mut self, line: usize) {
        self.line = line;
    }

    fn fail(&self) -> AmfLoadError {
        parse_error(self.line, "Parse AMF file failed")
    }

    pub(super) fn finish(self) -> AmfRead {
        Document {
            objects: self.objects,
            materials: self.materials.len(),
            instances: self.instances,
            use_inches: self.use_inches,
        }
        .into_objects(self.filename, self.add_default_instances)
    }

    pub(super) fn start_element(
        &mut self,
        name: &[u8],
        attrs: &[(Vec<u8>, String)],
    ) -> Result<(), AmfLoadError> {
        let node = match self.path.len() {
            0 => {
                if name != b"amf" {
                    return Err(self.fail());
                }
                self.use_inches = attr(attrs, b"unit") == Some("inch");
                Node::Amf
            }
            1 => match name {
                b"metadata" => match attr(attrs, b"type") {
                    Some(kind) => {
                        self.values[0] = kind.to_owned();
                        Node::Metadata
                    }
                    None => Node::Unknown,
                },
                b"material" => {
                    // `Format/AMF.cpp:296`, `Model.cpp:783-790`: unique material IDs allocate a
                    // `ModelMaterial` (missing `id` defaults to `"_"`).
                    self.materials
                        .insert(attr(attrs, b"id").unwrap_or("_").to_owned());
                    Node::Material
                }
                b"object" => {
                    let id = attr(attrs, b"id").ok_or_else(|| self.fail())?;
                    if self.current_object.is_some() {
                        return Err(self.fail());
                    }
                    let index = self.objects.len();
                    self.objects.push(Object {
                        name: String::new(),
                        volumes: Vec::new(),
                    });
                    self.instances.entry(id.to_owned()).or_default().idx = index as i32;
                    self.current_object = Some(index);
                    Node::Object
                }
                b"constellation" => Node::Constellation,
                _ => Node::Unknown,
            },
            2 => match name {
                b"metadata"
                    if matches!(self.path.get(1), Some(Node::Material) | Some(Node::Object)) =>
                {
                    let kind = attr(attrs, b"type").ok_or_else(|| self.fail())?;
                    self.values[0] = kind.to_owned();
                    Node::Metadata
                }
                b"mesh" if self.path.get(1) == Some(&Node::Object) => Node::Mesh,
                b"instance" => {
                    if self.path.get(1) != Some(&Node::Constellation) {
                        return Err(self.fail());
                    }
                    let id = attr(attrs, b"objectid").ok_or_else(|| self.fail())?;
                    let entry = self.instances.entry(id.to_owned()).or_default();
                    entry.instances.push(Instance::default());
                    let index = entry.instances.len() - 1;
                    self.current_instance = Some((id.to_owned(), index));
                    Node::Instance
                }
                _ => Node::Unknown,
            },
            3 => match (self.path.get(2), name) {
                (Some(Node::Mesh), b"vertices") if self.current_object.is_some() => Node::Vertices,
                (Some(Node::Mesh), b"volume") if self.current_object.is_some() => {
                    if self.volume.is_some() {
                        return Err(self.fail());
                    }
                    self.volume = Some(Volume {
                        name: String::new(),
                        facets: Vec::new(),
                    });
                    Node::Volume
                }
                (Some(Node::Mesh), _) => {
                    if self.current_object.is_none() {
                        return Err(self.fail());
                    }
                    Node::Unknown
                }
                (Some(Node::Instance), _) => {
                    if self.current_instance.is_none() {
                        return Err(self.fail());
                    }
                    field_node(name).unwrap_or(Node::Unknown)
                }
                _ => Node::Unknown,
            },
            4 => match self.path.get(3) {
                Some(Node::Vertices) if name == b"vertex" => Node::Vertex,
                Some(Node::Volume) if name == b"metadata" => {
                    let kind = attr(attrs, b"type").ok_or_else(|| self.fail())?;
                    self.values[0] = kind.to_owned();
                    Node::Metadata
                }
                Some(Node::Volume) if name == b"triangle" => Node::Triangle,
                _ => Node::Unknown,
            },
            5 => match (name, self.path.get(4)) {
                (b"coordinates", Some(Node::Vertex)) => Node::Coordinates,
                (b"v1", Some(Node::Triangle)) => Node::Face(0),
                (b"v2", Some(Node::Triangle)) => Node::Face(1),
                (b"v3", Some(Node::Triangle)) => Node::Face(2),
                (b"coordinates" | b"v1" | b"v2" | b"v3", _) => return Err(self.fail()),
                _ => Node::Unknown,
            },
            6 => match (name, self.path.get(5)) {
                (b"x", Some(Node::Coordinates)) => Node::Coordinate(0),
                (b"y", Some(Node::Coordinates)) => Node::Coordinate(1),
                (b"z", Some(Node::Coordinates)) => Node::Coordinate(2),
                (b"x" | b"y" | b"z", _) => return Err(self.fail()),
                _ => Node::Unknown,
            },
            _ => Node::Unknown,
        };
        self.path.push(node);
        Ok(())
    }

    pub(super) fn characters(&mut self, text: &str) {
        let last = self.path.last().copied();
        match last {
            Some(Node::Metadata) => self.values[1].push_str(text),
            Some(Node::Field(_) | Node::Scale | Node::Printable) if self.path.len() == 4 => {
                self.values[0].push_str(text);
            }
            Some(Node::Face(index)) if self.path.len() == 6 => {
                self.values[index].push_str(text);
            }
            Some(Node::Coordinate(index)) if self.path.len() == 7 => {
                self.values[index].push_str(text);
            }
            _ => {}
        }
    }

    pub(super) fn end_element(&mut self) -> Result<(), AmfLoadError> {
        let Some(node) = self.path.last().copied() else {
            return Err(self.fail());
        };
        match node {
            Node::Field(field) => {
                let value = c_atof(&self.values[0]) as f32;
                self.values[0].clear();
                self.current_instance_mut()?.mark(field, value);
            }
            Node::Scale => {
                let value = c_atof(&self.values[0]) as f32;
                self.values[0].clear();
                let instance = self.current_instance_mut()?;
                instance.mark(Field::ScaleX, value);
                instance.mark(Field::ScaleY, value);
                instance.mark(Field::ScaleZ, value);
            }
            Node::Printable => {
                let printable = c_atoi(&self.values[0]) != 0;
                self.values[0].clear();
                self.current_instance_mut()?.printable = printable;
            }
            Node::Vertex => {
                if self.current_object.is_none() {
                    return Err(self.fail());
                }
                self.vertices.push([
                    c_atof(&self.values[0]) as f32,
                    c_atof(&self.values[1]) as f32,
                    c_atof(&self.values[2]) as f32,
                ]);
                for value in &mut self.values[..3] {
                    value.clear();
                }
            }
            Node::Triangle => {
                let fail = self.fail();
                let volume = self.volume.as_mut().ok_or(fail)?;
                volume.facets.push([
                    c_atoi(&self.values[0]),
                    c_atoi(&self.values[1]),
                    c_atoi(&self.values[2]),
                ]);
                for value in &mut self.values[..3] {
                    value.clear();
                }
            }
            Node::Volume => self.finish_volume()?,
            Node::Object => {
                self.vertices.clear();
                self.current_object = None;
            }
            Node::Instance => self.current_instance = None,
            Node::Metadata => {
                if self.path.len() == 3
                    && self.path.get(1) == Some(&Node::Object)
                    && self.values[0] == "name"
                    && let Some(index) = self.current_object
                {
                    self.objects[index].name = std::mem::take(&mut self.values[1]);
                } else if self.path.len() == 5
                    && self.path.get(3) == Some(&Node::Volume)
                    && self.values[0] == "name"
                    && let Some(volume) = self.volume.as_mut()
                {
                    volume.name = std::mem::take(&mut self.values[1]);
                }
                self.values[0].clear();
                self.values[1].clear();
            }
            _ => {}
        }
        self.path.pop();
        Ok(())
    }

    fn current_instance_mut(&mut self) -> Result<&mut Instance, AmfLoadError> {
        let (id, index) = self.current_instance.clone().ok_or_else(|| self.fail())?;
        let fail = self.fail();
        self.instances
            .get_mut(&id)
            .and_then(|entry| entry.instances.get_mut(index))
            .ok_or(fail)
    }

    fn finish_volume(&mut self) -> Result<(), AmfLoadError> {
        let fail = self.fail();
        let volume = self.volume.take().ok_or(fail)?;
        if volume.facets.is_empty() {
            return Err(parse_error(self.line, "Found an empty triangle mesh"));
        }
        let mut min_id = volume.facets[0][0];
        let mut max_id = min_id;
        for &id in volume.facets.iter().flatten() {
            if id < 0 || id as usize >= self.vertices.len() {
                return Err(parse_error(self.line, "Found a malformed triangle mesh"));
            }
            min_id = min_id.min(id);
            max_id = max_id.max(id);
        }
        let mut vertices = self.vertices[min_id as usize..=max_id as usize].to_vec();
        let mut triangles: Vec<[u32; 3]> = volume
            .facets
            .iter()
            .map(|face| {
                [
                    (face[0] - min_id) as u32,
                    (face[1] - min_id) as u32,
                    (face[2] - min_id) as u32,
                ]
            })
            .collect();
        compactify(&mut vertices, &mut triangles);
        super::super::indexed_winding::flip_if_negative(&vertices, &mut triangles, |index| {
            index as usize
        });
        let loaded_volume = crate::its_volume::its_volume(&vertices, triangles.iter().copied());
        let object_index = self.current_object.ok_or_else(|| self.fail())?;
        let mut built = ProjectVolume::indexed_model_part_named(
            vertices,
            triangles,
            self.filename,
            &volume.name,
            0,
        );
        built.set_stats_volume(loaded_volume);
        built.use_centered_convex_hull();
        let matrix = built.transform().to_column_major();
        built.source_provenance.offset = [Some(matrix[12]), Some(matrix[13]), Some(matrix[14])];
        let fail = self.fail();
        let object = self.objects.get_mut(object_index).ok_or(fail)?;
        built.source_provenance.input_file = self.filename.to_owned();
        built.source_provenance.object_index = object_index as i32;
        built.source_provenance.volume_index = object.volumes.len() as i32;
        object.volumes.push(built);
        Ok(())
    }
}

fn field_node(name: &[u8]) -> Option<Node> {
    Some(match name {
        b"deltax" => Node::Field(Field::DeltaX),
        b"deltay" => Node::Field(Field::DeltaY),
        b"deltaz" => Node::Field(Field::DeltaZ),
        b"rx" => Node::Field(Field::Rx),
        b"ry" => Node::Field(Field::Ry),
        b"rz" => Node::Field(Field::Rz),
        b"scalex" => Node::Field(Field::ScaleX),
        b"scaley" => Node::Field(Field::ScaleY),
        b"scalez" => Node::Field(Field::ScaleZ),
        b"scale" => Node::Scale,
        b"mirrorx" => Node::Field(Field::MirrorX),
        b"mirrory" => Node::Field(Field::MirrorY),
        b"mirrorz" => Node::Field(Field::MirrorZ),
        b"printable" => Node::Printable,
        _ => return None,
    })
}
