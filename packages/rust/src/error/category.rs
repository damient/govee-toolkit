/// The family of an [`Error`](super::Error), which a binding maps to a class.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Category {
    /// The command could not be built. Nothing was sent.
    Codec,
    /// A mode failed to carry the command, or the device refused it.
    Transport,
    /// The configuration is unreadable, or it enables what cannot work.
    Config,
}

impl Category {
    /// The class that every failure belongs to.
    pub const BASE_CLASS: &'static str = "GoveeError";

    /// A stable, language-neutral name.
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Codec => "codec",
            Self::Transport => "transport",
            Self::Config => "config",
        }
    }

    /// The error class that every binding raises for this category.
    #[must_use]
    pub fn class_name(self) -> &'static str {
        match self {
            Self::Codec => "CodecError",
            Self::Transport => "TransportError",
            Self::Config => "ConfigError",
        }
    }
}

impl std::fmt::Display for Category {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.as_str())
    }
}
