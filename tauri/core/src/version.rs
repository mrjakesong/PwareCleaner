//! Version numbers compared as Sparkle compares them (port of
//! Logic/AppsUpdater/VersionComparison.swift), for Homebrew and for the updates of apps.
//!
//! A version is cut into components separated by punctuation or spaces ("1.2b-3" is
//! [1, 2b, 3]); each component is a run of numbers and letters. Numbers compare as numbers,
//! letters as text, a letter comes before a number ("1.2A" < "1.2.2"), and missing trailing
//! zeros do not count ("1.2" = "1.2.0").
//!
//! The Swift version read a "-" or "+" before digits as the sign of a number ("2-4" was the
//! component [2, -4]): here they separate components, as in Sparkle.

use std::cmp::Ordering;

#[derive(Debug, Clone, PartialEq, Eq)]
enum Atom {
    Number(u64),
    Text(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum Segment {
    Separator(String),
    Component(Vec<Atom>),
}

impl Segment {
    /// The component as written, without its separators.
    fn plain(&self) -> Option<String> {
        match self {
            Segment::Separator(_) => None,
            Segment::Component(atoms) => Some(
                atoms
                    .iter()
                    .map(|a| match a {
                        Atom::Number(n) => n.to_string(),
                        Atom::Text(t) => t.clone(),
                    })
                    .collect(),
            ),
        }
    }
}

fn is_separator(c: char) -> bool {
    c.is_whitespace() || c.is_ascii_punctuation() || (!c.is_alphanumeric() && !c.is_ascii())
}

fn segments(text: &str) -> Vec<Segment> {
    let mut segments = Vec::new();
    let mut atoms = Vec::new();
    let chars: Vec<char> = text.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        if c.is_ascii_digit() {
            let start = i;
            while i < chars.len() && chars[i].is_ascii_digit() {
                i += 1;
            }
            let digits: String = chars[start..i].iter().collect();
            atoms.push(Atom::Number(digits.parse().unwrap_or(u64::MAX)));
        } else if is_separator(c) {
            let start = i;
            while i < chars.len() && is_separator(chars[i]) {
                i += 1;
            }
            segments.push(Segment::Component(std::mem::take(&mut atoms)));
            segments.push(Segment::Separator(chars[start..i].iter().collect()));
        } else {
            let start = i;
            while i < chars.len() && !chars[i].is_ascii_digit() && !is_separator(chars[i]) {
                i += 1;
            }
            atoms.push(Atom::Text(chars[start..i].iter().collect()));
        }
    }
    if !atoms.is_empty() {
        segments.push(Segment::Component(atoms));
    }
    segments
}

fn joined(segments: &[Segment]) -> Option<String> {
    let text: String = segments
        .iter()
        .map(|s| match s {
            Segment::Separator(c) => c.clone(),
            Segment::Component(_) => s.plain().unwrap_or_default(),
        })
        .collect();
    (!text.is_empty()).then_some(text)
}

/// A version number and a build number, either of which may be missing.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Version {
    pub number: Option<String>,
    pub build: Option<String>,
}

impl Version {
    pub fn new(number: Option<&str>, build: Option<&str>) -> Version {
        Version { number: number.map(str::to_string), build: build.map(str::to_string) }
    }

    /// A version number alone.
    pub fn of(number: &str) -> Version {
        Version::new(Some(number), None)
    }

    /// Neither number has anything to compare.
    pub fn is_empty(&self) -> bool {
        let plain = |text: &Option<String>| text.as_deref().map(|t| segments(t).iter().filter_map(Segment::plain).collect::<String>()).unwrap_or_default();
        plain(&self.number).is_empty() && plain(&self.build).is_empty()
    }

    /// The comparison; None when one side has nothing to compare.
    pub fn compare(&self, other: &Version) -> Option<Ordering> {
        // Build numbers are compared when both sides have one and they differ from the version.
        let use_build = self.build != self.number;
        let (a, b) = match (&self.build, &other.build) {
            (Some(a), Some(b)) if use_build => (a.as_str(), b.as_str()),
            _ => (self.number.as_deref()?, other.number.as_deref()?),
        };
        Some(compare_text(a, b))
    }

    pub fn is_newer_than(&self, other: &Version) -> bool {
        self.compare(other) == Some(Ordering::Greater)
    }

    /// `sanitize(with:)`: a remote version written with the app's build number inside it is
    /// read the way the app writes its own.
    pub fn sanitized(&self, app: &Version) -> Version {
        if self.build.is_none() {
            if let Some(number) = &self.number {
                let mut parts = segments(number);
                if parts.last().and_then(Segment::plain).is_some() && parts.last().and_then(Segment::plain) == app.build {
                    let build = parts.pop().and_then(|s| s.plain());
                    if !parts.is_empty() {
                        parts.pop();
                    }
                    return Version { number: joined(&parts), build };
                }
            }
        }
        if let Some(number) = &self.number {
            if Some(number) == app.build.as_ref() {
                return Version { number: None, build: Some(number.clone()) };
            }
        }
        if app.build == app.number {
            if let Some(number) = &self.number {
                let mut parts = segments(number);
                if parts.last().and_then(Segment::plain).is_some() && parts.len() == 7 {
                    parts.pop();
                    parts.pop();
                    if joined(&parts) == app.build {
                        return Version { number: joined(&parts), build: self.build.clone() };
                    }
                }
            }
        }
        self.clone()
    }
}

/// Sparkle's comparison of two version texts.
pub fn compare_text(a: &str, b: &str) -> Ordering {
    let first = segments(a);
    let second = segments(b);
    for (x, y) in first.iter().zip(second.iter()) {
        let (Segment::Component(x), Segment::Component(y)) = (x, y) else { continue };
        for (p, q) in x.iter().zip(y.iter()) {
            match (p, q) {
                (Atom::Number(p), Atom::Number(q)) if p != q => return p.cmp(q),
                (Atom::Text(p), Atom::Text(q)) if p != q => return p.as_str().cmp(q.as_str()),
                (Atom::Text(_), Atom::Number(_)) => return Ordering::Less,
                (Atom::Number(_), Atom::Text(_)) => return Ordering::Greater,
                _ => {}
            }
        }
    }
    if first.len() != second.len() {
        let longer_is_first = first.len() > second.len();
        let (longer, shorter) = if longer_is_first { (&first, &second) } else { (&second, &first) };
        let rest = longer[shorter.len()..].iter().find_map(|s| match s {
            Segment::Component(atoms) => Some(atoms),
            Segment::Separator(_) => None,
        });
        let Some(atoms) = rest else { return Ordering::Equal };
        let order = match atoms.first() {
            Some(Atom::Number(0)) => return Ordering::Equal,
            Some(Atom::Number(_)) => Ordering::Greater,
            // "1.2" vs "1.2A", and an empty component.
            _ => Ordering::Less,
        };
        return if longer_is_first { order } else { order.reverse() };
    }
    Ordering::Equal
}

/// `isPreReleaseVersion`: beta, alpha, rc, pre, preview, dev or snapshot after a dash or
/// after digits.
pub fn is_pre_release(version: &str) -> bool {
    const KEYWORDS: [&str; 7] = ["beta", "alpha", "rc", "pre", "preview", "dev", "snapshot"];
    let lower = version.to_lowercase();
    KEYWORDS.iter().any(|k| {
        lower.contains(&format!("-{k}"))
            || lower.match_indices(k).any(|(at, _)| lower[..at].chars().any(|c| c.is_ascii_digit()))
    })
}

#[cfg(test)]
#[path = "version_tests.rs"]
mod tests;
