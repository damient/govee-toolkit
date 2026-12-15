//! The stable code of each [`Error`].

use super::Error;

impl Error {
    /// A stable, language-neutral identifier for this failure. Every port
    /// surfaces the same code, so `tests/fixtures/golden/` asserts on
    /// failures as well as on bytes.
    #[must_use]
    pub fn code(&self) -> &'static str {
        match self {
            Self::UnknownSku { .. } => "unknown_sku",
            Self::ModeUnsupported { .. } => "mode_unsupported",
            Self::UnknownCommand { .. } => "unknown_command",
            Self::MissingArg { .. } => "missing_arg",
            Self::UnknownArg { .. } => "unknown_arg",
            Self::SecretArg { .. } => "secret_arg",
            Self::ArgType { .. } => "arg_type",
            Self::ArgSyntax { .. } => "arg_syntax",
            Self::OutOfRange { .. } => "out_of_range",
            Self::RepeatCountMismatch { .. } => "repeat_count_mismatch",
            Self::FrameSyntax { .. } => "frame_syntax",
            Self::FrameWidth { .. } => "frame_width",
            Self::FieldTooLong { .. } => "field_too_long",
            Self::FrameOverflow { .. } => "frame_overflow",
            Self::ReplySyntax { .. } => "reply_syntax",
            Self::ReplyMismatch { .. } => "reply_mismatch",
            Self::ChunkSyntax { .. } => "chunk_syntax",
            Self::Serialize { .. } => "serialize",
            Self::NoEnvelope { .. } => "no_envelope",
            Self::UnresolvedPlaceholder { .. } => "unresolved_placeholder",
            Self::DeviceFile { .. } => "device_file",
            Self::SchemaVersion { .. } => "schema_version",
            Self::DuplicateSku { .. } => "duplicate_sku",
            Self::UnknownFamily { .. } => "unknown_family",
            Self::DuplicateCommand { .. } => "duplicate_command",
            Self::CapabilityBounds { .. } => "capability_bounds",
            Self::UnresolvedBounds { .. } => "unresolved_bounds",
            Self::ListedDraw { .. } => "listed_draw",
            Self::Override { .. } => "override",
            Self::MusicTable { .. } => "music_table",
            Self::MusicParam { .. } => "music_param",
        }
    }
}
