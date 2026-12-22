//! Literal, repository-relative writes. Conflicts are conservative even when
//! the checkout and the worktree live on differently cased filesystems.
use caseless::Caseless;
use unicode_normalization::UnicodeNormalization;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Scope {
    path: String,
    folded: String,
    subtree: bool,
}

fn component(s: &str) -> bool {
    let lower = s.to_ascii_lowercase();
    !s.is_empty()
        && !s.ends_with(['.', ' '])
        && !matches!(lower.as_str(), ".git" | "git~1" | ".gitmodules")
        && !s.contains(['\\', ':', '*', '?', '[', ']'])
        && !s.chars().any(|c|c.is_control() || matches!(c,
            '\u{200b}'..='\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2060}'..='\u{206f}' | '\u{feff}'))
}

fn below(path: &str, parent: &str) -> bool {
    path.strip_prefix(parent)
        .is_some_and(|rest| rest.starts_with('/'))
}

impl Scope {
    pub fn parse(raw: &str) -> Option<Self> {
        let base = raw.strip_suffix('/').unwrap_or(raw);
        if raw.len() > 4096 || !base.split('/').all(component) {
            return None;
        }
        let path = base.nfc().collect();
        let folded = base.nfd().default_case_fold().nfd().collect();
        Some(Self {
            path,
            folded,
            subtree: raw.ends_with('/'),
        })
    }

    pub fn path(&self) -> &str {
        &self.path
    }
    pub fn key(&self) -> &str {
        &self.folded
    }
    pub fn subtree(&self) -> bool {
        self.subtree
    }

    /// An ancestor file and a child cannot coexist even for two literal claims.
    pub fn conflicts(&self, other: &Self) -> bool {
        self.folded == other.folded
            || below(&self.folded, &other.folded)
            || below(&other.folded, &self.folded)
    }

    /// A conflict is not a grant. Only a trailing slash grants descendants.
    pub fn permits(&self, file: &Self, case_sensitive: bool) -> bool {
        if file.subtree {
            return false;
        }
        let (path, parent) = if case_sensitive {
            (&file.path, &self.path)
        } else {
            (&file.folded, &self.folded)
        };
        if self.subtree {
            below(path, parent)
        } else {
            path == parent
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn scope(path: &str) -> Scope {
        Scope::parse(path).unwrap()
    }

    #[test]
    fn boundary_is_a_component_and_claims_do_not_expand_authority() {
        let parent = scope("src/cart/");
        let nested = scope("src/cart/row.ts");
        assert!(parent.conflicts(&nested) && nested.conflicts(&parent));
        assert!(parent.permits(&nested, true));
        assert!(scope("src/cart").conflicts(&nested));
        assert!(!scope("src/cart").permits(&nested, true));
        assert!(!parent.permits(&scope("src/cart"), true));
        assert!(!parent.conflicts(&scope("src/cart2/")));
    }
    #[test]
    fn aliases_collide_without_losing_case_sensitive_identity() {
        let a = scope("CAFÉ/Straße/");
        let b = scope("cafe\u{301}/STRASSE/main.ts");
        assert!(a.conflicts(&b));
        assert!(!a.permits(&b, true));
        assert!(a.permits(&b, false));
        assert!(scope("café").permits(&scope("cafe\u{301}"), true));
    }
    #[test]
    fn rejects_ambiguous_and_special_names() {
        for path in [
            "",
            ".",
            "/",
            "a//",
            "a/../b",
            "../.git",
            "s/.GiT/x",
            "a/.g\u{200c}it/x",
            "C:/dir",
            "a\\b",
            "a/.",
            "a//b",
            "foo*",
            "a[b]",
            "a?",
            "name\0",
            "tree/.gitmodules",
            "f/./",
            "a\n",
        ] {
            assert!(Scope::parse(path).is_none(), "{path:?}");
        }
    }
}
