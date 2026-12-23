//! The [`Vault`]: an in-memory mirror of a folder of Markdown notes.
//!
//! All mutations go through the vault so the on-disk files and the in-memory
//! state never diverge. Writes are atomic (write to a temp file, then rename).

use std::collections::{BTreeMap, HashMap};
use std::fs;
use std::path::{Path, PathBuf};

use walkdir::WalkDir;

use crate::error::{Error, Result};
use crate::links::parse_links;
use crate::note::{Note, NoteId, NOTE_EXTENSION};

/// A search result returned by [`Vault::search`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SearchHit {
    pub id: NoteId,
    /// `true` if the query matched the note title.
    pub title_match: bool,
    /// First matching line of the body, if the body matched.
    pub snippet: Option<String>,
}

/// A folder of Markdown notes.
#[derive(Debug)]
pub struct Vault {
    root: PathBuf,
    notes: BTreeMap<NoteId, Note>,
    resolver: LinkResolver,
}

impl Vault {
    /// Opens (and creates if necessary) the vault located at `root` and loads
    /// every Markdown file in it. Hidden folders such as `.git` or `.obsidian`
    /// are skipped.
    pub fn open(root: impl Into<PathBuf>) -> Result<Self> {
        let root = root.into();
        fs::create_dir_all(&root).map_err(|e| Error::io(&root, e))?;
        let mut vault = Self {
            root,
            notes: BTreeMap::new(),
            resolver: LinkResolver::default(),
        };
        vault.reload()?;
        Ok(vault)
    }

    /// Re-reads every note from disk.
    pub fn reload(&mut self) -> Result<()> {
        let mut notes = BTreeMap::new();
        let walker = WalkDir::new(&self.root)
            .follow_links(true)
            .into_iter()
            .filter_entry(|e| e.depth() == 0 || !is_hidden(e.path()));

        for entry in walker.filter_map(std::result::Result::ok) {
            let path = entry.path();
            if !entry.file_type().is_file()
                || path.extension().and_then(|e| e.to_str()) != Some(NOTE_EXTENSION)
            {
                continue;
            }
            let Ok(relative) = path.strip_prefix(&self.root) else {
                continue;
            };
            let Ok(id) = NoteId::from_relative_path(relative) else {
                continue; // file name we cannot represent as a note: ignore it
            };
            let content = fs::read_to_string(path).map_err(|e| Error::io(path, e))?;
            let modified = entry.metadata().ok().and_then(|m| m.modified().ok());
            notes.insert(
                id.clone(),
                Note {
                    id,
                    content,
                    modified,
                },
            );
        }

        self.notes = notes;
        self.rebuild_resolver();
        Ok(())
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    /// Absolute path of the file backing `id`.
    pub fn path_of(&self, id: &NoteId) -> PathBuf {
        self.root.join(id.relative_path())
    }

    /// All notes, sorted by id.
    pub fn notes(&self) -> impl Iterator<Item = &Note> {
        self.notes.values()
    }

    pub fn len(&self) -> usize {
        self.notes.len()
    }

    pub fn is_empty(&self) -> bool {
        self.notes.is_empty()
    }

    pub fn get(&self, id: &NoteId) -> Option<&Note> {
        self.notes.get(id)
    }

    pub fn contains(&self, id: &NoteId) -> bool {
        self.notes.contains_key(id)
    }

    /// Creates a new note. Fails if it already exists.
    pub fn create(&mut self, id: NoteId, content: &str) -> Result<&Note> {
        if self.contains(&id) {
            return Err(Error::AlreadyExists(id.to_string()));
        }
        self.write(id.clone(), content)?;
        self.rebuild_resolver();
        Ok(&self.notes[&id])
    }

    /// Writes `content` to the note, creating it if needed.
    pub fn save(&mut self, id: &NoteId, content: &str) -> Result<()> {
        let is_new = !self.contains(id);
        self.write(id.clone(), content)?;
        if is_new {
            self.rebuild_resolver();
        }
        Ok(())
    }

    /// Appends `text` on a new line at the end of the note (creating it if needed).
    pub fn append(&mut self, id: &NoteId, text: &str) -> Result<()> {
        let mut content = self.get(id).map(|n| n.content.clone()).unwrap_or_default();
        if !content.is_empty() && !content.ends_with('\n') {
            content.push('\n');
        }
        content.push_str(text);
        if !content.ends_with('\n') {
            content.push('\n');
        }
        self.save(id, &content)
    }

    /// Deletes a note from disk and memory.
    pub fn delete(&mut self, id: &NoteId) -> Result<()> {
        if self.notes.remove(id).is_none() {
            return Err(Error::NotFound(id.to_string()));
        }
        let path = self.path_of(id);
        fs::remove_file(&path).map_err(|e| Error::io(&path, e))?;
        self.rebuild_resolver();
        Ok(())
    }

    /// Renames a note and rewrites every `[[link]]` pointing to it.
    ///
    /// Returns the number of *other* notes whose links were updated.
    pub fn rename(&mut self, from: &NoteId, to: NoteId) -> Result<usize> {
        if from == &to {
            return Ok(0);
        }
        if self.contains(&to) {
            return Err(Error::AlreadyExists(to.to_string()));
        }
        let note = self
            .notes
            .remove(from)
            .ok_or_else(|| Error::NotFound(from.to_string()))?;

        // Find links to `from` *before* the resolver is updated.
        let referrers: Vec<(NoteId, String)> = self
            .notes
            .values()
            .filter_map(|n| {
                let updated = self.rewrite_links(&n.content, from, &to);
                (updated != n.content).then(|| (n.id.clone(), updated))
            })
            .collect();

        let old_path = self.path_of(from);
        let new_path = self.path_of(&to);
        ensure_parent(&new_path)?;
        fs::rename(&old_path, &new_path).map_err(|e| Error::io(&old_path, e))?;
        self.notes.insert(
            to.clone(),
            Note {
                id: to.clone(),
                ..note
            },
        );

        for (id, content) in &referrers {
            self.write(id.clone(), content)?;
        }
        self.rebuild_resolver();
        Ok(referrers.len())
    }

    /// Resolves a link target (as written inside `[[...]]`) to a note.
    ///
    /// Resolution is case-insensitive and follows Obsidian's rules: an exact
    /// path match wins, otherwise the note with that file name and the
    /// shortest path is chosen.
    pub fn resolve_link(&self, target: &str) -> Option<&NoteId> {
        self.resolver.resolve(target)
    }

    /// Returns a fresh id that does not collide with an existing note, by
    /// appending ` 2`, ` 3`, ... to `base` if needed.
    pub fn unique_id(&self, base: &NoteId) -> NoteId {
        if !self.contains(base) {
            return base.clone();
        }
        (2..)
            .filter_map(|n| NoteId::new(&format!("{base} {n}")).ok())
            .find(|id| !self.contains(id))
            .expect("an unused id always exists")
    }

    /// Case-insensitive full-text search over titles and bodies.
    pub fn search(&self, query: &str) -> Vec<SearchHit> {
        let query = query.trim().to_lowercase();
        if query.is_empty() {
            return Vec::new();
        }
        let mut hits: Vec<SearchHit> = self
            .notes
            .values()
            .filter_map(|note| {
                let title_match = note.id.as_str().to_lowercase().contains(&query);
                let snippet = note
                    .body()
                    .lines()
                    .find(|l| l.to_lowercase().contains(&query))
                    .map(|l| l.trim().to_owned());
                (title_match || snippet.is_some()).then(|| SearchHit {
                    id: note.id.clone(),
                    title_match,
                    snippet,
                })
            })
            .collect();
        // Title matches first, then alphabetical.
        hits.sort_by(|a, b| b.title_match.cmp(&a.title_match).then(a.id.cmp(&b.id)));
        hits
    }

    /// Returns relative paths of all files matching any suffix in `suffixes`
    /// (case-insensitive), skipping hidden directories, sorted lexicographically.
    pub fn list_files_matching(&self, suffixes: &[&str]) -> Vec<String> {
        let lower_suffixes: Vec<String> = suffixes
            .iter()
            .map(|s| s.to_ascii_lowercase())
            .filter(|s| !s.is_empty())
            .collect();
        if lower_suffixes.is_empty() {
            return Vec::new();
        }
        let walker = WalkDir::new(&self.root)
            .follow_links(true)
            .into_iter()
            .filter_entry(|e| e.depth() == 0 || !is_hidden(e.path()));

        let mut res = Vec::new();
        for entry in walker.filter_map(std::result::Result::ok) {
            let path = entry.path();
            if entry.file_type().is_file() {
                if let Ok(rel) = path.strip_prefix(&self.root) {
                    let rel_str = rel.to_string_lossy().into_owned();
                    let rel_lower = rel_str.to_ascii_lowercase();
                    if lower_suffixes.iter().any(|s| rel_lower.ends_with(s)) {
                        res.push(rel_str);
                    }
                }
            }
        }
        res.sort();
        res
    }

    /// Returns relative paths of all `*.canvas` files in the vault.
    pub fn list_canvas_files(&self) -> Vec<String> {
        self.list_files_matching(&[".canvas"])
    }

    /// Loads a `.canvas` file by path relative to vault root.
    pub fn load_canvas(&self, rel_path: &str) -> Result<crate::canvas::CanvasFile> {
        let path = self.root.join(rel_path);
        let content = fs::read_to_string(&path).map_err(|e| Error::io(&path, e))?;
        crate::canvas::CanvasFile::parse(&content)
            .map_err(|e| Error::InvalidEvent(format!("failed to parse canvas '{rel_path}': {e}")))
    }

    /// Saves a `.canvas` document atomically to disk.
    pub fn save_canvas(&self, rel_path: &str, canvas: &crate::canvas::CanvasFile) -> Result<()> {
        let path = self.root.join(rel_path);
        ensure_parent(&path)?;
        let json = canvas
            .to_string_pretty()
            .map_err(|e| Error::InvalidEvent(format!("failed to serialize canvas: {e}")))?;
        atomic_write(&path, &json)
    }

    /// Returns relative paths of all `*.noteful`, `*.drawing`, `*.noteful.json`, and `*.drawing.json` files in the vault.
    pub fn list_noteful_files(&self) -> Vec<String> {
        self.list_files_matching(&[".noteful", ".drawing", ".noteful.json", ".drawing.json"])
    }

    /// All drawing documents (.drawing / .noteful) relative to the vault root.
    pub fn list_drawing_files(&self) -> Vec<String> {
        self.list_noteful_files()
    }

    /// All PDF files (.pdf) relative to the vault root.
    pub fn list_pdf_files(&self) -> Vec<String> {
        let walker = WalkDir::new(&self.root)
            .follow_links(false)
            .into_iter()
            .filter_entry(|e| e.depth() == 0 || !is_hidden(e.path()));

        let mut res = Vec::new();
        for entry in walker.filter_map(std::result::Result::ok) {
            let path = entry.path();
            if entry.file_type().is_file() {
                if let Some(ext) = path.extension().and_then(|e| e.to_str()) {
                    if ext.eq_ignore_ascii_case("pdf") {
                        if let Ok(rel) = path.strip_prefix(&self.root) {
                            res.push(rel.to_string_lossy().into_owned());
                        }
                    }
                }
            }
        }
        res.sort();
        res
    }

    /// Loads a Drawing / Noteful document by path relative to vault root.
    pub fn load_noteful(&self, rel_path: &str) -> Result<crate::drawing::NotefulDocument> {
        let path = self.root.join(rel_path);
        let bytes = fs::read(&path).map_err(|e| Error::io(&path, e))?;
        crate::drawing_codec::DrawingCodec::decode(&bytes)
    }

    /// Loads a Drawing document by path relative to vault root.
    pub fn load_drawing(&self, rel_path: &str) -> Result<crate::drawing::NotefulDocument> {
        self.load_noteful(rel_path)
    }

    /// Saves a Noteful document atomically to disk (binary or JSON depending on extension).
    pub fn save_noteful(&self, rel_path: &str, doc: &crate::drawing::NotefulDocument) -> Result<()> {
        let path = self.root.join(rel_path);
        ensure_parent(&path)?;
        let bytes = if rel_path.ends_with(".noteful.json") || rel_path.ends_with(".drawing.json") {
            let json = crate::drawing_codec::DrawingCodec::encode_json(doc)?;
            json.into_bytes()
        } else {
            crate::drawing_codec::DrawingCodec::encode_binary(doc)?
        };
        atomic_write_bytes(&path, &bytes)
    }

    /// Saves a Drawing document atomically to disk.
    pub fn save_drawing(&self, rel_path: &str, doc: &crate::drawing::NotefulDocument) -> Result<()> {
        self.save_noteful(rel_path, doc)
    }

    /// All directories relative to vault root.
    pub fn all_folders(&self) -> Vec<String> {
        let walker = WalkDir::new(&self.root)
            .follow_links(true)
            .into_iter()
            .filter_entry(|e| e.depth() == 0 || !is_hidden(e.path()));

        let mut folders = Vec::new();
        for entry in walker.filter_map(std::result::Result::ok) {
            if entry.depth() > 0 && entry.file_type().is_dir() {
                if let Ok(rel) = entry.path().strip_prefix(&self.root) {
                    folders.push(rel.to_string_lossy().into_owned());
                }
            }
        }
        folders.sort();
        folders
    }

    /// Creates a directory relative to the vault root.
    pub fn create_folder(&self, rel_path: &str) -> Result<()> {
        let path = self.root.join(rel_path);
        fs::create_dir_all(&path).map_err(|e| Error::io(&path, e))
    }

    /// Deletes a non-note file relative to the vault root.
    pub fn delete_file(&mut self, rel_path: &str) -> Result<()> {
        let clean = rel_path.trim().replace('\\', "/");
        if clean.is_empty()
            || clean.starts_with('/')
            || clean.split('/').any(|seg| seg.is_empty() || seg == "." || seg == "..")
        {
            return Err(Error::NotFound(rel_path.to_owned()));
        }
        let path = self.root.join(&clean);
        if !path.is_file() {
            return Err(Error::NotFound(clean));
        }
        fs::remove_file(&path).map_err(|e| Error::io(&path, e))
    }

    /// Recursively deletes a folder relative to the vault root and removes any notes inside it.
    ///
    /// Returns the IDs of all notes that were removed from memory.
    pub fn delete_folder(&mut self, rel_path: &str) -> Result<Vec<NoteId>> {
        let clean = rel_path
            .trim()
            .replace('\\', "/")
            .trim_end_matches('/')
            .to_owned();
        if clean.is_empty()
            || clean.starts_with('/')
            || clean.split('/').any(|seg| seg.is_empty() || seg == "." || seg == "..")
        {
            return Err(Error::NotFound(rel_path.to_owned()));
        }
        let path = self.root.join(&clean);
        if !path.is_dir() {
            return Err(Error::NotFound(clean));
        }
        fs::remove_dir_all(&path).map_err(|e| Error::io(&path, e))?;

        let prefix = format!("{clean}/");
        let deleted_notes: Vec<NoteId> = self
            .notes
            .keys()
            .filter(|id| {
                id.folder()
                    .is_some_and(|f| f == clean || f.starts_with(&prefix))
                    || id.as_str().starts_with(&prefix)
            })
            .cloned()
            .collect();
        for id in &deleted_notes {
            self.notes.remove(id);
        }
        if !deleted_notes.is_empty() {
            self.rebuild_resolver();
        }
        Ok(deleted_notes)
    }

    // ----------------------------------------------------------------- private

    fn write(&mut self, id: NoteId, content: &str) -> Result<()> {
        let path = self.path_of(&id);
        ensure_parent(&path)?;
        atomic_write(&path, content)?;
        let modified = fs::metadata(&path).ok().and_then(|m| m.modified().ok());
        self.notes.insert(
            id.clone(),
            Note {
                id,
                content: content.to_owned(),
                modified,
            },
        );
        Ok(())
    }

    fn rebuild_resolver(&mut self) {
        self.resolver = LinkResolver::build(self.notes.keys());
    }

    /// Returns `content` with every link resolving to `from` retargeted to `to`.
    fn rewrite_links(&self, content: &str, from: &NoteId, to: &NoteId) -> String {
        let mut out = String::with_capacity(content.len());
        let mut last = 0;
        for link in parse_links(content) {
            if self.resolve_link(&link.target) != Some(from) {
                continue;
            }
            out.push_str(&content[last..link.range.start]);
            out.push_str("[[");
            out.push_str(to.as_str());
            if let Some(h) = &link.heading {
                out.push('#');
                out.push_str(h);
            }
            if let Some(a) = &link.alias {
                out.push('|');
                out.push_str(a);
            }
            out.push_str("]]");
            last = link.range.end;
        }
        out.push_str(&content[last..]);
        out
    }
}

/// Lookup tables used to resolve link targets quickly.
#[derive(Debug, Default)]
struct LinkResolver {
    by_path: HashMap<String, NoteId>,
    /// Lower-cased file name -> candidates sorted by path length.
    by_name: HashMap<String, Vec<NoteId>>,
}

impl LinkResolver {
    fn build<'a>(ids: impl Iterator<Item = &'a NoteId>) -> Self {
        let mut resolver = Self::default();
        for id in ids {
            resolver.by_path.insert(id.link_key(), id.clone());
            resolver
                .by_name
                .entry(id.name().to_lowercase())
                .or_default()
                .push(id.clone());
        }
        for candidates in resolver.by_name.values_mut() {
            candidates.sort_by_key(|id| (id.as_str().len(), id.clone()));
        }
        resolver
    }

    fn resolve(&self, target: &str) -> Option<&NoteId> {
        let id = NoteId::new(target).ok()?;
        self.by_path
            .get(&id.link_key())
            .or_else(|| self.by_name.get(&id.name().to_lowercase())?.first())
    }
}

fn is_hidden(path: &Path) -> bool {
    path.file_name()
        .and_then(|n| n.to_str())
        .is_some_and(|n| n.starts_with('.'))
}

fn ensure_parent(path: &Path) -> Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| Error::io(parent, e))?;
    }
    Ok(())
}

fn atomic_write(path: &Path, content: &str) -> Result<()> {
    atomic_write_bytes(path, content.as_bytes())
}

fn atomic_write_bytes(path: &Path, bytes: &[u8]) -> Result<()> {
    let tmp = path.with_extension("tmp");
    fs::write(&tmp, bytes).map_err(|e| Error::io(&tmp, e))?;
    fs::rename(&tmp, path).map_err(|e| Error::io(path, e))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn id(s: &str) -> NoteId {
        NoteId::new(s).unwrap()
    }

    fn vault() -> (tempfile::TempDir, Vault) {
        let dir = tempfile::tempdir().unwrap();
        let vault = Vault::open(dir.path()).unwrap();
        (dir, vault)
    }

    #[test]
    fn create_save_reload() {
        let (dir, mut v) = vault();
        v.create(id("Projects/Idea"), "hello").unwrap();
        assert!(dir.path().join("Projects/Idea.md").exists());
        assert!(v.create(id("Projects/Idea"), "again").is_err());

        v.save(&id("Projects/Idea"), "updated").unwrap();
        let reopened = Vault::open(dir.path()).unwrap();
        assert_eq!(reopened.get(&id("Projects/Idea")).unwrap().content, "updated");
    }

    #[test]
    fn skips_hidden_folders() {
        let (dir, _) = vault();
        fs::create_dir_all(dir.path().join(".obsidian")).unwrap();
        fs::write(dir.path().join(".obsidian/x.md"), "").unwrap();
        fs::write(dir.path().join("visible.md"), "").unwrap();
        let v = Vault::open(dir.path()).unwrap();
        assert_eq!(v.len(), 1);
    }

    #[test]
    fn resolves_links_like_obsidian() {
        let (_d, mut v) = vault();
        v.create(id("a/deep/Note"), "").unwrap();
        v.create(id("b/Note"), "").unwrap();
        v.create(id("Other"), "").unwrap();
        assert_eq!(v.resolve_link("note"), Some(&id("b/Note")));
        assert_eq!(v.resolve_link("a/deep/note"), Some(&id("a/deep/Note")));
        assert_eq!(v.resolve_link("other"), Some(&id("Other")));
        assert_eq!(v.resolve_link("missing"), None);
    }

    #[test]
    fn rename_updates_links() {
        let (_d, mut v) = vault();
        v.create(id("Old"), "").unwrap();
        v.create(id("Ref"), "see [[Old]] and [[old#H|alias]] and [[Other]]").unwrap();
        let updated = v.rename(&id("Old"), id("Folder/New")).unwrap();
        assert_eq!(updated, 1);
        assert!(v.get(&id("Old")).is_none());
        assert_eq!(
            v.get(&id("Ref")).unwrap().content,
            "see [[Folder/New]] and [[Folder/New#H|alias]] and [[Other]]"
        );
    }

    #[test]
    fn append_and_delete() {
        let (_d, mut v) = vault();
        v.append(&id("Log"), "one").unwrap();
        v.append(&id("Log"), "two").unwrap();
        assert_eq!(v.get(&id("Log")).unwrap().content, "one\ntwo\n");
        v.delete(&id("Log")).unwrap();
        assert!(v.is_empty());
    }

    #[test]
    fn unique_ids() {
        let (_d, mut v) = vault();
        v.create(id("Note"), "").unwrap();
        v.create(id("Note 2"), "").unwrap();
        assert_eq!(v.unique_id(&id("Note")), id("Note 3"));
        assert_eq!(v.unique_id(&id("Fresh")), id("Fresh"));
    }

    #[test]
    fn search_ranks_titles_first() {
        let (_d, mut v) = vault();
        v.create(id("Alpha"), "mentions rust").unwrap();
        v.create(id("Rust"), "lang").unwrap();
        let hits = v.search("rust");
        assert_eq!(hits[0].id, id("Rust"));
        assert_eq!(hits[1].snippet.as_deref(), Some("mentions rust"));
    }

    #[test]
    fn folder_creation_and_listing() {
        let (_d, v) = vault();
        v.create_folder("Projects/Alpha").unwrap();
        v.create_folder("Archive").unwrap();
        let folders = v.all_folders();
        assert!(folders.contains(&"Projects/Alpha".to_string()));
        assert!(folders.contains(&"Projects".to_string()));
        assert!(folders.contains(&"Archive".to_string()));
    }

    #[test]
    fn canvas_save_load_list() {
        use crate::canvas::CanvasFile;

        let (_d, v) = vault();
        assert!(v.list_canvas_files().is_empty());

        let mut canvas = CanvasFile::new();
        canvas.add_text_node("Hello Canvas", 10.0, 20.0, 200.0, 100.0);

        v.save_canvas("diagrams/flow.canvas", &canvas).unwrap();
        let list = v.list_canvas_files();
        assert_eq!(list, vec!["diagrams/flow.canvas".to_string()]);

        let loaded = v.load_canvas("diagrams/flow.canvas").unwrap();
        assert_eq!(loaded.nodes.len(), 1);
    }

    #[test]
    fn noteful_save_load_list() {
        let (_d, v) = vault();
        assert!(v.list_noteful_files().is_empty());

        let doc = crate::noteful::NotefulDocument::new("Calculus Notes");
        v.save_noteful("Math/Calculus.noteful", &doc).unwrap();

        let list = v.list_noteful_files();
        assert_eq!(list, vec!["Math/Calculus.noteful".to_string()]);

        let loaded = v.load_noteful("Math/Calculus.noteful").unwrap();
        assert_eq!(loaded.title, "Calculus Notes");
        assert_eq!(loaded.pages.len(), 1);
    }

    #[test]
    fn list_files_matching_handles_case_multipart_and_hidden() {
        let (_d, v) = vault();
        let root = v.root();
        fs::create_dir_all(root.join("Notes")).unwrap();
        fs::create_dir_all(root.join(".hidden")).unwrap();
        fs::write(root.join("alpha.SCRATCH"), "a").unwrap();
        fs::write(root.join("Notes/beta.scratch.json"), "b").unwrap();
        fs::write(root.join("Notes/ignore.txt"), "c").unwrap();
        fs::write(root.join(".hidden/secret.scratch"), "d").unwrap();

        let matches = v.list_files_matching(&[".scratch", ".scratch.json"]);
        assert_eq!(
            matches,
            vec![
                "Notes/beta.scratch.json".to_string(),
                "alpha.SCRATCH".to_string(),
            ]
        );
        assert!(v.list_files_matching(&[]).is_empty());
    }
}
