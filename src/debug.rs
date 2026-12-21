/// Writes debug messages to stderr when it is enabled.
#[derive(Clone, Debug)]
pub struct DebugDumper {
    enabled: bool,
}

impl DebugDumper {
    /// Makes a dumper. With `enabled` set to `false`, the dumper writes
    /// nothing.
    pub fn new(enabled: bool) -> Self {
        Self { enabled }
    }

    pub(crate) fn log(&self, message: impl std::fmt::Display) {
        if self.enabled {
            eprintln!("{message}");
        }
    }
}
