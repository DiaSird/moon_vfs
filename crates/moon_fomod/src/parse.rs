//! Reading `ModuleConfig.xml` and `info.xml`.
//!
//! Real installers bend the schema: UTF-16 files, odd capitalization, missing attributes.
//! Names compare without case and anything unknown is skipped, so an installer that MO2 or
//! Vortex accepts is accepted here too.

use roxmltree::{Document, Node, ParsingOptions};

use crate::{
    Error, Result,
    model::{Choice, ChoiceKind, ChoiceType, Condition, Config, FileEntry, FileState, Group, GroupKind, Step},
};

/// What `fomod/info.xml` says about the mod; every field may be empty.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Info {
    pub name: String,
    pub author: String,
    pub version: String,
    pub website: String,
    pub description: String,
}

/// Text of an installer file: UTF-16 with a byte order mark is common (written by FOMM's
/// editor), UTF-8 the rest; anything else is read as Latin-1 rather than refused.
pub fn decode(bytes: &[u8]) -> String {
    let utf16 = |be: bool| {
        let units: Vec<u16> = bytes[2..]
            .as_chunks::<2>()
            .0
            .iter()
            .map(|&c| if be { u16::from_be_bytes(c) } else { u16::from_le_bytes(c) })
            .collect();
        String::from_utf16_lossy(&units)
    };
    match bytes {
        [0xFF, 0xFE, ..] => utf16(false),
        [0xFE, 0xFF, ..] => utf16(true),
        [0xEF, 0xBB, 0xBF, rest @ ..] => String::from_utf8_lossy(rest).into_owned(),
        _ => String::from_utf8(bytes.to_vec()).unwrap_or_else(|_| bytes.iter().map(|&b| char::from(b)).collect()),
    }
}

fn document(text: &str) -> Result<Document<'_>> {
    let options = ParsingOptions { allow_dtd: true, ..ParsingOptions::default() };
    Document::parse_with_options(text, options).map_err(|e| Error::Xml(e.to_string()))
}

/// Parse `fomod/ModuleConfig.xml`.
///
/// # Errors
///
/// Not XML, or no `config` element.
pub fn parse_config(text: &str) -> Result<Config> {
    let doc = document(text)?;
    let root = doc.root_element();
    if !is(root, "config") {
        return Err(Error::Xml(format!("the root element is <{}>, not <config>", root.tag_name().name())));
    }
    let mut config = Config::default();
    for node in elements(root) {
        match lower(node).as_str() {
            "modulename" => config.name = text_of(node),
            "moduleimage" => config.image = attr(node, "path").map(path),
            "moduledependencies" => config.requires = Some(condition(node)),
            "requiredinstallfiles" => config.required_files = files(node),
            "installsteps" => {
                config.steps =
                    ordered(node, elements(node).filter(|n| is(*n, "installStep")).map(step).collect(), |s| &s.name);
            }
            "conditionalfileinstalls" => {
                let patterns = elements(node).filter(|n| is(*n, "patterns")).flat_map(elements);
                config.conditional = patterns
                    .filter(|n| is(*n, "pattern"))
                    .map(|p| {
                        let cond = child(p, "dependencies").map_or(Condition::All(Vec::new()), condition);
                        (cond, child(p, "files").map(files).unwrap_or_default())
                    })
                    .collect();
            }
            _ => {}
        }
    }
    Ok(config)
}

/// Parse `fomod/info.xml`.
///
/// # Errors
///
/// Not XML.
pub fn parse_info(text: &str) -> Result<Info> {
    let doc = document(text)?;
    let mut info = Info::default();
    for node in elements(doc.root_element()) {
        let value = text_of(node);
        match lower(node).as_str() {
            "name" => info.name = value,
            "author" => info.author = value,
            "version" => info.version = value,
            "website" => info.website = value,
            "description" => info.description = value,
            _ => {}
        }
    }
    Ok(info)
}

fn step(node: Node<'_, '_>) -> Step {
    let groups = child(node, "optionalFileGroups").map_or_else(Vec::new, |groups| {
        ordered(groups, elements(groups).filter(|n| is(*n, "group")).map(group).collect(), |g| &g.name)
    });
    Step {
        name: attr(node, "name").unwrap_or_default().to_owned(),
        visible: child(node, "visible").map(condition),
        groups,
    }
}

fn group(node: Node<'_, '_>) -> Group {
    let kind = match attr(node, "type").unwrap_or_default().to_ascii_lowercase().as_str() {
        "selectexactlyone" => GroupKind::ExactlyOne,
        "selectatmostone" => GroupKind::AtMostOne,
        "selectatleastone" => GroupKind::AtLeastOne,
        "selectall" => GroupKind::All,
        _ => GroupKind::Any,
    };
    let choices = child(node, "plugins").map_or_else(Vec::new, |plugins| {
        ordered(plugins, elements(plugins).filter(|n| is(*n, "plugin")).map(choice).collect(), |c| &c.name)
    });
    Group { name: attr(node, "name").unwrap_or_default().to_owned(), kind, choices }
}

fn choice(node: Node<'_, '_>) -> Choice {
    let flags = child(node, "conditionFlags").map_or_else(Vec::new, |flags| {
        elements(flags)
            .filter(|n| is(*n, "flag"))
            .map(|f| (attr(f, "name").unwrap_or_default().to_owned(), text_of(f)))
            .collect()
    });
    let kind = child(node, "typeDescriptor").map_or_else(ChoiceKind::default, |desc| {
        if let Some(fixed) = child(desc, "type") {
            return ChoiceKind::Fixed(choice_type(fixed));
        }
        let Some(dep) = child(desc, "dependencyType") else { return ChoiceKind::default() };
        let default = child(dep, "defaultType").map_or(ChoiceType::Optional, choice_type);
        let patterns = child(dep, "patterns").map_or_else(Vec::new, |patterns| {
            elements(patterns)
                .filter(|n| is(*n, "pattern"))
                .map(|p| {
                    let cond = child(p, "dependencies").map_or(Condition::All(Vec::new()), condition);
                    (cond, child(p, "type").map_or(ChoiceType::Optional, choice_type))
                })
                .collect()
        });
        ChoiceKind::Depends { default, patterns }
    });
    Choice {
        name: attr(node, "name").unwrap_or_default().to_owned(),
        description: child(node, "description").map(text_of).unwrap_or_default(),
        image: child(node, "image").and_then(|i| attr(i, "path")).map(path),
        files: child(node, "files").map(files).unwrap_or_default(),
        flags,
        kind,
    }
}

fn choice_type(node: Node<'_, '_>) -> ChoiceType {
    match attr(node, "name").unwrap_or_default().to_ascii_lowercase().as_str() {
        "required" => ChoiceType::Required,
        "recommended" => ChoiceType::Recommended,
        "notusable" => ChoiceType::NotUsable,
        "couldbeusable" => ChoiceType::CouldBeUsable,
        _ => ChoiceType::Optional,
    }
}

/// A `dependencies`-like element: an operator over its children.
fn condition(node: Node<'_, '_>) -> Condition {
    let parts: Vec<Condition> = elements(node)
        .filter_map(|n| match lower(n).as_str() {
            "flagdependency" => Some(Condition::Flag {
                name: attr(n, "flag").unwrap_or_default().to_owned(),
                value: attr(n, "value").unwrap_or_default().to_owned(),
            }),
            "filedependency" => Some(Condition::File {
                path: path(attr(n, "file").unwrap_or_default()),
                state: match attr(n, "state").unwrap_or_default().to_ascii_lowercase().as_str() {
                    "missing" => FileState::Missing,
                    "inactive" => FileState::Inactive,
                    _ => FileState::Active,
                },
            }),
            "dependencies" => Some(condition(n)),
            "gamedependency" | "fommdependency" | "fomoddependency" | "fosedependency" | "foseversion" => {
                Some(Condition::Version)
            }
            _ => None,
        })
        .collect();
    if attr(node, "operator").is_some_and(|op| op.eq_ignore_ascii_case("or")) {
        Condition::Any(parts)
    } else {
        Condition::All(parts)
    }
}

fn files(node: Node<'_, '_>) -> Vec<FileEntry> {
    elements(node)
        .filter_map(|n| {
            let folder = match lower(n).as_str() {
                "file" => false,
                "folder" => true,
                _ => return None,
            };
            let source = path(attr(n, "source")?);
            // Omitted: the same path as in the archive (the schema's rule).
            let destination = attr(n, "destination").map_or_else(|| source.clone(), path);
            let priority = attr(n, "priority").and_then(|p| p.trim().parse().ok()).unwrap_or(0);
            Some(FileEntry { source, destination, folder, priority })
        })
        .collect()
}

/// Items in the order the element's `order` attribute asks: alphabetical unless "Explicit"
/// (the schema's default is "Ascending", and MO2 follows it).
fn ordered<T>(node: Node<'_, '_>, mut items: Vec<T>, name: impl Fn(&T) -> &String) -> Vec<T> {
    match attr(node, "order").unwrap_or("Ascending").to_ascii_lowercase().as_str() {
        "explicit" => {}
        "descending" => items.sort_by_cached_key(|i| std::cmp::Reverse(name(i).to_lowercase())),
        _ => items.sort_by_cached_key(|i| name(i).to_lowercase()),
    }
    items
}

/// A path from the installer: `/`-separated, without leading or trailing separators.
fn path(raw: &str) -> String {
    raw.trim().replace('\\', "/").trim_matches('/').to_owned()
}

fn elements<'a, 'i>(node: Node<'a, 'i>) -> impl Iterator<Item = Node<'a, 'i>> {
    node.children().filter(Node::is_element)
}

fn lower(node: Node<'_, '_>) -> String {
    node.tag_name().name().to_ascii_lowercase()
}

fn is(node: Node<'_, '_>, name: &str) -> bool {
    node.tag_name().name().eq_ignore_ascii_case(name)
}

fn child<'a, 'i>(node: Node<'a, 'i>, name: &str) -> Option<Node<'a, 'i>> {
    elements(node).find(|n| is(*n, name))
}

fn attr<'a>(node: Node<'a, '_>, name: &str) -> Option<&'a str> {
    node.attributes().find(|a| a.name().eq_ignore_ascii_case(name)).map(|a| a.value())
}

fn text_of(node: Node<'_, '_>) -> String {
    node.text().unwrap_or_default().trim().to_owned()
}
