use std::borrow::Cow;
use std::path::Path;

use lofty::config::WriteOptions;
use lofty::file::{AudioFile, TaggedFileExt};
use lofty::tag::{Accessor, Tag, TagType};

/// The metadata fields exposed by the GUI.
pub struct Metadata {
    pub title: String,
    pub artist: String,
    pub album: String,
    pub genre: String,
    pub year: Option<u32>,
    pub track: Option<u32>,
    pub track_total: Option<u32>,
    pub disc: Option<u32>,
    pub disc_total: Option<u32>,
    pub comment: String,
}

fn string_of(value: Option<Cow<'_, str>>) -> String {
    value.map(Cow::into_owned).unwrap_or_default()
}

impl Metadata {
    /// Read a file's tags into the model (step 1).
    pub fn read(path: &Path) -> Self {
        let file = lofty::read_from_path(path).expect("failed to read audio file");
        let tag = file.primary_tag().or_else(|| file.first_tag());
        Self {
            title: string_of(tag.and_then(|t| t.title())),
            artist: string_of(tag.and_then(|t| t.artist())),
            album: string_of(tag.and_then(|t| t.album())),
            genre: string_of(tag.and_then(|t| t.genre())),
            year: tag.and_then(|t| t.year()),
            track: tag.and_then(|t| t.track()),
            track_total: tag.and_then(|t| t.track_total()),
            disc: tag.and_then(|t| t.disk()),
            disc_total: tag.and_then(|t| t.disk_total()),
            comment: string_of(tag.and_then(|t| t.comment())),
        }
    }

    /// Apply the model to the file, replacing the well known tags (step 3).
    pub fn write(&self, path: &Path) {
        let mut file = lofty::read_from_path(path).expect("failed to re-read audio file");
        if file.tags().is_empty() {
            file.insert_tag(Tag::new(file.primary_tag_type()));
        }

        // Apply to every tag the file has (e.g. ID3v2 and ID3v1) so no stale
        // duplicate keeps an old value.
        let tag_types: Vec<TagType> = file.tags().iter().map(|tag| tag.tag_type()).collect();
        for tag_type in tag_types {
            let tag = file.tag_mut(tag_type).expect("tag must exist");
            self.apply(tag);
        }

        file.save_to_path(path, WriteOptions::default())
            .expect("failed to save tags");
    }

    fn apply(&self, tag: &mut Tag) {
        macro_rules! set_text {
            ($field:ident, $remove:ident, $set:ident) => {
                if self.$field.is_empty() {
                    tag.$remove();
                } else {
                    tag.$set(self.$field.clone());
                }
            };
        }
        macro_rules! set_number {
            ($field:ident, $remove:ident, $set:ident) => {
                match self.$field {
                    Some(value) => tag.$set(value),
                    None => tag.$remove(),
                }
            };
        }

        set_text!(title, remove_title, set_title);
        set_text!(artist, remove_artist, set_artist);
        set_text!(album, remove_album, set_album);
        set_text!(genre, remove_genre, set_genre);
        set_number!(year, remove_year, set_year);
        set_number!(track, remove_track, set_track);
        set_number!(track_total, remove_track_total, set_track_total);
        set_number!(disc, remove_disk, set_disk);
        set_number!(disc_total, remove_disk_total, set_disk_total);
        set_text!(comment, remove_comment, set_comment);
    }
}
