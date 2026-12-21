#[derive(Clone, Debug)]
pub(crate) struct DebugDumper {
    enabled: bool,
}

impl DebugDumper {
    pub(crate) fn new(enabled: bool) -> Self {
        Self { enabled }
    }

    pub(crate) fn log(&self, message: impl AsRef<str>) {
        if self.enabled {
            eprintln!("{}", message.as_ref());
        }
    }
}
