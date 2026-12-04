use std::collections::BTreeMap;
use std::path::Path;

use quick_xml::{
    Decoder, Reader,
    events::{BytesStart, Event},
};

use crate::v2::ImportError;

#[derive(Debug)]
pub(super) struct Tag {
    pub name: String,
    pub attributes: BTreeMap<String, String>,
    pub children: Vec<Self>,
}

impl Tag {
    pub fn attr(&self, name: &str) -> Option<&str> {
        self.attributes.get(name).map(String::as_str)
    }

    pub fn required_attr(&self, object: &str, name: &str) -> Result<&str, ImportError> {
        self.attr(name)
            .filter(|s| !s.trim().is_empty())
            .ok_or_else(|| ImportError::new(object, name, "required XML attribute"))
    }

    pub fn child(&self, object: &str, name: &str) -> Result<Option<&Self>, ImportError> {
        let mut children = self.children.iter().filter(|tag| tag.name == name);
        let first = children.next();
        if children.next().is_some() {
            return Err(ImportError::new(object, name, "duplicate XML field"));
        }
        Ok(first)
    }

    pub fn required_child(&self, object: &str, name: &str) -> Result<&Self, ImportError> {
        self.child(object, name)?
            .ok_or_else(|| ImportError::new(object, name, "required XML field"))
    }
}

pub(super) fn read(path: &Path) -> Result<String, ImportError> {
    std::fs::read_to_string(path)
        .map_err(|error| ImportError::new(&path.display().to_string(), "file", error.to_string()))
}

pub(super) fn parse(text: &str, expected: &str) -> Result<Tag, ImportError> {
    let mut reader = Reader::from_str(text);
    reader.config_mut().trim_text(true);
    let mut stack = Vec::new();
    let mut root = None;
    loop {
        let event = reader
            .read_event()
            .map_err(|error| ImportError::new(expected, "xml", error.to_string()))?;
        match event {
            Event::Start(event) => stack.push(tag(&event, reader.decoder(), expected)?),
            Event::Empty(event) => insert(
                tag(&event, reader.decoder(), expected)?,
                &mut stack,
                &mut root,
                expected,
            )?,
            Event::End(_) => {
                let closed = stack
                    .pop()
                    .ok_or_else(|| ImportError::new(expected, "xml", "unexpected closing tag"))?;
                insert(closed, &mut stack, &mut root, expected)?;
            }
            Event::DocType(_) => {
                return Err(ImportError::new(expected, "xml", "DOCTYPE is unsupported"));
            }
            Event::Eof => break,
            _ => {}
        }
    }
    if !stack.is_empty() {
        return Err(ImportError::new(expected, "xml", "unclosed XML element"));
    }
    match root {
        Some(root) if root.name == expected => Ok(root),
        Some(root) => Err(ImportError::new(
            expected,
            "xml",
            format!("unexpected root {}", root.name),
        )),
        None => Err(ImportError::new(expected, "xml", "XML document is empty")),
    }
}

fn tag(event: &BytesStart<'_>, decoder: Decoder, object: &str) -> Result<Tag, ImportError> {
    let xml_error =
        |error: &dyn std::fmt::Display| ImportError::new(object, "xml", error.to_string());
    let local_name = event.local_name();
    let name = decoder
        .decode(local_name.as_ref())
        .map_err(|error| xml_error(&error))?
        .into_owned();
    let mut attributes = BTreeMap::new();
    for item in event.attributes() {
        let attr = item.map_err(|error| xml_error(&error))?;
        let key = decoder
            .decode(attr.key.as_ref())
            .map_err(|error| xml_error(&error))?
            .into_owned();
        let value = attr
            .decode_and_unescape_value(decoder)
            .map_err(|error| xml_error(&error))?
            .into_owned();
        attributes.insert(key, value);
    }
    Ok(Tag {
        name,
        attributes,
        children: Vec::new(),
    })
}

fn insert(
    tag: Tag,
    stack: &mut [Tag],
    root: &mut Option<Tag>,
    object: &str,
) -> Result<(), ImportError> {
    if let Some(parent) = stack.last_mut() {
        parent.children.push(tag);
    } else if root.replace(tag).is_some() {
        return Err(ImportError::new(object, "xml", "multiple root elements"));
    }
    Ok(())
}
