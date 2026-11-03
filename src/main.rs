mod model;

use std::path::PathBuf;

use adw::gtk;
use adw::prelude::*;
use adw::{
    Application, ApplicationWindow, EntryRow, HeaderBar, PreferencesGroup, PreferencesPage,
    ToolbarView, WindowTitle,
};

use model::Metadata;

/// The editable text fields of the window.
struct Form {
    title: EntryRow,
    artist: EntryRow,
    album: EntryRow,
    genre: EntryRow,
    year: EntryRow,
    track: EntryRow,
    track_total: EntryRow,
    disc: EntryRow,
    disc_total: EntryRow,
    comment: EntryRow,
}

fn text_row(label: &str, value: &str) -> EntryRow {
    EntryRow::builder().title(label).text(value).build()
}

fn number_row(label: &str, value: Option<u32>) -> EntryRow {
    EntryRow::builder()
        .title(label)
        .text(value.map(|v| v.to_string()).unwrap_or_default())
        .input_purpose(gtk::InputPurpose::Digits)
        .build()
}

fn number_of(row: &EntryRow) -> Option<u32> {
    let text = row.text();
    let text = text.trim();
    (!text.is_empty()).then(|| text.parse().expect("invalid number"))
}

impl Form {
    fn new(model: &Metadata) -> Self {
        Self {
            title: text_row("Title", &model.title),
            artist: text_row("Artist", &model.artist),
            album: text_row("Album", &model.album),
            genre: text_row("Genre", &model.genre),
            year: number_row("Year", model.year),
            track: number_row("Track", model.track),
            track_total: number_row("Total tracks", model.track_total),
            disc: number_row("Disc", model.disc),
            disc_total: number_row("Total discs", model.disc_total),
            comment: text_row("Comment", &model.comment),
        }
    }

    fn add_to(&self, page: &PreferencesPage) {
        let group = PreferencesGroup::builder().title("Metadata").build();
        group.add(&self.title);
        group.add(&self.artist);
        group.add(&self.album);
        group.add(&self.genre);
        group.add(&self.year);
        group.add(&self.track);
        group.add(&self.track_total);
        group.add(&self.disc);
        group.add(&self.disc_total);
        group.add(&self.comment);
        page.add(&group);
    }

    /// Collect the fields back into the model (step 2 -> 3).
    fn model(&self) -> Metadata {
        Metadata {
            title: self.title.text().to_string(),
            artist: self.artist.text().to_string(),
            album: self.album.text().to_string(),
            genre: self.genre.text().to_string(),
            year: number_of(&self.year),
            track: number_of(&self.track),
            track_total: number_of(&self.track_total),
            disc: number_of(&self.disc),
            disc_total: number_of(&self.disc_total),
            comment: self.comment.text().to_string(),
        }
    }
}

fn main() {
    let path = PathBuf::from(
        std::env::args()
            .nth(1)
            .expect("usage: mtag-adw <audio-file>"),
    );

    let app = Application::builder()
        .application_id("com.example.MtagAdw")
        .flags(adw::gio::ApplicationFlags::NON_UNIQUE)
        .build();

    app.connect_activate(move |app| {
        let path = path.clone();
        let model = Metadata::read(&path);

        let window = ApplicationWindow::builder()
            .application(app)
            .title("mtag-adw")
            .default_width(520)
            .default_height(640)
            .build();

        let page = PreferencesPage::new();
        let form = Form::new(&model);
        form.add_to(&page);

        let cancel = gtk::Button::with_label("Cancel");
        let save = gtk::Button::with_label("Save");
        save.add_css_class("suggested-action");

        let filename = path
            .file_name()
            .and_then(|name| name.to_str())
            .expect("path has no file name");
        let header = HeaderBar::new();
        header.set_title_widget(Some(&WindowTitle::new(filename, "Edit metadata")));
        header.pack_start(&cancel);
        header.pack_end(&save);

        let toolbar = ToolbarView::new();
        toolbar.add_top_bar(&header);
        toolbar.set_content(Some(&page));
        window.set_content(Some(&toolbar));

        let win = window.clone();
        cancel.connect_clicked(move |_| win.close());

        let win = window.clone();
        let save_path = path.clone();
        save.connect_clicked(move |_| {
            form.model().write(&save_path);
            win.close();
        });

        window.present();
    });

    // The file path is ours, not a GTK file argument.
    app.run_with_args::<&str>(&["mtag-adw"]);
}
