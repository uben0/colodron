mod model;

use std::num::ParseIntError;
use std::path::PathBuf;
use std::rc::Rc;

use adw::glib;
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

fn parse_number(row: &EntryRow) -> Result<Option<u32>, ParseIntError> {
    let text = row.text();
    let text = text.trim();
    if text.is_empty() {
        Ok(None)
    } else {
        text.parse().map(Some)
    }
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
        let group = PreferencesGroup::builder().build();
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

    fn rows(&self) -> [&EntryRow; 10] {
        [
            &self.title,
            &self.artist,
            &self.album,
            &self.genre,
            &self.year,
            &self.track,
            &self.track_total,
            &self.disc,
            &self.disc_total,
            &self.comment,
        ]
    }

    /// Raw text of every field, used to detect changes.
    fn values(&self) -> Vec<String> {
        self.rows()
            .iter()
            .map(|row| row.text().to_string())
            .collect()
    }

    /// Whether every numeric field is empty or parsable.
    fn valid(&self) -> bool {
        [
            &self.year,
            &self.track,
            &self.track_total,
            &self.disc,
            &self.disc_total,
        ]
        .iter()
        .all(|row| parse_number(row).is_ok())
    }

    /// Collect the fields back into the model (step 2 -> 3).
    fn model(&self) -> Metadata {
        Metadata {
            title: self.title.text().to_string(),
            artist: self.artist.text().to_string(),
            album: self.album.text().to_string(),
            genre: self.genre.text().to_string(),
            year: parse_number(&self.year).expect("invalid number"),
            track: parse_number(&self.track).expect("invalid number"),
            track_total: parse_number(&self.track_total).expect("invalid number"),
            disc: parse_number(&self.disc).expect("invalid number"),
            disc_total: parse_number(&self.disc_total).expect("invalid number"),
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
            .default_width(460)
            .default_height(720)
            .build();

        let page = PreferencesPage::new();
        let form = Rc::new(Form::new(&model));
        form.add_to(&page);
        let initial = Rc::new(form.values());

        let filename = path
            .file_name()
            .and_then(|name| name.to_str())
            .expect("path has no file name");
        let header = HeaderBar::new();
        header.set_title_widget(Some(&WindowTitle::new("Edit metadata", filename)));

        let save = gtk::Button::with_label("Save");
        save.add_css_class("suggested-action");
        save.set_sensitive(false);
        let action_bar = gtk::ActionBar::new();
        action_bar.pack_end(&save);

        let toolbar = ToolbarView::new();
        toolbar.add_top_bar(&header);
        toolbar.add_bottom_bar(&action_bar);
        toolbar.set_content(Some(&page));
        window.set_content(Some(&toolbar));

        // Enter saves (when there is something to save), Escape closes.
        let keys = gtk::EventControllerKey::new();
        keys.set_propagation_phase(gtk::PropagationPhase::Capture);
        let win = window.clone();
        let key_save = save.clone();
        keys.connect_key_pressed(move |_, key, _, _| match key {
            gtk::gdk::Key::Return | gtk::gdk::Key::KP_Enter => {
                if key_save.is_sensitive() {
                    key_save.emit_clicked();
                }
                glib::Propagation::Stop
            }
            gtk::gdk::Key::Escape => {
                win.close();
                glib::Propagation::Stop
            }
            _ => glib::Propagation::Proceed,
        });
        window.add_controller(keys);

        for row in form.rows() {
            let form = Rc::clone(&form);
            let initial = Rc::clone(&initial);
            let save = save.clone();
            row.connect_changed(move |_| {
                save.set_sensitive(form.valid() && form.values() != *initial);
            });
        }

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
