//! `requires:`: the oldest `govee-toolkit` that can read a file. A catalog
//! bundle keeps a file from a build older than that, and the build keeps its
//! own copy of the file. The embedded catalog reads every file.

use std::fmt;
use std::str::FromStr;
use std::sync::LazyLock;

use serde::{Deserialize, Deserializer, Serialize, Serializer};

/// A version of `govee-toolkit`, as `MAJOR.MINOR` or `MAJOR.MINOR.PATCH`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Requires {
    /// The major number.
    pub major: u32,
    /// The minor number.
    pub minor: u32,
    /// The patch number. `0` when the file gives two numbers.
    pub patch: u32,
}

impl Requires {
    /// Whether this build is that version or later.
    #[must_use]
    pub fn is_met(self) -> bool {
        static BUILD: LazyLock<Option<Requires>> = LazyLock::new(|| crate::VERSION.parse().ok());
        BUILD.is_some_and(|build| build >= self)
    }
}

impl FromStr for Requires {
    type Err = String;

    /// A pre-release suffix on the build version (`1.21.0-rc.1`) is ignored.
    fn from_str(text: &str) -> Result<Self, Self::Err> {
        let core = text.split(['-', '+']).next().unwrap_or_default();
        let parts: Vec<&str> = core.split('.').collect();
        let bad = || format!("`{text}` is not MAJOR.MINOR or MAJOR.MINOR.PATCH");
        let [major, minor, rest @ ..] = parts.as_slice() else {
            return Err(bad());
        };
        if rest.len() > 1 {
            return Err(bad());
        }
        let number = |part: &str| part.parse::<u32>().map_err(|_| bad());
        Ok(Self {
            major: number(major)?,
            minor: number(minor)?,
            patch: rest.first().map_or(Ok(0), |part| number(part))?,
        })
    }
}

impl fmt::Display for Requires {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}.{}.{}", self.major, self.minor, self.patch)
    }
}

impl Serialize for Requires {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.collect_str(self)
    }
}

impl<'de> Deserialize<'de> for Requires {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let text = String::deserialize(deserializer)?;
        text.parse().map_err(serde::de::Error::custom)
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn two_or_three_numbers() {
        assert_eq!("1.21".parse::<Requires>().unwrap().to_string(), "1.21.0");
        assert_eq!("1.21.3".parse::<Requires>().unwrap().patch, 3);
        assert!("1".parse::<Requires>().is_err());
        assert!("1.x".parse::<Requires>().is_err());
        assert!("1.2.3.4".parse::<Requires>().is_err());
    }

    #[test]
    fn this_build_meets_its_own_version_and_not_a_later_one() {
        let build: Requires = crate::VERSION.parse().unwrap();
        assert!(build.is_met());
        let later = Requires {
            minor: build.minor + 1,
            ..build
        };
        assert!(!later.is_met());
    }
}
