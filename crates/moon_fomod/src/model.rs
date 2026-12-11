//! The installer as data: what `ModuleConfig.xml` (FOMOD schema 5) describes, with names and
//! defaults resolved while reading so the rest never looks at XML.

/// A whole installer.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Config {
    pub name: String,
    /// Header image, relative to the archive root.
    pub image: Option<String>,
    /// Must hold before installing at all (a required master, say).
    pub requires: Option<Condition>,
    /// Installed whatever is chosen.
    pub required_files: Vec<FileEntry>,
    /// In display order.
    pub steps: Vec<Step>,
    /// Installed when their condition holds after the last step (patches for chosen options).
    pub conditional: Vec<(Condition, Vec<FileEntry>)>,
}

/// A page of the wizard.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Step {
    pub name: String,
    /// The page is skipped unless this holds (flags set on earlier pages, installed plugins).
    pub visible: Option<Condition>,
    pub groups: Vec<Group>,
}

/// A titled set of options with a selection rule.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Group {
    pub name: String,
    pub kind: GroupKind,
    pub choices: Vec<Choice>,
}

/// How many choices of a group may be chosen.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum GroupKind {
    /// Radio buttons.
    ExactlyOne,
    /// Radio buttons with "none" allowed.
    AtMostOne,
    AtLeastOne,
    /// Every option, fixed.
    All,
    /// Check boxes.
    #[default]
    Any,
}

/// One option ("plugin" in the schema; renamed: a plugin here means an `.esp`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Choice {
    pub name: String,
    pub description: String,
    pub image: Option<String>,
    pub files: Vec<FileEntry>,
    /// Flags set while this option is chosen: `(name, value)`.
    pub flags: Vec<(String, String)>,
    pub kind: ChoiceKind,
}

/// How an option is offered; may depend on conditions.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ChoiceKind {
    Fixed(ChoiceType),
    /// The first pattern whose condition holds, else the default.
    Depends {
        default: ChoiceType,
        patterns: Vec<(Condition, ChoiceType)>,
    },
}

impl Default for ChoiceKind {
    fn default() -> Self {
        Self::Fixed(ChoiceType::Optional)
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum ChoiceType {
    /// Chosen and cannot be cleared.
    Required,
    /// Chosen at first.
    Recommended,
    #[default]
    Optional,
    /// Cannot be chosen.
    NotUsable,
    /// May work: offered unchosen, with a warning.
    CouldBeUsable,
}

/// A file or folder to copy from the archive into the mod.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct FileEntry {
    /// Relative to the archive root, `/`-separated.
    pub source: String,
    /// Relative to the mod root; for a file, the full path of the copy.
    pub destination: String,
    pub folder: bool,
    /// Among files going to the same place, the higher priority wins.
    pub priority: i32,
}

/// A test on the flags set so far and on the user's installed plugins.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Condition {
    All(Vec<Self>),
    Any(Vec<Self>),
    Flag {
        name: String,
        value: String,
    },
    File {
        path: String,
        state: FileState,
    },
    /// Game, script extender or manager versions: not checked, always true (MO2 also lets
    /// them pass when it cannot tell).
    Version,
}

/// A plugin's state in the user's load order.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FileState {
    Missing,
    Inactive,
    Active,
}
