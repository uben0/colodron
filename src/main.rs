mod model;

use std::path::PathBuf;

use adw::gtk;
use adw::prelude::*;
use adw::{
    Application, ApplicationWindow, EntryRow, HeaderBar, PreferencesGroup, PreferencesPage,
    ToolbarView, WindowTitle,
};

use model::Metadata;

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
            .default_width(500)
            .default_height(300)
            .build();

        let title_row = EntryRow::builder().title("Title").text(model.title).build();
        let artist_row = EntryRow::builder()
            .title("Artist")
            .text(model.artist)
            .build();

        let group = PreferencesGroup::new();
        group.add(&title_row);
        group.add(&artist_row);

        let page = PreferencesPage::new();
        page.add(&group);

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
            let model = Metadata {
                title: title_row.text().to_string(),
                artist: artist_row.text().to_string(),
            };
            model.write(&save_path);
            win.close();
        });

        window.present();
    });

    // The file path is ours, not a GTK file argument.
    app.run_with_args::<&str>(&["mtag-adw"]);
}
