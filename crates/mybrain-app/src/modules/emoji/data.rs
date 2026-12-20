//! Curated emoji catalog and target types for the Emoji & Icon Picker module.

use mybrain_core::note::NoteId;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EmojiPickerTarget {
    InsertText,
    Note(NoteId),
    Folder(String),
    NewFolderDialog,
    NewNoteDialog,
}

#[derive(Debug, Clone, Copy)]
pub struct EmojiDef {
    pub emoji: &'static str,
    pub keywords: &'static str,
    pub category: &'static str,
}

pub const EMOJI_CATEGORIES: &[&str] = &["All", "Folders", "Notes", "Projects", "Status", "Life"];

pub const EMOJI_DATABASE: &[EmojiDef] = &[
    // Folders
    EmojiDef { emoji: "📁", keywords: "folder dir directory", category: "Folders" },
    EmojiDef { emoji: "📂", keywords: "open folder dir", category: "Folders" },
    EmojiDef { emoji: "🗂️", keywords: "dividers index archive", category: "Folders" },
    EmojiDef { emoji: "🗄️", keywords: "cabinet vault storage", category: "Folders" },
    EmojiDef { emoji: "📦", keywords: "box package archive", category: "Folders" },
    EmojiDef { emoji: "🧰", keywords: "toolbox tools utility", category: "Folders" },
    EmojiDef { emoji: "🗃️", keywords: "card file box", category: "Folders" },
    EmojiDef { emoji: "💼", keywords: "briefcase work business", category: "Folders" },
    EmojiDef { emoji: "🎒", keywords: "backpack school study", category: "Folders" },
    EmojiDef { emoji: "🏛️", keywords: "archive museum history", category: "Folders" },
    EmojiDef { emoji: "🏦", keywords: "bank finance money", category: "Folders" },
    EmojiDef { emoji: "🏠", keywords: "home house personal", category: "Folders" },
    EmojiDef { emoji: "🏢", keywords: "office company work", category: "Folders" },
    EmojiDef { emoji: "🧪", keywords: "lab experiment science", category: "Folders" },
    EmojiDef { emoji: "🔬", keywords: "microscope research", category: "Folders" },
    EmojiDef { emoji: "📚", keywords: "books library reading", category: "Folders" },
    EmojiDef { emoji: "🎓", keywords: "graduation education study", category: "Folders" },
    EmojiDef { emoji: "🎵", keywords: "music audio songs", category: "Folders" },
    EmojiDef { emoji: "🎮", keywords: "gaming games fun", category: "Folders" },
    EmojiDef { emoji: "✈️", keywords: "travel flight trips", category: "Folders" },
    // Notes
    EmojiDef { emoji: "📝", keywords: "memo note write doc", category: "Notes" },
    EmojiDef { emoji: "📄", keywords: "page document file", category: "Notes" },
    EmojiDef { emoji: "📃", keywords: "curl page doc", category: "Notes" },
    EmojiDef { emoji: "📑", keywords: "bookmark tabs notes", category: "Notes" },
    EmojiDef { emoji: "📓", keywords: "notebook journal", category: "Notes" },
    EmojiDef { emoji: "📔", keywords: "diary journal", category: "Notes" },
    EmojiDef { emoji: "📕", keywords: "red book", category: "Notes" },
    EmojiDef { emoji: "📗", keywords: "green book", category: "Notes" },
    EmojiDef { emoji: "📘", keywords: "blue book", category: "Notes" },
    EmojiDef { emoji: "📙", keywords: "orange book", category: "Notes" },
    EmojiDef { emoji: "📖", keywords: "open book read", category: "Notes" },
    EmojiDef { emoji: "✍️", keywords: "writing hand pen", category: "Notes" },
    EmojiDef { emoji: "✏️", keywords: "pencil edit", category: "Notes" },
    EmojiDef { emoji: "🖊️", keywords: "pen ink", category: "Notes" },
    EmojiDef { emoji: "📌", keywords: "pin pinned important", category: "Notes" },
    EmojiDef { emoji: "📍", keywords: "round pin location", category: "Notes" },
    EmojiDef { emoji: "📎", keywords: "paperclip attach", category: "Notes" },
    EmojiDef { emoji: "🔗", keywords: "link url wiki", category: "Notes" },
    EmojiDef { emoji: "🔖", keywords: "bookmark tag", category: "Notes" },
    EmojiDef { emoji: "🏷️", keywords: "label tag", category: "Notes" },
    EmojiDef { emoji: "📰", keywords: "news article", category: "Notes" },
    EmojiDef { emoji: "📋", keywords: "clipboard list", category: "Notes" },
    EmojiDef { emoji: "🗓️", keywords: "calendar date schedule", category: "Notes" },
    EmojiDef { emoji: "📅", keywords: "calendar event daily", category: "Notes" },
    // Projects
    EmojiDef { emoji: "🚀", keywords: "rocket launch ship", category: "Projects" },
    EmojiDef { emoji: "💡", keywords: "bulb idea light", category: "Projects" },
    EmojiDef { emoji: "⚡", keywords: "bolt lightning fast quick", category: "Projects" },
    EmojiDef { emoji: "🧠", keywords: "brain mind think knowledge", category: "Projects" },
    EmojiDef { emoji: "⚙️", keywords: "gear settings config", category: "Projects" },
    EmojiDef { emoji: "🛠️", keywords: "tools build wrench", category: "Projects" },
    EmojiDef { emoji: "🔧", keywords: "wrench fix", category: "Projects" },
    EmojiDef { emoji: "💻", keywords: "laptop code dev", category: "Projects" },
    EmojiDef { emoji: "🖥️", keywords: "desktop screen computer", category: "Projects" },
    EmojiDef { emoji: "📱", keywords: "phone mobile app", category: "Projects" },
    EmojiDef { emoji: "🌐", keywords: "globe web internet", category: "Projects" },
    EmojiDef { emoji: "🧩", keywords: "puzzle plugin module", category: "Projects" },
    EmojiDef { emoji: "🎨", keywords: "palette art design draw", category: "Projects" },
    EmojiDef { emoji: "📐", keywords: "ruler architecture design", category: "Projects" },
    EmojiDef { emoji: "📊", keywords: "chart analytics data", category: "Projects" },
    EmojiDef { emoji: "📈", keywords: "growth chart up", category: "Projects" },
    EmojiDef { emoji: "📉", keywords: "chart down", category: "Projects" },
    EmojiDef { emoji: "🔍", keywords: "search magnifying glass", category: "Projects" },
    EmojiDef { emoji: "🔐", keywords: "lock security key", category: "Projects" },
    EmojiDef { emoji: "🧭", keywords: "compass roadmap guide", category: "Projects" },
    // Status
    EmojiDef { emoji: "✅", keywords: "check done complete", category: "Status" },
    EmojiDef { emoji: "☑️", keywords: "checkbox task", category: "Status" },
    EmojiDef { emoji: "⏳", keywords: "hourglass waiting pending", category: "Status" },
    EmojiDef { emoji: "🔥", keywords: "fire hot urgent", category: "Status" },
    EmojiDef { emoji: "⭐", keywords: "star favorite", category: "Status" },
    EmojiDef { emoji: "🌟", keywords: "glowing star", category: "Status" },
    EmojiDef { emoji: "🎯", keywords: "target goal focus", category: "Status" },
    EmojiDef { emoji: "🏆", keywords: "trophy win achievement", category: "Status" },
    EmojiDef { emoji: "🚩", keywords: "flag alert", category: "Status" },
    EmojiDef { emoji: "⚠️", keywords: "warning caution", category: "Status" },
    EmojiDef { emoji: "❌", keywords: "cross cancel error", category: "Status" },
    EmojiDef { emoji: "❓", keywords: "question unknown", category: "Status" },
    EmojiDef { emoji: "❗", keywords: "exclamation important", category: "Status" },
    EmojiDef { emoji: "💬", keywords: "speech comment chat", category: "Status" },
    EmojiDef { emoji: "🔔", keywords: "bell notification reminder", category: "Status" },
    EmojiDef { emoji: "💎", keywords: "gem diamond value", category: "Status" },
    EmojiDef { emoji: "🎉", keywords: "party celebrate", category: "Status" },
    EmojiDef { emoji: "✨", keywords: "sparkles magic new", category: "Status" },
    EmojiDef { emoji: "🟢", keywords: "green circle online", category: "Status" },
    EmojiDef { emoji: "🟡", keywords: "yellow circle wip", category: "Status" },
    EmojiDef { emoji: "🔴", keywords: "red circle blocked", category: "Status" },
    EmojiDef { emoji: "🔵", keywords: "blue circle info", category: "Status" },
    EmojiDef { emoji: "🟣", keywords: "purple circle", category: "Status" },
    // Life
    EmojiDef { emoji: "🌱", keywords: "plant sprout growth", category: "Life" },
    EmojiDef { emoji: "🌿", keywords: "herb nature calm", category: "Life" },
    EmojiDef { emoji: "🌳", keywords: "tree forest", category: "Life" },
    EmojiDef { emoji: "☀️", keywords: "sun bright day", category: "Life" },
    EmojiDef { emoji: "🌙", keywords: "moon night sleep", category: "Life" },
    EmojiDef { emoji: "☕", keywords: "coffee cafe morning", category: "Life" },
    EmojiDef { emoji: "🍵", keywords: "tea match", category: "Life" },
    EmojiDef { emoji: "🍎", keywords: "apple fruit health", category: "Life" },
    EmojiDef { emoji: "💪", keywords: "muscle fitness workout", category: "Life" },
    EmojiDef { emoji: "🏃", keywords: "run exercise", category: "Life" },
    EmojiDef { emoji: "🧘", keywords: "yoga meditate zen", category: "Life" },
    EmojiDef { emoji: "❤️", keywords: "heart love favorite", category: "Life" },
    EmojiDef { emoji: "💜", keywords: "purple heart", category: "Life" },
    EmojiDef { emoji: "😊", keywords: "smile happy", category: "Life" },
    EmojiDef { emoji: "🤔", keywords: "thinking idea", category: "Life" },
    EmojiDef { emoji: "💰", keywords: "money budget finance", category: "Life" },
    EmojiDef { emoji: "🛒", keywords: "cart shopping", category: "Life" },
    EmojiDef { emoji: "🍳", keywords: "cooking food recipe", category: "Life" },
    EmojiDef { emoji: "🎬", keywords: "movie film video", category: "Life" },
    EmojiDef { emoji: "📷", keywords: "camera photo", category: "Life" },
    EmojiDef { emoji: "🌍", keywords: "earth world", category: "Life" },
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_emoji_database_completeness() {
        assert!(EMOJI_DATABASE.len() > 100);
        assert!(EMOJI_DATABASE.iter().any(|e| e.emoji == "📁"));
        assert!(EMOJI_DATABASE.iter().any(|e| e.emoji == "🚀"));
    }

    #[test]
    fn test_emoji_search_filtering() {
        let query = "rocket";
        let matches: Vec<_> = EMOJI_DATABASE
            .iter()
            .filter(|e| e.keywords.contains(query))
            .collect();
        assert!(!matches.is_empty());
        assert_eq!(matches[0].emoji, "🚀");
    }
}
