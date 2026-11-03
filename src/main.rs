mod model;

use std::cell::{Cell, RefCell};
use std::collections::HashSet;
use std::path::PathBuf;
use std::rc::Rc;

use adw::glib;
use adw::gtk;
use adw::prelude::*;
use adw::{
    ActionRow, Application, ApplicationWindow, ComboRow, EntryRow, ExpanderRow, HeaderBar,
    PreferencesGroup, PreferencesPage, ToolbarView, WindowTitle,
};

use lofty::tag::{ItemKey, ItemValue, TagType};

use model::{CommonField, Document, ItemDraft, id3v1_key_name, tag_type_name};

const ID3V1_KEYS: [ItemKey; 7] = [
    ItemKey::TrackTitle,
    ItemKey::TrackArtist,
    ItemKey::AlbumTitle,
    ItemKey::Year,
    ItemKey::Comment,
    ItemKey::TrackNumber,
    ItemKey::Genre,
];

fn text_row(label: &str, value: &str) -> EntryRow {
    EntryRow::builder().title(label).text(value).build()
}

fn delete_item_button() -> gtk::Button {
    let button = gtk::Button::from_icon_name("user-trash-symbolic");
    button.add_css_class("flat");
    button.set_valign(gtk::Align::Center);
    button.set_tooltip_text(Some("Delete item"));
    button
}

fn delete_tag_button() -> gtk::Button {
    let button = gtk::Button::from_icon_name("user-trash-symbolic");
    button.add_css_class("flat");
    button.set_valign(gtk::Align::Center);
    button.set_tooltip_text(Some("Delete tag type"));
    button
}

fn add_item_button() -> gtk::Button {
    let button = gtk::Button::from_icon_name("list-add-symbolic");
    button.add_css_class("flat");
    button.set_valign(gtk::Align::Center);
    button.set_tooltip_text(Some("Add item"));
    button
}

fn item_key_title(item: &ItemDraft, tag_type: TagType) -> String {
    let key = item.display_key(tag_type);
    if key.is_empty() {
        "(empty key)".to_string()
    } else {
        key
    }
}

fn item_summary(item: &ItemDraft) -> String {
    format!("{} · {}", item.preview(), item.type_label())
}

fn update_save(
    doc: &Rc<RefCell<Document>>,
    save: &gtk::Button,
    invalid: &Rc<RefCell<HashSet<CommonField>>>,
) {
    let (valid, dirty) = {
        let doc = doc.borrow();
        (doc.is_valid(), doc.is_dirty())
    };
    save.set_sensitive(valid && dirty && invalid.borrow().is_empty());
}

fn refresh_item_summary(
    row: &ExpanderRow,
    doc: &Rc<RefCell<Document>>,
    tag_index: usize,
    item_index: usize,
) {
    let summary = {
        let doc = doc.borrow();
        doc.item(tag_index, item_index).and_then(|item| {
            doc.tag(tag_index)
                .map(|tag| (item_key_title(item, tag.tag_type), item_summary(item)))
        })
    };

    if let Some((title, subtitle)) = summary {
        row.set_title(&title);
        row.set_subtitle(&subtitle);
    }
}

/// The ten-field convenience editor over the primary tag draft.
struct Form {
    /// Set while `load` writes into the rows, so the `changed` handlers don't
    /// write the displayed values back into the drafts.
    loading: Rc<Cell<bool>>,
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

impl Form {
    fn new() -> Self {
        Self {
            loading: Rc::new(Cell::new(false)),
            title: text_row("Title", ""),
            artist: text_row("Artist", ""),
            album: text_row("Album", ""),
            genre: text_row("Genre", ""),
            year: EntryRow::builder()
                .title("Year")
                .input_purpose(gtk::InputPurpose::Digits)
                .build(),
            track: EntryRow::builder()
                .title("Track")
                .input_purpose(gtk::InputPurpose::Digits)
                .build(),
            track_total: EntryRow::builder()
                .title("Total tracks")
                .input_purpose(gtk::InputPurpose::Digits)
                .build(),
            disc: EntryRow::builder()
                .title("Disc")
                .input_purpose(gtk::InputPurpose::Digits)
                .build(),
            disc_total: EntryRow::builder()
                .title("Total discs")
                .input_purpose(gtk::InputPurpose::Digits)
                .build(),
            comment: text_row("Comment", ""),
        }
    }

    fn row(&self, field: CommonField) -> &EntryRow {
        match field {
            CommonField::Title => &self.title,
            CommonField::Artist => &self.artist,
            CommonField::Album => &self.album,
            CommonField::Genre => &self.genre,
            CommonField::Year => &self.year,
            CommonField::Track => &self.track,
            CommonField::TrackTotal => &self.track_total,
            CommonField::Disc => &self.disc,
            CommonField::DiscTotal => &self.disc_total,
            CommonField::Comment => &self.comment,
        }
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

    /// Refresh the form from the shared drafts without touching them.
    fn load(&self, doc: &Rc<RefCell<Document>>, invalid: &Rc<RefCell<HashSet<CommonField>>>) {
        let values: Vec<(CommonField, String, bool)> = {
            let doc = doc.borrow();
            CommonField::ALL
                .iter()
                .map(|&field| {
                    let value = if field.is_numeric() {
                        doc.common_number(field)
                            .map(|number| number.to_string())
                            .unwrap_or_default()
                    } else {
                        doc.common_text(field)
                    };
                    (field, value, doc.common_supported(field))
                })
                .collect()
        };

        self.loading.set(true);
        for (field, value, supported) in values {
            let row = self.row(field);
            row.set_sensitive(supported);
            row.set_text(&value);
        }
        self.loading.set(false);

        invalid.borrow_mut().clear();
    }

    fn add_to(&self, page: &PreferencesPage) {
        let group = PreferencesGroup::new();
        for row in self.rows() {
            group.add(row);
        }
        page.add(&group);
    }
}

/// The model-first "All Tags" view.
#[derive(Clone)]
struct AllTags {
    inner: Rc<AllTagsInner>,
}

struct AllTagsInner {
    page: PreferencesPage,
    doc: Rc<RefCell<Document>>,
    save: gtk::Button,
    invalid: Rc<RefCell<HashSet<CommonField>>>,
    groups: RefCell<Vec<PreferencesGroup>>,
    expand: Cell<Option<(usize, usize)>>,
    scheduled: Cell<bool>,
}

impl AllTags {
    fn new(
        page: PreferencesPage,
        doc: Rc<RefCell<Document>>,
        save: gtk::Button,
        invalid: Rc<RefCell<HashSet<CommonField>>>,
    ) -> Self {
        Self {
            inner: Rc::new(AllTagsInner {
                page,
                doc,
                save,
                invalid,
                groups: RefCell::new(Vec::new()),
                expand: Cell::new(None),
                scheduled: Cell::new(false),
            }),
        }
    }

    fn refresh_save(&self) {
        update_save(&self.inner.doc, &self.inner.save, &self.inner.invalid);
    }

    fn schedule_rebuild(&self) {
        if self.inner.scheduled.replace(true) {
            return;
        }

        let this = self.clone();
        glib::idle_add_local_once(move || {
            this.inner.scheduled.set(false);
            this.rebuild();
        });
    }

    fn rebuild(&self) {
        let old = std::mem::take(&mut *self.inner.groups.borrow_mut());
        for group in old {
            self.inner.page.remove(&group);
        }

        let tag_count = self.inner.doc.borrow().drafts.len();
        for tag_index in 0..tag_count {
            let group = self.build_tag_group(tag_index);
            self.inner.page.add(&group);
            self.inner.groups.borrow_mut().push(group);
        }

        if let Some(group) = self.build_add_tag_group() {
            self.inner.page.add(&group);
            self.inner.groups.borrow_mut().push(group);
        }
    }

    fn build_tag_group(&self, tag_index: usize) -> PreferencesGroup {
        let (tag_type, items, writable) = {
            let doc = self.inner.doc.borrow();
            let tag = doc.tag(tag_index).expect("tag index is in range");
            (
                tag.tag_type,
                tag.items.clone(),
                doc.is_tag_type_writable(tag.tag_type),
            )
        };

        let description = if writable {
            format!("{} items", items.len())
        } else {
            format!("{} items · read-only", items.len())
        };
        let group = PreferencesGroup::builder()
            .title(tag_type_name(tag_type))
            .description(description)
            .build();

        if writable {
            let buttons = gtk::Box::new(gtk::Orientation::Horizontal, 6);
            let add = add_item_button();
            let remove = delete_tag_button();
            buttons.append(&add);
            buttons.append(&remove);
            group.set_header_suffix(Some(&buttons));

            if tag_type == TagType::Id3v1 {
                self.connect_id3v1_add(&add, tag_index);
            } else {
                self.connect_add_item(&add, tag_index);
            }

            let this = self.clone();
            remove.connect_clicked(move |_| {
                this.inner.doc.borrow_mut().remove_tag(tag_index);
                this.schedule_rebuild();
                this.refresh_save();
            });
        }

        for (item_index, item) in items.iter().enumerate() {
            if matches!(item.value, ItemValue::Binary(_)) {
                self.add_binary_row(&group, tag_index, item_index, item, writable);
            } else {
                self.add_text_row(&group, tag_index, item_index, item, writable);
            }
        }

        group
    }

    fn connect_add_item(&self, button: &gtk::Button, tag_index: usize) {
        let this = self.clone();
        button.connect_clicked(move |_| {
            let item_index = {
                let mut doc = this.inner.doc.borrow_mut();
                doc.add_item(tag_index, ItemDraft::new_blank())
            };

            if let Some(item_index) = item_index {
                this.inner.expand.set(Some((tag_index, item_index)));
                this.schedule_rebuild();
                this.refresh_save();
            }
        });
    }

    fn connect_id3v1_add(&self, button: &gtk::Button, tag_index: usize) {
        let this = self.clone();
        button.connect_clicked(move |button| {
            let missing = {
                let doc = this.inner.doc.borrow();
                doc.tag(tag_index)
                    .map(|tag| tag.missing_id3v1_keys())
                    .unwrap_or_default()
            };

            let popover = gtk::Popover::new();
            popover.set_parent(button);
            popover.set_has_arrow(true);
            popover.connect_closed(gtk::Popover::unparent);

            let content = gtk::Box::new(gtk::Orientation::Vertical, 4);
            content.set_margin_top(6);
            content.set_margin_bottom(6);
            content.set_margin_start(6);
            content.set_margin_end(6);
            content.set_width_request(200);

            if missing.is_empty() {
                let label = gtk::Label::new(Some("All ID3v1 fields are present"));
                label.add_css_class("dim-label");
                content.append(&label);
            }

            for key in missing {
                let label = id3v1_key_name(&key).unwrap_or("?").to_string();
                let button = gtk::Button::with_label(&label);
                button.add_css_class("flat");
                button.set_halign(gtk::Align::Fill);

                let this = this.clone();
                let popover = popover.clone();
                button.connect_clicked(move |_| {
                    let item_index = {
                        let mut doc = this.inner.doc.borrow_mut();
                        doc.add_item(tag_index, ItemDraft::text(key.clone(), String::new()))
                    };

                    if let Some(item_index) = item_index {
                        this.inner.expand.set(Some((tag_index, item_index)));
                        popover.popdown();
                        this.schedule_rebuild();
                        this.refresh_save();
                    }
                });

                content.append(&button);
            }

            popover.set_child(Some(&content));
            popover.popup();
        });
    }

    fn add_binary_row(
        &self,
        group: &PreferencesGroup,
        tag_index: usize,
        item_index: usize,
        item: &ItemDraft,
        writable: bool,
    ) {
        let tag_type = self
            .inner
            .doc
            .borrow()
            .tag(tag_index)
            .expect("tag index is in range")
            .tag_type;
        let bytes = match &item.value {
            ItemValue::Binary(bytes) => bytes.len(),
            _ => 0,
        };
        let row = ActionRow::builder()
            .title(item_key_title(item, tag_type))
            .subtitle(format!("Binary · {bytes} bytes · read-only"))
            .build();

        if writable {
            let remove = delete_item_button();
            row.add_suffix(&remove);

            let this = self.clone();
            remove.connect_clicked(move |_| {
                this.inner
                    .doc
                    .borrow_mut()
                    .remove_item(tag_index, item_index);
                this.schedule_rebuild();
                this.refresh_save();
            });
        }

        group.add(&row);
    }

    fn add_text_row(
        &self,
        group: &PreferencesGroup,
        tag_index: usize,
        item_index: usize,
        item: &ItemDraft,
        writable: bool,
    ) {
        let tag_type = self
            .inner
            .doc
            .borrow()
            .tag(tag_index)
            .expect("tag index is in range")
            .tag_type;

        let expander = ExpanderRow::builder()
            .title(item_key_title(item, tag_type))
            .subtitle(item_summary(item))
            .show_enable_switch(false)
            .build();
        expander.set_enable_expansion(true);

        if self.inner.expand.get() == Some((tag_index, item_index)) {
            self.inner.expand.set(None);
            expander.set_expanded(true);
        }

        if tag_type == TagType::Id3v1 {
            let combo = ComboRow::builder().title("Key").build();
            let labels: Vec<&str> = ID3V1_KEYS
                .iter()
                .map(|key| id3v1_key_name(key).unwrap_or("?"))
                .collect();
            let model = gtk::StringList::new(&labels);
            combo.set_model(Some(&model));
            if let Some(selected) = ID3V1_KEYS.iter().position(|key| *key == item.key) {
                combo.set_selected(selected as u32);
            }
            combo.set_sensitive(writable);

            let this = self.clone();
            let expander_for_key = expander.clone();
            combo.connect_selected_notify(move |combo| {
                let Some(key) = ID3V1_KEYS.get(combo.selected() as usize).cloned() else {
                    return;
                };
                {
                    let mut doc = this.inner.doc.borrow_mut();
                    if let Some(item) = doc.item_mut(tag_index, item_index) {
                        item.key = key;
                    }
                }
                refresh_item_summary(&expander_for_key, &this.inner.doc, tag_index, item_index);
                this.refresh_save();
            });

            expander.add_row(&combo);
        } else {
            let key_row = EntryRow::builder()
                .title("Key")
                .text(item.display_key(tag_type))
                .build();
            key_row.set_sensitive(writable);

            let this = self.clone();
            let expander_for_key = expander.clone();
            key_row.connect_changed(move |entry| {
                let key = ItemKey::from_key(tag_type, entry.text().as_str());
                {
                    let mut doc = this.inner.doc.borrow_mut();
                    if let Some(item) = doc.item_mut(tag_index, item_index) {
                        item.key = key;
                    }
                }
                refresh_item_summary(&expander_for_key, &this.inner.doc, tag_index, item_index);
                this.refresh_save();
            });

            expander.add_row(&key_row);
        }

        let value_label = if matches!(item.value, ItemValue::Locator(_)) {
            "Value (locator)"
        } else {
            "Value"
        };
        let value_row = EntryRow::builder()
            .title(value_label)
            .text(item.text_value().unwrap_or_default())
            .build();
        value_row.set_sensitive(writable);

        let this = self.clone();
        let expander_for_value = expander.clone();
        value_row.connect_changed(move |entry| {
            let text = entry.text().to_string();
            {
                let mut doc = this.inner.doc.borrow_mut();
                if let Some(item) = doc.item_mut(tag_index, item_index) {
                    let locator = matches!(item.value, ItemValue::Locator(_));
                    item.value = if locator {
                        ItemValue::Locator(text)
                    } else {
                        ItemValue::Text(text)
                    };
                }
            }
            refresh_item_summary(&expander_for_value, &this.inner.doc, tag_index, item_index);
            this.refresh_save();
        });
        expander.add_row(&value_row);

        let description_row = EntryRow::builder()
            .title("Description")
            .text(item.description.clone())
            .build();
        description_row.set_sensitive(writable);

        let this = self.clone();
        description_row.connect_changed(move |entry| {
            let mut doc = this.inner.doc.borrow_mut();
            if let Some(item) = doc.item_mut(tag_index, item_index) {
                item.description = entry.text().to_string();
            }
            drop(doc);
            this.refresh_save();
        });
        expander.add_row(&description_row);

        let language_row = EntryRow::builder()
            .title("Language")
            .text(String::from_utf8_lossy(&item.lang).to_string())
            .build();
        language_row.set_sensitive(writable);

        let this = self.clone();
        language_row.connect_changed(move |entry| {
            let text = entry.text();
            let bytes = text.as_bytes();
            let lang = if text.is_empty() {
                Some(*b"XXX")
            } else if bytes.len() == 3 {
                Some([bytes[0], bytes[1], bytes[2]])
            } else {
                None
            };

            if let Some(lang) = lang {
                let mut doc = this.inner.doc.borrow_mut();
                if let Some(item) = doc.item_mut(tag_index, item_index) {
                    item.lang = lang;
                }
                drop(doc);
                this.refresh_save();
            }
        });
        expander.add_row(&language_row);

        if writable {
            let remove = delete_item_button();
            expander.add_suffix(&remove);

            let this = self.clone();
            remove.connect_clicked(move |_| {
                this.inner
                    .doc
                    .borrow_mut()
                    .remove_item(tag_index, item_index);
                this.schedule_rebuild();
                this.refresh_save();
            });
        }

        group.add(&expander);
    }

    fn build_add_tag_group(&self) -> Option<PreferencesGroup> {
        let missing = self.inner.doc.borrow().missing_tag_types();
        if missing.is_empty() {
            return None;
        }

        let group = PreferencesGroup::builder()
            .title("Add tag type")
            .description("Add an empty tag to this file")
            .build();

        for tag_type in missing {
            let row = ActionRow::builder()
                .title(tag_type_name(tag_type))
                .subtitle("Add an empty tag")
                .build();
            let add = add_item_button();
            add.set_tooltip_text(Some("Add tag type"));
            row.add_suffix(&add);

            let this = self.clone();
            add.connect_clicked(move |_| {
                this.inner.doc.borrow_mut().add_tag(tag_type);
                this.schedule_rebuild();
                this.refresh_save();
            });

            group.add(&row);
        }

        Some(group)
    }
}

fn main() {
    let path = PathBuf::from(
        std::env::args()
            .nth(1)
            .expect("usage: colodron <audio-file>"),
    );

    let app = Application::builder()
        .application_id("eu.evvie.Colodron")
        .flags(adw::gio::ApplicationFlags::NON_UNIQUE)
        .build();

    app.connect_activate(move |app| {
        let path = path.clone();
        let doc = Rc::new(RefCell::new(Document::read(&path)));
        let invalid: Rc<RefCell<HashSet<CommonField>>> = Rc::new(RefCell::new(HashSet::new()));

        let window = ApplicationWindow::builder()
            .application(app)
            .title("colodron")
            .default_width(520)
            // .default_height(760)
            .build();

        let common_page = PreferencesPage::new();
        let form = Rc::new(Form::new());
        form.load(&doc, &invalid);
        form.add_to(&common_page);

        let all_page = PreferencesPage::new();
        let all_tags = gtk::Button::with_label("All Tags");
        all_tags.set_tooltip_text(Some("Show all tags"));

        let save = gtk::Button::with_label("Save");
        save.add_css_class("suggested-action");
        save.set_sensitive(false);

        let all_view = AllTags::new(
            all_page.clone(),
            Rc::clone(&doc),
            save.clone(),
            Rc::clone(&invalid),
        );
        all_view.rebuild();

        let stack = gtk::Stack::builder().vhomogeneous(false).build();
        stack.add_named(&common_page, Some("common"));
        stack.add_named(&all_page, Some("all"));

        let filename = path
            .file_name()
            .and_then(|name| name.to_str())
            .expect("path has no file name")
            .to_string();
        let window_title = WindowTitle::new("Edit metadata", &filename);
        let header = HeaderBar::new();
        header.set_title_widget(Some(&window_title));

        let action_bar = gtk::ActionBar::new();
        action_bar.pack_start(&all_tags);
        action_bar.pack_end(&save);

        let toolbar = ToolbarView::new();
        toolbar.add_top_bar(&header);
        toolbar.add_bottom_bar(&action_bar);
        toolbar.set_content(Some(&stack));
        window.set_content(Some(&toolbar));

        // Keep the button label and header title in sync with the visible view.
        let all_tags_for_view = all_tags.clone();
        let title_for_view = window_title.clone();
        let filename_for_view = filename.clone();
        stack.connect_visible_child_name_notify(move |stack| {
            let showing_all = stack.visible_child_name().as_deref() == Some("all");
            all_tags_for_view.set_label(if showing_all { "Back" } else { "All Tags" });
            all_tags_for_view.set_tooltip_text(Some(if showing_all {
                "Back to metadata"
            } else {
                "Show all tags"
            }));
            title_for_view.set_title(if showing_all {
                "All tags"
            } else {
                "Edit metadata"
            });
            title_for_view.set_subtitle(&filename_for_view);
        });

        let stack_for_toggle = stack.clone();
        let form_for_toggle = Rc::clone(&form);
        let doc_for_toggle = Rc::clone(&doc);
        let invalid_for_toggle = Rc::clone(&invalid);
        let save_for_toggle = save.clone();
        let all_view_for_toggle = all_view.clone();
        all_tags.connect_clicked(move |_| {
            let showing_all = stack_for_toggle.visible_child_name().as_deref() == Some("all");
            if showing_all {
                stack_for_toggle.set_visible_child_name("common");
                form_for_toggle.load(&doc_for_toggle, &invalid_for_toggle);
                update_save(&doc_for_toggle, &save_for_toggle, &invalid_for_toggle);
            } else {
                all_view_for_toggle.rebuild();
                stack_for_toggle.set_visible_child_name("all");
            }
        });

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

        for field in CommonField::ALL {
            let row = form.row(field);
            let loading = Rc::clone(&form.loading);
            let doc = Rc::clone(&doc);
            let invalid = Rc::clone(&invalid);
            let save = save.clone();
            row.connect_changed(move |row| {
                if loading.get() || !doc.borrow().common_supported(field) {
                    return;
                }

                if field.is_numeric() {
                    let text = row.text();
                    let text = text.trim();
                    let parsed = if text.is_empty() {
                        Ok(None)
                    } else {
                        text.parse::<u32>().map(Some)
                    };

                    match parsed {
                        Ok(value) => {
                            invalid.borrow_mut().remove(&field);
                            doc.borrow_mut().set_common_number(field, value);
                        }
                        Err(_) => {
                            invalid.borrow_mut().insert(field);
                        }
                    }
                } else {
                    doc.borrow_mut().set_common_text(field, row.text().as_str());
                }

                update_save(&doc, &save, &invalid);
            });
        }

        update_save(&doc, &save, &invalid);

        let win = window.clone();
        let save_doc = Rc::clone(&doc);
        save.connect_clicked(move |_| {
            save_doc.borrow_mut().save();
            win.close();
        });

        window.present();
    });

    // The file path is ours, not a GTK file argument.
    app.run_with_args::<&str>(&["colodron"]);
}
