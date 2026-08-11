use std::path::{Path, PathBuf};

#[derive(Debug, Clone, serde::Serialize)]
#[serde(tag = "type", rename_all = "lowercase")]
pub enum LibraryNode {
    Dir {
        name: String,
        path: PathBuf,
        children: Vec<LibraryNode>,
    },
    File {
        name: String,
        path: PathBuf,
    },
}

fn is_midi(path: &Path) -> bool {
    path.extension()
        .and_then(|e| e.to_str())
        .map(|e| {
            let e = e.to_ascii_lowercase();
            e == "mid" || e == "midi"
        })
        .unwrap_or(false)
}

pub fn scan(root: &Path) -> Result<LibraryNode, std::io::Error> {
    let mut dirs = Vec::new();
    let mut files = Vec::new();

    for entry in std::fs::read_dir(root)? {
        let entry = entry?;
        let path = entry.path();
        let name = entry.file_name().to_string_lossy().to_string();

        if path.is_dir() {
            // Un sous-dossier sans aucun MIDI est écarté : il n'apporte rien à l'arbre.
            if let Ok(child) = scan(&path) {
                let keep = matches!(&child, LibraryNode::Dir { children, .. } if !children.is_empty());
                if keep {
                    dirs.push(child);
                }
            }
        } else if is_midi(&path) {
            files.push(LibraryNode::File { name, path });
        }
    }

    let key = |n: &LibraryNode| match n {
        LibraryNode::Dir { name, .. } | LibraryNode::File { name, .. } => name.to_lowercase(),
    };
    dirs.sort_by_key(key);
    files.sort_by_key(key);
    dirs.extend(files);

    Ok(LibraryNode::Dir {
        name: root
            .file_name()
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_else(|| root.display().to_string()),
        path: root.to_path_buf(),
        children: dirs,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    /// Chaque test a son propre dossier : les tests Rust tournent en parallèle
    /// dans le même processus, un chemin partagé les ferait s'effacer entre eux.
    fn temp_tree() -> std::path::PathBuf {
        use std::sync::atomic::{AtomicUsize, Ordering};
        static COUNTER: AtomicUsize = AtomicUsize::new(0);
        let n = COUNTER.fetch_add(1, Ordering::Relaxed);

        let root = std::env::temp_dir().join(format!("shs-test-{}-{n}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(root.join("nes")).unwrap();
        fs::create_dir_all(root.join("vide")).unwrap();
        fs::write(root.join("a.mid"), b"x").unwrap();
        fs::write(root.join("b.MIDI"), b"x").unwrap();
        fs::write(root.join("notes.txt"), b"x").unwrap();
        fs::write(root.join("nes").join("c.mid"), b"x").unwrap();
        root
    }

    #[test]
    fn keeps_only_midi_files_case_insensitively() {
        let root = temp_tree();
        let LibraryNode::Dir { children, .. } = scan(&root).unwrap() else {
            panic!()
        };
        let files: Vec<String> = children
            .iter()
            .filter_map(|n| match n {
                LibraryNode::File { name, .. } => Some(name.clone()),
                _ => None,
            })
            .collect();
        assert_eq!(files, vec!["a.mid".to_string(), "b.MIDI".to_string()]);
    }

    #[test]
    fn recurses_into_subdirectories() {
        let root = temp_tree();
        let LibraryNode::Dir { children, .. } = scan(&root).unwrap() else {
            panic!()
        };
        let nes = children
            .iter()
            .find(|n| matches!(n, LibraryNode::Dir { name, .. } if name == "nes"))
            .unwrap();
        let LibraryNode::Dir { children: inner, .. } = nes else {
            panic!()
        };
        assert_eq!(inner.len(), 1);
    }

    #[test]
    fn drops_directories_containing_no_midi() {
        let root = temp_tree();
        let LibraryNode::Dir { children, .. } = scan(&root).unwrap() else {
            panic!()
        };
        assert!(!children
            .iter()
            .any(|n| matches!(n, LibraryNode::Dir { name, .. } if name == "vide")));
    }

    #[test]
    fn sorts_directories_before_files_then_alphabetically() {
        let root = temp_tree();
        let LibraryNode::Dir { children, .. } = scan(&root).unwrap() else {
            panic!()
        };
        let names: Vec<&str> = children
            .iter()
            .map(|n| match n {
                LibraryNode::Dir { name, .. } | LibraryNode::File { name, .. } => name.as_str(),
            })
            .collect();
        assert_eq!(names, vec!["nes", "a.mid", "b.MIDI"]);
    }
}
