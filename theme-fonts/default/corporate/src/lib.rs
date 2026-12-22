//! Font files of the docbake font set `corporate`: IBM Plex Serif, IBM Plex Sans, and IBM Plex Mono.

/// The name and the content of each font file and each licence file.
pub static FILES: &[(&str, &[u8])] = &[
    (
        "LICENSE-ibm-plex-mono.txt",
        include_bytes!("../LICENSE-ibm-plex-mono.txt"),
    ),
    (
        "LICENSE-ibm-plex-sans.txt",
        include_bytes!("../LICENSE-ibm-plex-sans.txt"),
    ),
    (
        "LICENSE-ibm-plex-serif.txt",
        include_bytes!("../LICENSE-ibm-plex-serif.txt"),
    ),
    (
        "mono-400-normal.ttf",
        include_bytes!("../mono-400-normal.ttf"),
    ),
    (
        "mono-700-normal.ttf",
        include_bytes!("../mono-700-normal.ttf"),
    ),
    (
        "sans-400-italic.ttf",
        include_bytes!("../sans-400-italic.ttf"),
    ),
    (
        "sans-400-normal.ttf",
        include_bytes!("../sans-400-normal.ttf"),
    ),
    (
        "sans-700-italic.ttf",
        include_bytes!("../sans-700-italic.ttf"),
    ),
    (
        "sans-700-normal.ttf",
        include_bytes!("../sans-700-normal.ttf"),
    ),
    (
        "serif-400-italic.ttf",
        include_bytes!("../serif-400-italic.ttf"),
    ),
    (
        "serif-400-normal.ttf",
        include_bytes!("../serif-400-normal.ttf"),
    ),
    (
        "serif-700-italic.ttf",
        include_bytes!("../serif-700-italic.ttf"),
    ),
    (
        "serif-700-normal.ttf",
        include_bytes!("../serif-700-normal.ttf"),
    ),
];

#[cfg(test)]
mod tests {
    use super::FILES;

    #[test]
    fn files_match_the_package_directory() {
        let mut names: Vec<String> = std::fs::read_dir(env!("CARGO_MANIFEST_DIR"))
            .unwrap()
            .map(|entry| entry.unwrap())
            .filter(|entry| entry.path().is_file())
            .map(|entry| entry.file_name().into_string().unwrap())
            .filter(|name| !name.starts_with('.') && !name.starts_with("Cargo."))
            .collect();
        names.sort();
        let listed: Vec<&str> = FILES.iter().map(|(name, _)| *name).collect();
        assert_eq!(listed, names);
    }
}
