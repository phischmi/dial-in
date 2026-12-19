//! German texts.

use super::tr::*;

pub static TR: Tr = Tr {
    nav_home: "Heute",
    nav_coffees: "Bohnen",
    nav_scan: "Karte scannen",
    nav_setups: "Setups",
    nav_settings: "Einstellungen",
    switch_lang: "Switch to English",
    toggle_theme: "Darstellung",
    theme_system: "System",
    theme_light: "Hell",
    theme_dark: "Dunkel",
    source_code: "Quellcode",
    footer_credit: "mit ❤️ und 🤖 programmiert",
    save: "Speichern",
    cancel: "Abbrechen",
    edit: "Bearbeiten",
    delete: "Löschen",
    add: "Hinzufügen",
    notes: "Notizen",
    when: "Wann",
    continue_label: "Weiter",
    appearance: "Darstellung",
    login_title: "Anmelden",
    login_button: "Anmelden",
    setup_title: "dial-in einrichten",
    setup_intro: "Lege das Passwort für die Weboberfläche fest. Zur Sicherheit brauchst du dafür den Einrichtungscode, den dial-in beim Start ins Log schreibt.",
    setup_code: "Einrichtungscode",
    setup_code_hint: "Zu finden mit: docker compose logs dial-in | grep setup",
    setup_button: "Passwort festlegen",
    password: "Passwort",
    new_login_password: "Neues Passwort",
    repeat_password: "Passwort wiederholen",
    current_password: "Aktuelles Passwort",
    change_password: "Passwort ändern",
    login_section: "Anmeldung",
    active_sessions: "Angemeldete Browser",
    logout: "Abmelden",
    logout_others: "Alle anderen abmelden",
    forgot_password_hint: "Passwort vergessen? Auf dem Server „docker compose exec dial-in /dial-in reset-password“ ausführen, dann neu einrichten.",
    login_proxy_hint: "Die Anmeldung übernimmt der Reverse-Proxy (DIALIN_UI_AUTH=proxy).",
    login_passwords_differ: "Die beiden Passwörter stimmen nicht überein.",
    login_password_too_long: "Das Passwort ist zu lang.",
    login_wrong_password: "Falsches Passwort.",
    login_setup_code_wrong: "Der Einrichtungscode stimmt nicht. Du findest ihn im Log des Containers.",
    login_current_password_wrong: "Das aktuelle Passwort stimmt nicht.",
    login_password_changed: "Passwort geändert. Andere Geräte wurden abgemeldet.",
    open_bags: "Offene Röstungen",
    no_open_bags: "Keine offene Röstung. Scanne die Karte deines nächsten Kaffees, um loszulegen.",
    scan_card: "Karte scannen",
    no_setups_hint: "Lege zuerst deine Mühle an: Mahlgrade gelten je Mühle und Mahlscheiben.",
    ocr_off_hint: "Die Kartenerkennung ist aus. Mit DIALIN_MISTRAL_API_KEY werden Karten automatisch gelesen; bis dahin trägst du die Felder selbst ein.",
    coffee_new: "Neue Bohne",
    search_coffees: "Röster, Herkunft, Varietät suchen …",
    no_coffees: "Noch keine Bohnen.",
    coffee_name: "Kaffee",
    roaster: "Rösterei",
    country: "Land",
    region: "Region",
    producer: "Farm / Produzent",
    variety: "Varietät",
    process: "Aufbereitung",
    altitude: "Höhe",
    roast_level: "Röstgrad",
    tasting_notes: "Geschmacksnoten",
    recipe: "Rezept laut Karte",
    dose: "Dosis",
    yield_label: "Ausbeute",
    time: "Zeit",
    temperature: "Temperatur",
    coffee_origin: "Kaffee",
    card_text: "Text der Karte",
    coffee_delete: "Bohne löschen",
    coffee_delete_confirm: "Diese Bohne mit allen Röstungen löschen?",
    coffee_name_required: "Der Kaffee braucht einen Namen.",
    coffee_saved: "Gespeichert.",
    coffee_deleted: "Bohne gelöscht.",
    bags: "Röstungen",
    bag: "Röstung",
    no_bags: "Noch keine Röstungen.",
    roasted: "Geröstet",
    roast_date: "Röstdatum",
    roast_date_unknown: "Röstdatum unbekannt",
    opened_date: "Geöffnet",
    bag_open: "offen",
    bag_finished: "leer",
    bag_add: "Röstung hinzufügen",
    bag_added: "Röstung hinzugefügt.",
    bag_saved: "Röstung gespeichert.",
    bag_finish: "Als leer markieren",
    bag_reopen: "Wieder öffnen",
    bag_finished_msg: "Röstung als leer markiert.",
    bag_reopened_msg: "Röstung wieder geöffnet.",
    bag_delete: "Röstung löschen",
    bag_delete_confirm: "Diese Röstung mit ihren Mahlgraden und Fotos löschen?",
    bag_deleted: "Röstung gelöscht.",
    photos: "Fotos",
    card_photo: "Karte",
    bean_photo: "Bohnen",
    photo_saved: "Foto gespeichert.",
    photo_missing: "Bitte ein Foto auswählen.",
    photo_invalid: "Das ist kein JPEG-, PNG- oder WebP-Bild.",
    photo_failed: "Das Foto konnte nicht gespeichert werden.",
    photo_removed: "Foto entfernt.",
    photo_upload: "Foto hinzufügen",
    photo_replace: "Foto ersetzen",
    photo_remove: "Foto entfernen",
    photo_remove_confirm: "Das Titelbild dieser Bohne entfernen?",
    photo_open: "In voller Größe öffnen",
    cover_photo: "Titelbild",
    cover_hint: "Tippe auf das Foto, das als Titelbild der Bohne bleiben soll. Die anderen werden beim Speichern gelöscht.",
    cover_keep: "Bisheriges Titelbild behalten",
    photo_add_more: "Weiteres Foto hinzufügen",
    grinds: "Mahlgrade",
    grind_new: "Mahlgrad",
    no_grinds: "Noch kein Mahlgrad erfasst.",
    grind_day: "Datum",
    grind_current: "aktuell",
    setup: "Setup",
    grind: "Mahlgrad",
    rating: "Bewertung",
    finer_coarser_minus: "Eine Stufe runter",
    finer_coarser_plus: "Eine Stufe hoch",
    grind_notes_placeholder: "etwas feiner als zuletzt …",
    grind_save: "Mahlgrad speichern",
    grind_saved: "Mahlgrad gespeichert.",
    grind_deleted: "Mahlgrad gelöscht.",
    grind_delete_confirm: "Diesen Mahlgrad löschen?",
    grind_setup_missing: "Bitte ein Setup wählen.",
    reco_title: "Empfehlung",
    reco_apply: "Übernehmen",
    reco_same_coffee: "Aus früheren Röstungen dieser Bohne",
    reco_similar: "Aus ähnlichen Bohnen",
    reco_regression: "mit Regression",
    reco_none: "Noch keine Empfehlung: erfasse zuerst den Mahlgrad einiger Röstungen auf diesem Setup.",
    scan_title: "Karte scannen",
    scan_intro: "Fotografiere die Karte, die dem Kaffee beilag. dial-in liest Herkunft, Varietät, Aufbereitung und Rezept; du prüfst die Felder vor dem Speichern und wählst das Titelbild.",
    scan_intro_manual: "Fotografiere die Karte, die dem Kaffee beilag. Die Kartenerkennung ist aus, du füllst die Felder selbst aus; das Foto deiner Wahl wird das Titelbild der Bohne.",
    take_photo: "Fotos aufnehmen oder auswählen",
    photo_camera: "Foto aufnehmen",
    photo_gallery: "Aus Galerie wählen",
    scan_button: "Karte lesen",
    scan_busy: "Karte wird gelesen …",
    scan_review: "Karte prüfen",
    scan_check_hint: "Von der Karte gelesen – bitte die Felder prüfen, bei Namen irrt die Erkennung gern.",
    scan_failed: "Die Karte konnte nicht gelesen werden. Bitte die Felder selbst ausfüllen.",
    scan_add_bag: "Als neue Röstung anlegen",
    scan_known_hint: "oder unten als eigene Bohne speichern",
    scan_privacy: "Die Fotos werden zum Lesen an Mistral geschickt; das gewählte Titelbild wird auf deinem Server gespeichert.",
    setups_intro: "Ein Setup ist eine Mühle mit ihren Mahlscheiben. Mahlgrade und Empfehlungen gelten je Setup.",
    setup_add: "Setup anlegen",
    setup_name: "Name",
    setup_name_placeholder: "z. B. Niche zu Hause",
    grinder: "Mühle",
    burrs: "Mahlscheiben",
    scale: "Skala",
    scale_min: "Skala von",
    scale_max: "Skala bis",
    scale_step: "Schrittweite",
    scale_hint: "Bereich und Schrittweite deiner Mahlgrad-Skala, z. B. 0–50 in 1er-Schritten oder 1–9 in 0,1er-Schritten bei stufenlosen Mühlen.",
    setup_saved: "Setup gespeichert.",
    setup_deleted: "Setup gelöscht.",
    setup_invalid: "Bitte Name und gültige Skala angeben (von < bis, Schrittweite > 0).",
    setup_in_use: "Dieses Setup hat Mahlgrade. Archiviere es stattdessen.",
    setup_delete_confirm: "Dieses Setup löschen?",
    setup_archive_hint: "Archivierte Setups behalten ihre Mahlgrade, werden für neue aber nicht mehr angeboten.",
    archive: "Archivieren",
    unarchive: "Wiederherstellen",
    archived: "archiviert",
    ocr_section: "Kartenerkennung (Mistral)",
    settings_saved: "Gespeichert.",
    scan_mode_label: "Fotos auslesen",
    more_exact: "genauer",
    cheaper: "günstiger",
    scan_mode_ocr: "OCR + Modell",
    scan_mode_ocr_hint: "Mistral OCR liest zuerst den Text jedes Fotos, dann ordnet das Modell die Felder zu. Liest auch kleine Schrift zuverlässig und speichert den Kartentext.",
    scan_mode_model: "Nur Modell",
    scan_mode_model_hint: "Das Modell liest die Fotos selbst. Kleine Schrift wird eher falsch gelesen, und der Kartentext wird nicht gespeichert.",
    scan_mode_invalid: "Unbekannte Auslese-Art.",
    models_from_env: "Die Modelle legst du in der .env fest (DIALIN_MISTRAL_OCR_MODEL, DIALIN_MISTRAL_MODEL).",
    ocr_active: "aktiv",
    ocr_inactive: "aus",
    format_date: "%d.%m.%Y",
    format_datetime: "%d.%m.%Y, %H:%M",
    ago_future: "in der Zukunft",
    ago_now: "gerade eben",
    ago_never: "nie",
    roast_levels: ["sehr hell", "hell", "mittel", "mitteldunkel", "dunkel"],
    login_password_too_short: |min| format!("Das Passwort braucht mindestens {min} Zeichen."),
    login_locked: |count| {
        if count == 1 {
            "Zu viele Fehlversuche. Bitte in einer Minute erneut versuchen.".into()
        } else {
            format!("Zu viele Fehlversuche. Bitte in {count} Minuten erneut versuchen.")
        }
    },
    login_signed_out_others: |count| {
        if count == 1 {
            "1 andere Sitzung abgemeldet.".into()
        } else {
            format!("{count} andere Sitzungen abgemeldet.")
        }
    },
    ago_minutes: |count| {
        if count == 1 {
            "vor 1 Min.".into()
        } else {
            format!("vor {count} Min.")
        }
    },
    ago_hours: |count| {
        if count == 1 {
            "vor 1 Std.".into()
        } else {
            format!("vor {count} Std.")
        }
    },
    ago_days: |count| {
        if count == 1 {
            "vor 1 Tag".into()
        } else {
            format!("vor {count} Tagen")
        }
    },
    days_since_roast: |count| {
        if count == 1 {
            "1 Tag seit Röstung".into()
        } else {
            format!("{count} Tage seit Röstung")
        }
    },
    bag_count: |count| {
        if count == 1 {
            "1 Röstung".into()
        } else {
            format!("{count} Röstungen")
        }
    },
    scan_known: |name| format!("„{name}“ kennst du schon. Ist das eine neue Röstung davon?"),
    photos_too_many: |max| format!("Höchstens {max} Fotos auf einmal."),
    scan_photos_hint: |max| {
        format!(
            "Bis zu {max} Fotos, z. B. Vorder- und Rückseite der Karte, die Tüte und die Bohnen."
        )
    },
    grind_out_of_range: |min, max| {
        format!("Der Mahlgrad muss auf diesem Setup zwischen {min} und {max} liegen.")
    },
};
