pub mod entries;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HelpCategory {
    Normal,
    Insert,
    Visual,
    Command,
    Formula,
    Mouse,
}

impl HelpCategory {
    pub fn label(&self) -> &'static str {
        match self {
            HelpCategory::Normal => "NORMAL MODE",
            HelpCategory::Insert => "INSERT MODE",
            HelpCategory::Visual => "VISUAL MODE",
            HelpCategory::Command => "COMMANDS",
            HelpCategory::Formula => "FORMULAS",
            HelpCategory::Mouse => "MOUSE",
        }
    }
}

#[derive(Debug)]
pub struct HelpEntry {
    pub tags: &'static [&'static str],
    pub category: HelpCategory,
    pub summary: &'static str,
    pub detail: &'static str,
}

pub struct HelpRegistry {
    entries: Vec<&'static HelpEntry>,
}

impl Default for HelpRegistry {
    fn default() -> Self {
        Self::new()
    }
}

impl HelpRegistry {
    /// Build a registry with the help entries defined in this crate.
    ///
    /// Normal-mode keybindings are not included: their entries live next to
    /// the bindings in the front end's keymap. Use [`HelpRegistry::with_keymap`]
    /// to add them.
    pub fn new() -> Self {
        use entries::*;
        Self::from_entries(&[
            INSERT_ENTRIES,
            VISUAL_ENTRIES,
            COMMAND_ENTRIES,
            FORMULA_ENTRIES,
            MOUSE_ENTRIES,
        ])
    }

    /// Build the full registry: the front end's keymap entries, followed by
    /// the entries defined in this crate. Keymap entries come first so that
    /// they win tag lookups.
    pub fn with_keymap(keymap: impl IntoIterator<Item = &'static HelpEntry>) -> Self {
        let mut entries: Vec<&'static HelpEntry> = keymap.into_iter().collect();
        entries.extend(Self::new().entries);
        HelpRegistry { entries }
    }

    /// Build a registry from multiple static entry slices (one per module).
    pub fn from_entries(slices: &[&'static [HelpEntry]]) -> Self {
        let mut entries = Vec::new();
        for slice in slices {
            for entry in *slice {
                entries.push(entry);
            }
        }
        HelpRegistry { entries }
    }

    /// Find an exact tag first, then fall back to a case-insensitive match.
    pub fn find(&self, tag: &str) -> Option<&'static HelpEntry> {
        if let Some(entry) = self.entries.iter().find(|entry| entry.tags.contains(&tag)) {
            return Some(entry);
        }
        let tag_lower = tag.to_lowercase();
        for entry in &self.entries {
            for t in entry.tags {
                if t.to_lowercase() == tag_lower {
                    return Some(entry);
                }
            }
        }
        None
    }

    /// Return all entries in a given category, in registration order.
    pub fn by_category(&self, category: HelpCategory) -> Vec<&'static HelpEntry> {
        self.entries
            .iter()
            .copied()
            .filter(|e| e.category == category)
            .collect()
    }

    /// Return all categories that have at least one entry, in display order.
    pub fn categories(&self) -> Vec<HelpCategory> {
        use HelpCategory::*;
        let order = [Normal, Insert, Visual, Command, Formula, Mouse];
        order
            .iter()
            .copied()
            .filter(|cat| self.entries.iter().any(|e| e.category == *cat))
            .collect()
    }

    /// Return all entries in display order (grouped by category).
    pub fn all_entries(&self) -> &[&'static HelpEntry] {
        &self.entries
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    static TEST_ENTRIES: &[HelpEntry] = &[
        HelpEntry {
            tags: &["h"],
            category: HelpCategory::Normal,
            summary: "Move cursor left",
            detail: "Move the cursor one column to the left.",
        },
        HelpEntry {
            tags: &[":w", ":write"],
            category: HelpCategory::Command,
            summary: "Save file",
            detail: "Write the current sheet to disk.",
        },
    ];

    #[test]
    fn find_by_tag() {
        let registry = HelpRegistry::from_entries(&[TEST_ENTRIES]);
        let entry = registry.find("h").unwrap();
        assert_eq!(entry.summary, "Move cursor left");
    }

    #[test]
    fn find_by_alias_tag() {
        let registry = HelpRegistry::from_entries(&[TEST_ENTRIES]);
        let entry = registry.find(":write").unwrap();
        assert_eq!(entry.summary, "Save file");
    }

    #[test]
    fn find_case_insensitive() {
        let registry = HelpRegistry::from_entries(&[TEST_ENTRIES]);
        let entry = registry.find("H").unwrap();
        assert_eq!(entry.summary, "Move cursor left");
    }

    #[test]
    fn exact_keybinding_case_takes_precedence() {
        let registry = HelpRegistry::new();
        assert_eq!(registry.find("y-visual").unwrap().summary, "Yank selection");
        assert_eq!(
            registry.find("Y-visual").unwrap().summary,
            "Fill selection from anchor cell"
        );
        assert_eq!(
            registry.find("fill").unwrap().summary,
            "Fill selection from anchor cell"
        );
    }

    #[test]
    fn find_not_found() {
        let registry = HelpRegistry::from_entries(&[TEST_ENTRIES]);
        assert!(registry.find("zzz").is_none());
    }

    #[test]
    fn by_category() {
        let registry = HelpRegistry::from_entries(&[TEST_ENTRIES]);
        let normals = registry.by_category(HelpCategory::Normal);
        assert_eq!(normals.len(), 1);
        assert_eq!(normals[0].tags[0], "h");
    }

    #[test]
    fn with_keymap_puts_keymap_entries_first() {
        static KEYMAP: HelpEntry = HelpEntry {
            tags: &["Esc"],
            category: HelpCategory::Normal,
            summary: "Keymap Esc",
            detail: "",
        };
        let registry = HelpRegistry::with_keymap([&KEYMAP]);
        assert_eq!(registry.find("Esc").unwrap().summary, "Keymap Esc");
        assert!(registry.find(":w").is_some(), "built-in entries kept");
        assert_eq!(registry.categories()[0], HelpCategory::Normal);
    }

    #[test]
    fn full_registry_has_expected_tags() {
        let registry = HelpRegistry::new();
        assert!(registry.find(":w").is_some(), "missing :w");
        assert!(registry.find(":help").is_some(), "missing :help");
        assert!(registry.find("SUM").is_some(), "missing SUM");
        assert!(registry.find("IF").is_some(), "missing IF");
        assert!(registry.find("Esc").is_some(), "missing Esc");
        assert!(registry.find("v-visual").is_some(), "missing v-visual");
        assert!(
            registry.find(":set delimiter").is_some(),
            "missing :set delimiter"
        );
        assert!(registry.find("mouse").is_some(), "missing mouse");
        assert!(
            registry.find("mouse-click").is_some(),
            "missing mouse-click"
        );
        assert!(
            registry.find("mouse-scroll").is_some(),
            "missing mouse-scroll"
        );
        assert!(registry.find("mouse-drag").is_some(), "missing mouse-drag");
        assert!(
            registry.find("mouse-double-click").is_some(),
            "missing mouse-double-click"
        );
        assert!(
            registry.find("mouse-bypass").is_some(),
            "missing mouse-bypass"
        );
        assert!(registry.find(":set width").is_some(), "missing :set width");
        assert!(
            registry.find(":set width=auto").is_some(),
            "missing :set width=auto"
        );
        assert!(
            registry.find("mouse-resize").is_some(),
            "missing mouse-resize"
        );
    }
}
