use std::path::{Path, PathBuf};

use lofty::config::WriteOptions;
use lofty::file::{AudioFile, FileType, TaggedFile, TaggedFileExt};
use lofty::tag::{ItemKey, ItemValue, Tag, TagItem, TagType};

/// Every tag type known to lofty.
pub const ALL_TAG_TYPES: [TagType; 7] = [
    TagType::Ape,
    TagType::Id3v1,
    TagType::Id3v2,
    TagType::Mp4Ilst,
    TagType::VorbisComments,
    TagType::RiffInfo,
    TagType::AiffText,
];

/// The common fields shown by the simplified editor.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum CommonField {
    Title,
    Artist,
    Album,
    Genre,
    Year,
    Track,
    TrackTotal,
    Disc,
    DiscTotal,
    Comment,
}

impl CommonField {
    pub const ALL: [CommonField; 10] = [
        CommonField::Title,
        CommonField::Artist,
        CommonField::Album,
        CommonField::Genre,
        CommonField::Year,
        CommonField::Track,
        CommonField::TrackTotal,
        CommonField::Disc,
        CommonField::DiscTotal,
        CommonField::Comment,
    ];

    pub fn is_numeric(self) -> bool {
        matches!(
            self,
            CommonField::Year
                | CommonField::Track
                | CommonField::TrackTotal
                | CommonField::Disc
                | CommonField::DiscTotal
        )
    }

    fn key(self) -> Option<ItemKey> {
        Some(match self {
            CommonField::Title => ItemKey::TrackTitle,
            CommonField::Artist => ItemKey::TrackArtist,
            CommonField::Album => ItemKey::AlbumTitle,
            CommonField::Genre => ItemKey::Genre,
            CommonField::Year => return None,
            CommonField::Track => ItemKey::TrackNumber,
            CommonField::TrackTotal => ItemKey::TrackTotal,
            CommonField::Disc => ItemKey::DiscNumber,
            CommonField::DiscTotal => ItemKey::DiscTotal,
            CommonField::Comment => ItemKey::Comment,
        })
    }
}

/// ID3v1 has a fixed schema and no `ItemKey` mapping in lofty.
pub fn id3v1_key_name(key: &ItemKey) -> Option<&'static str> {
    Some(match key {
        ItemKey::TrackTitle => "Title",
        ItemKey::TrackArtist => "Artist",
        ItemKey::AlbumTitle => "Album",
        ItemKey::Year => "Year",
        ItemKey::Comment => "Comment",
        ItemKey::TrackNumber => "Track",
        ItemKey::Genre => "Genre",
        _ => return None,
    })
}

/// Whether an item key can be represented by a tag type.
pub fn item_key_supported(tag_type: TagType, key: &ItemKey) -> bool {
    if tag_type == TagType::Id3v1 {
        return id3v1_key_name(key).is_some();
    }

    key.map_key(tag_type, false).is_some()
}

/// The format-specific name of an item key.
pub fn item_key_display(tag_type: TagType, key: &ItemKey) -> Option<String> {
    if tag_type == TagType::Id3v1 {
        return id3v1_key_name(key).map(str::to_string);
    }

    key.map_key(tag_type, true).map(str::to_string)
}

/// One tag item, mirrored from `lofty`'s `TagItem`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ItemDraft {
    pub key: ItemKey,
    pub value: ItemValue,
    pub description: String,
    pub lang: [u8; 3],
}

impl ItemDraft {
    pub fn new_blank() -> Self {
        Self {
            key: ItemKey::Unknown(String::new()),
            value: ItemValue::Text(String::new()),
            description: String::new(),
            lang: *b"XXX",
        }
    }

    pub fn text(key: ItemKey, value: String) -> Self {
        Self {
            key,
            value: ItemValue::Text(value),
            description: String::new(),
            lang: *b"XXX",
        }
    }

    pub fn type_label(&self) -> &'static str {
        match self.value {
            ItemValue::Text(_) => "Text",
            ItemValue::Locator(_) => "Locator",
            ItemValue::Binary(_) => "Binary",
        }
    }

    /// The key as lofty would spell it for this tag type.
    pub fn display_key(&self, tag_type: TagType) -> String {
        item_key_display(tag_type, &self.key).unwrap_or_else(|| "?".to_string())
    }

    pub fn text_value(&self) -> Option<&str> {
        match &self.value {
            ItemValue::Text(text) | ItemValue::Locator(text) => Some(text),
            ItemValue::Binary(_) => None,
        }
    }

    pub fn preview(&self) -> String {
        match &self.value {
            ItemValue::Text(text) | ItemValue::Locator(text) => {
                let text = text.replace('\n', " ");
                if text.chars().count() > 80 {
                    let truncated: String = text.chars().take(80).collect();
                    format!("{truncated}…")
                } else if text.is_empty() {
                    "(empty)".to_string()
                } else {
                    text
                }
            }
            ItemValue::Binary(bytes) => format!("{} bytes", bytes.len()),
        }
    }
}

/// One tag, mirrored from `lofty`'s `Tag`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TagDraft {
    pub tag_type: TagType,
    pub items: Vec<ItemDraft>,
}

impl TagDraft {
    pub fn new(tag_type: TagType) -> Self {
        Self {
            tag_type,
            items: Vec::new(),
        }
    }

    fn from_tag(tag: &Tag) -> Self {
        Self {
            tag_type: tag.tag_type(),
            items: tag
                .items()
                .map(|item| ItemDraft {
                    key: item.key().clone(),
                    value: item.value().clone(),
                    description: item.description().to_string(),
                    lang: *item.lang(),
                })
                .collect(),
        }
    }

    fn item(&self, index: usize) -> Option<&ItemDraft> {
        self.items.get(index)
    }

    fn item_mut(&mut self, index: usize) -> Option<&mut ItemDraft> {
        self.items.get_mut(index)
    }

    fn text_of(&self, key: &ItemKey) -> Option<String> {
        self.items
            .iter()
            .find(|item| &item.key == key)
            .and_then(|item| item.text_value())
            .map(str::to_string)
    }

    fn number_of(&self, key: &ItemKey) -> Option<u32> {
        self.text_of(key)?.parse().ok()
    }

    fn set_text(&mut self, key: &ItemKey, value: &str) {
        if value.is_empty() {
            self.remove_key(key);
            return;
        }

        if let Some(item) = self.items.iter_mut().find(|item| &item.key == key) {
            item.value = ItemValue::Text(value.to_string());
        } else {
            self.items
                .push(ItemDraft::text(key.clone(), value.to_string()));
        }
    }

    fn remove_key(&mut self, key: &ItemKey) {
        self.items.retain(|item| &item.key != key);
    }

    pub fn supports_common(&self, field: CommonField) -> bool {
        match field.key() {
            Some(key) => item_key_supported(self.tag_type, &key),
            None => {
                item_key_supported(self.tag_type, &ItemKey::Year)
                    || item_key_supported(self.tag_type, &ItemKey::RecordingDate)
            }
        }
    }

    pub fn common_text(&self, field: CommonField) -> String {
        match field {
            CommonField::Year => self
                .text_of(&ItemKey::Year)
                .or_else(|| self.text_of(&ItemKey::RecordingDate))
                .unwrap_or_default(),
            _ => field
                .key()
                .and_then(|key| self.text_of(&key))
                .unwrap_or_default(),
        }
    }

    pub fn common_number(&self, field: CommonField) -> Option<u32> {
        match field {
            CommonField::Year => self.year_number(),
            _ => field.key().and_then(|key| self.number_of(&key)),
        }
    }

    fn year_number(&self) -> Option<u32> {
        let text = self
            .text_of(&ItemKey::Year)
            .or_else(|| self.text_of(&ItemKey::RecordingDate))?;

        let digits: String = text
            .chars()
            .skip_while(|c| c.is_whitespace())
            .take_while(char::is_ascii_digit)
            .take(4)
            .collect();
        if digits.len() == 4 {
            digits.parse().ok()
        } else {
            None
        }
    }

    pub fn set_common_text(&mut self, field: CommonField, value: &str) {
        if let Some(key) = field.key() {
            self.set_text(&key, value);
        }
    }

    pub fn set_common_number(&mut self, field: CommonField, value: Option<u32>) {
        if field == CommonField::Year {
            self.set_year(value);
            return;
        }

        let Some(key) = field.key() else {
            return;
        };

        match value {
            Some(value) => self.set_text(&key, &value.to_string()),
            None => self.remove_key(&key),
        }
    }

    fn set_year(&mut self, value: Option<u32>) {
        let Some(value) = value else {
            self.remove_key(&ItemKey::Year);
            self.remove_key(&ItemKey::RecordingDate);
            return;
        };

        // Keep the month/day part of an existing full date.
        if let Some(item) = self
            .items
            .iter_mut()
            .find(|item| item.key == ItemKey::RecordingDate)
            && let Some(text) = item.text_value()
        {
            let suffix = if text.len() >= 4 { &text[4..] } else { "" };
            item.value = ItemValue::Text(format!("{value}{suffix}"));
            return;
        }

        let key = if item_key_supported(self.tag_type, &ItemKey::Year) {
            ItemKey::Year
        } else {
            ItemKey::RecordingDate
        };
        self.set_text(&key, &value.to_string());
    }

    /// A missing ID3v1 key, used by the fixed add menu.
    pub fn missing_id3v1_keys(&self) -> Vec<ItemKey> {
        const KEYS: [ItemKey; 7] = [
            ItemKey::TrackTitle,
            ItemKey::TrackArtist,
            ItemKey::AlbumTitle,
            ItemKey::Year,
            ItemKey::Comment,
            ItemKey::TrackNumber,
            ItemKey::Genre,
        ];

        KEYS.into_iter()
            .filter(|key| !self.items.iter().any(|item| &item.key == key))
            .collect()
    }
}

/// Compare item lists without caring about their order. Item order is not
/// exposed by the UI, and clearing then retyping a field moves its item.
fn same_items(left: &[ItemDraft], right: &[ItemDraft]) -> bool {
    if left.len() != right.len() {
        return false;
    }

    let mut used = vec![false; right.len()];
    left.iter().all(|item| {
        let found = right
            .iter()
            .enumerate()
            .find(|(index, other)| !used[*index] && *other == item)
            .map(|(index, _)| index);

        match found {
            Some(index) => {
                used[index] = true;
                true
            }
            None => false,
        }
    })
}

/// The loaded file and the editable drafts derived from its tags.
pub struct Document {
    pub path: PathBuf,
    file: TaggedFile,
    pub drafts: Vec<TagDraft>,
    initial: Vec<TagDraft>,
}

impl Document {
    /// Read the whole file once. The drafts are what the UI edits.
    pub fn read(path: &Path) -> Self {
        let file = lofty::read_from_path(path).expect("failed to read audio file");

        let mut drafts: Vec<TagDraft> = file.tags().iter().map(TagDraft::from_tag).collect();
        if drafts.is_empty() {
            drafts.push(TagDraft::new(file.primary_tag_type()));
        }
        let initial = drafts.clone();

        Self {
            path: path.to_path_buf(),
            file,
            drafts,
            initial,
        }
    }

    pub fn is_dirty(&self) -> bool {
        if self.drafts.len() != self.initial.len() {
            return true;
        }

        let mut used = vec![false; self.initial.len()];
        !self.drafts.iter().all(|draft| {
            let found = self
                .initial
                .iter()
                .enumerate()
                .find(|(index, other)| {
                    !used[*index]
                        && other.tag_type == draft.tag_type
                        && same_items(&draft.items, &other.items)
                })
                .map(|(index, _)| index);

            match found {
                Some(index) => {
                    used[index] = true;
                    true
                }
                None => false,
            }
        })
    }

    pub fn is_valid(&self) -> bool {
        self.drafts.iter().all(|draft| {
            draft.items.iter().all(|item| match &item.key {
                ItemKey::Unknown(text) => {
                    !text.is_empty() && !(draft.tag_type == TagType::Id3v2 && text.len() == 4)
                }
                key => item_key_supported(draft.tag_type, key),
            })
        })
    }

    /// The tag the simple editor edits: the file's primary tag, or the first
    /// tag if the file has no primary tag.
    pub fn primary_tag_index(&self) -> Option<usize> {
        if self.drafts.is_empty() {
            return None;
        }

        let primary = self.file.primary_tag_type();
        Some(
            self.drafts
                .iter()
                .position(|draft| draft.tag_type == primary)
                .unwrap_or(0),
        )
    }

    pub fn primary_tag(&self) -> Option<&TagDraft> {
        self.primary_tag_index()
            .and_then(|index| self.drafts.get(index))
    }

    pub fn primary_tag_mut(&mut self) -> Option<&mut TagDraft> {
        let index = self.primary_tag_index()?;
        self.drafts.get_mut(index)
    }

    pub fn common_text(&self, field: CommonField) -> String {
        self.primary_tag()
            .map(|tag| tag.common_text(field))
            .unwrap_or_default()
    }

    pub fn common_number(&self, field: CommonField) -> Option<u32> {
        self.primary_tag().and_then(|tag| tag.common_number(field))
    }

    pub fn common_supported(&self, field: CommonField) -> bool {
        self.primary_tag()
            .is_some_and(|tag| tag.supports_common(field))
    }

    pub fn set_common_text(&mut self, field: CommonField, value: &str) {
        if let Some(tag) = self.primary_tag_mut() {
            tag.set_common_text(field, value);
        }
    }

    pub fn set_common_number(&mut self, field: CommonField, value: Option<u32>) {
        if let Some(tag) = self.primary_tag_mut() {
            tag.set_common_number(field, value);
        }
    }

    pub fn tag(&self, tag_index: usize) -> Option<&TagDraft> {
        self.drafts.get(tag_index)
    }

    pub fn item(&self, tag_index: usize, item_index: usize) -> Option<&ItemDraft> {
        self.drafts.get(tag_index)?.item(item_index)
    }

    pub fn item_mut(&mut self, tag_index: usize, item_index: usize) -> Option<&mut ItemDraft> {
        self.drafts.get_mut(tag_index)?.item_mut(item_index)
    }

    pub fn add_item(&mut self, tag_index: usize, item: ItemDraft) -> Option<usize> {
        let tag = self.drafts.get_mut(tag_index)?;
        tag.items.push(item);
        Some(tag.items.len() - 1)
    }

    pub fn remove_item(&mut self, tag_index: usize, item_index: usize) {
        if let Some(tag) = self.drafts.get_mut(tag_index)
            && item_index < tag.items.len()
        {
            tag.items.remove(item_index);
        }
    }

    pub fn add_tag(&mut self, tag_type: TagType) {
        self.drafts.push(TagDraft::new(tag_type));
    }

    pub fn remove_tag(&mut self, tag_index: usize) {
        if tag_index < self.drafts.len() {
            self.drafts.remove(tag_index);
        }
    }

    /// Tag types this file can write but does not have yet.
    pub fn missing_tag_types(&self) -> Vec<TagType> {
        let file_type = self.file.file_type();
        ALL_TAG_TYPES
            .into_iter()
            .filter(|tag_type| file_type.supports_tag_type(*tag_type))
            .filter(|tag_type| self.is_tag_type_writable(*tag_type))
            .filter(|tag_type| !self.drafts.iter().any(|draft| draft.tag_type == *tag_type))
            .collect()
    }

    /// Some containers can only read certain tags.
    pub fn is_tag_type_writable(&self, tag_type: TagType) -> bool {
        !matches!(
            (self.file.file_type(), tag_type),
            (
                FileType::Ape | FileType::Mpc | FileType::Flac,
                TagType::Id3v2
            ) | (FileType::Mpc, TagType::Id3v1)
        )
    }

    /// Apply every draft to the in-memory file, then write it back.
    pub fn save(&mut self) {
        let drafts = self.drafts.clone();

        let existing: Vec<TagType> = self.file.tags().iter().map(Tag::tag_type).collect();
        let mut removed = Vec::new();
        for tag_type in existing {
            if !drafts.iter().any(|draft| draft.tag_type == tag_type) {
                self.file.remove(tag_type);
                removed.push(tag_type);
            }
        }

        // `TaggedFile::save_to` only writes the tags it still contains; it does
        // not erase removed ones from the file.
        for tag_type in removed {
            tag_type
                .remove_from_path(&self.path)
                .expect("failed to remove tag");
        }

        for draft in &drafts {
            if !self.file.contains_tag_type(draft.tag_type) {
                self.file.insert_tag(Tag::new(draft.tag_type));
            }

            let tag = self
                .file
                .tag_mut(draft.tag_type)
                .expect("tag must exist after insertion");

            // Keep pictures and any format-specific companion data.
            tag.retain(|_| false);

            for item in &draft.items {
                let mut tag_item = TagItem::new(item.key.clone(), item.value.clone());
                tag_item.set_description(item.description.clone());
                tag_item.set_lang(item.lang);

                if matches!(item.key, ItemKey::Unknown(_)) {
                    tag.push_unchecked(tag_item);
                } else if !tag.push(tag_item.clone()) {
                    // Known key that this format cannot map: keep it so lofty
                    // reports the problem when writing, rather than dropping it.
                    tag.push_unchecked(tag_item);
                }
            }
        }

        self.file
            .save_to_path(&self.path, WriteOptions::default())
            .expect("failed to save tags");

        self.initial = self.drafts.clone();
    }
}

pub fn tag_type_name(tag_type: TagType) -> &'static str {
    match tag_type {
        TagType::Ape => "APE",
        TagType::Id3v1 => "ID3v1",
        TagType::Id3v2 => "ID3v2",
        TagType::Mp4Ilst => "MP4 ilst",
        TagType::VorbisComments => "Vorbis Comments",
        TagType::RiffInfo => "RIFF INFO",
        TagType::AiffText => "AIFF Text",
        _ => "Unknown",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn same_items_ignores_order_but_not_multiplicity() {
        let title = ItemDraft::text(ItemKey::TrackTitle, "Title".to_string());
        let artist = ItemDraft::text(ItemKey::TrackArtist, "Artist".to_string());

        assert!(same_items(
            &[title.clone(), artist.clone()],
            &[artist.clone(), title.clone()]
        ));
        assert!(!same_items(
            &[title.clone(), title.clone()],
            &[title.clone(), artist.clone()]
        ));
        assert!(!same_items(&[title], &[]));
    }

    #[test]
    fn year_reads_the_first_four_digits() {
        let mut tag = TagDraft::new(TagType::Id3v2);
        tag.set_text(&ItemKey::RecordingDate, " 2017-05-01");
        assert_eq!(tag.common_number(CommonField::Year), Some(2017));

        tag.set_text(&ItemKey::RecordingDate, "17");
        assert_eq!(tag.common_number(CommonField::Year), None);
    }

    #[test]
    fn setting_year_keeps_the_month_and_day() {
        let mut tag = TagDraft::new(TagType::Id3v2);
        tag.set_text(&ItemKey::RecordingDate, "2017-05-01");

        tag.set_common_number(CommonField::Year, Some(1999));
        assert_eq!(
            tag.text_of(&ItemKey::RecordingDate).as_deref(),
            Some("1999-05-01")
        );
    }

    #[test]
    fn setting_year_uses_the_key_the_format_supports() {
        let mut tag = TagDraft::new(TagType::Mp4Ilst);
        tag.set_common_number(CommonField::Year, Some(1999));
        assert_eq!(
            tag.text_of(&ItemKey::RecordingDate).as_deref(),
            Some("1999")
        );

        let mut tag = TagDraft::new(TagType::Id3v1);
        tag.set_common_number(CommonField::Year, Some(1999));
        assert_eq!(tag.text_of(&ItemKey::Year).as_deref(), Some("1999"));
    }

    #[test]
    fn id3v1_supports_only_its_fixed_keys() {
        assert!(item_key_supported(TagType::Id3v1, &ItemKey::TrackTitle));
        assert!(item_key_supported(TagType::Id3v1, &ItemKey::Genre));
        assert!(!item_key_supported(TagType::Id3v1, &ItemKey::AlbumArtist));
    }
}
