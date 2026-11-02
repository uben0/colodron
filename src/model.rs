use std::path::Path;

use lofty::config::WriteOptions;
use lofty::file::{AudioFile, TaggedFileExt};
use lofty::tag::{Accessor, Tag};

/// The metadata fields exposed by the GUI.
pub struct Metadata {
    pub title: String,
    pub artist: String,
}

impl Metadata {
    /// Read a file's tags into the model (step 1).
    pub fn read(path: &Path) -> Self {
        let file = lofty::read_from_path(path).expect("failed to read audio file");
        let tag = file.primary_tag().or_else(|| file.first_tag());
        Self {
            title: tag
                .and_then(|t| t.title())
                .map(|s| s.into_owned())
                .unwrap_or_default(),
            artist: tag
                .and_then(|t| t.artist())
                .map(|s| s.into_owned())
                .unwrap_or_default(),
        }
    }

    /// Apply the model to the file, replacing title and artist (step 3).
    pub fn write(&self, path: &Path) {
        let mut file = lofty::read_from_path(path).expect("failed to re-read audio file");
        if file.primary_tag().is_none() {
            file.insert_tag(Tag::new(file.primary_tag_type()));
        }
        let tag = file.primary_tag_mut().expect("tag must exist");

        if self.title.is_empty() {
            tag.remove_title();
        } else {
            tag.set_title(self.title.clone());
        }
        if self.artist.is_empty() {
            tag.remove_artist();
        } else {
            tag.set_artist(self.artist.clone());
        }

        file.save_to_path(path, WriteOptions::default())
            .expect("failed to save tags");
    }
}
