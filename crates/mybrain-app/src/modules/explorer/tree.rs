//! Tree model and context menu types for the File Explorer module.

use std::collections::BTreeMap;

use mybrain_core::note::NoteId;

use crate::modules::FileHandler;

#[derive(Debug, Clone)]
pub struct DraggedNote {
    pub id: NoteId,
    pub name: String,
}

#[derive(Debug, Clone)]
pub enum ExplorerContextTarget {
    Note(NoteId),
    Folder(String),
    File(String),
}

#[derive(Debug, Clone)]
pub struct ExplorerContextMenu {
    pub target: ExplorerContextTarget,
    pub pos: [f32; 2],
}

#[derive(Clone, Copy)]
pub(super) struct FolderFileEntry {
    pub(super) module_id: &'static str,
    pub(super) handler: FileHandler,
}

#[derive(Default)]
pub(super) struct FolderNode {
    pub(super) folders: BTreeMap<String, FolderNode>,
    pub(super) notes: Vec<NoteId>,
    pub(super) files: Vec<(String, FolderFileEntry)>,
}

impl FolderNode {
    pub(super) fn ensure_folder(&mut self, rel: &str) {
        let mut cur = self;
        for part in rel.split('/').filter(|p| !p.is_empty()) {
            cur = cur.folders.entry(part.to_string()).or_default();
        }
    }

    pub(super) fn insert_note(&mut self, id: NoteId) {
        let mut cur = self;
        if let Some(folder) = id.folder() {
            for part in folder.split('/').filter(|p| !p.is_empty()) {
                cur = cur.folders.entry(part.to_string()).or_default();
            }
        }
        cur.notes.push(id);
    }

    pub(super) fn insert_file(&mut self, rel_path: String, entry: FolderFileEntry) {
        let mut cur = self;
        if let Some((dir, _)) = rel_path.rsplit_once('/') {
            for part in dir.split('/').filter(|p| !p.is_empty()) {
                cur = cur.folders.entry(part.to_string()).or_default();
            }
        }
        cur.files.push((rel_path, entry));
    }
}
