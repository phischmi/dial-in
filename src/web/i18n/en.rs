//! English texts.

use super::tr::*;

pub static TR: Tr = Tr {
    nav_home: "Today",
    nav_coffees: "Coffees",
    nav_scan: "Scan card",
    nav_setups: "Setups",
    nav_settings: "Settings",
    switch_lang: "Auf Deutsch umschalten",
    toggle_theme: "Theme",
    theme_system: "System",
    theme_light: "Light",
    theme_dark: "Dark",
    source_code: "Source code",
    footer_credit: "coded with ❤️ and 🤖",
    save: "Save",
    cancel: "Cancel",
    edit: "Edit",
    delete: "Delete",
    add: "Add",
    notes: "Notes",
    when: "When",
    continue_label: "Continue",
    appearance: "Appearance",
    login_title: "Sign in",
    login_button: "Sign in",
    setup_title: "Set up dial-in",
    setup_intro: "Choose the password for the web interface. As a safeguard you need the setup code that dial-in writes to its log on startup.",
    setup_code: "Setup code",
    setup_code_hint: "Find it with: docker compose logs dial-in | grep setup",
    setup_button: "Set password",
    password: "Password",
    new_login_password: "New password",
    repeat_password: "Repeat password",
    current_password: "Current password",
    change_password: "Change password",
    login_section: "Sign-in",
    active_sessions: "Signed-in browsers",
    logout: "Sign out",
    logout_others: "Sign out all others",
    forgot_password_hint: "Forgot the password? Run “docker compose exec dial-in /dial-in reset-password” on the server, then set it up again.",
    login_proxy_hint: "Sign-in is handled by the reverse proxy (DIALIN_UI_AUTH=proxy).",
    login_passwords_differ: "The two passwords do not match.",
    login_password_too_long: "The password is too long.",
    login_wrong_password: "Wrong password.",
    login_setup_code_wrong: "The setup code is wrong. You find it in the container log.",
    login_current_password_wrong: "The current password is wrong.",
    login_password_changed: "Password changed. Other devices were signed out.",
    open_bags: "Open bags",
    no_open_bags: "No open bag. Scan the card of your next coffee to get started.",
    scan_card: "Scan card",
    no_setups_hint: "Add your grinder first: grind settings are kept per grinder and burrs.",
    ocr_off_hint: "Card OCR is off. Set DIALIN_MISTRAL_API_KEY to have cards read automatically; until then you type the fields yourself.",
    coffee_new: "New coffee",
    search_coffees: "Search roaster, origin, variety …",
    no_coffees: "No coffees yet.",
    coffee_name: "Coffee",
    roaster: "Roaster",
    country: "Country",
    region: "Region",
    producer: "Farm / producer",
    variety: "Variety",
    process: "Process",
    altitude: "Altitude",
    roast_level: "Roast level",
    tasting_notes: "Tasting notes",
    recipe: "Recipe from the card",
    dose: "Dose",
    yield_label: "Yield",
    time: "Time",
    temperature: "Temperature",
    dose_yield: "In → out",
    coffee_origin: "Coffee",
    card_text: "Text of the card",
    coffee_delete: "Delete coffee",
    coffee_delete_confirm: "Delete this coffee with all its bags and shots?",
    coffee_name_required: "The coffee needs a name.",
    coffee_saved: "Saved.",
    coffee_deleted: "Coffee deleted.",
    bags: "Bags",
    bag: "Bag",
    no_bags: "No bags yet.",
    roasted: "Roasted",
    roast_date: "Roast date",
    roast_date_unknown: "Roast date unknown",
    opened_date: "Opened",
    bag_open: "open",
    bag_finished: "finished",
    bag_add: "Add bag",
    bag_added: "Bag added.",
    bag_saved: "Bag saved.",
    bag_finish: "Mark as finished",
    bag_reopen: "Reopen",
    bag_finished_msg: "Bag marked as finished.",
    bag_reopened_msg: "Bag reopened.",
    bag_delete: "Delete bag",
    bag_delete_confirm: "Delete this bag with its shots and photos?",
    bag_deleted: "Bag deleted.",
    photos: "Photos",
    card_photo: "Card",
    bean_photo: "Beans",
    photo_saved: "Photo saved.",
    photo_missing: "Please choose a photo.",
    photo_invalid: "This is not a JPEG, PNG or WebP image.",
    photo_failed: "The photo could not be stored.",
    photo_removed: "Photo removed.",
    photo_upload: "Add photo",
    photo_replace: "Replace photo",
    photo_remove: "Remove photo",
    photo_remove_confirm: "Remove the cover photo of this coffee?",
    photo_open: "Open full size",
    cover_photo: "Cover photo",
    cover_hint: "Tap the photo to keep as the coffee's cover. The others are deleted when you save.",
    cover_keep: "Keep current cover",
    photo_add_more: "Add another photo",
    shots: "Shots",
    shot_new: "Log a shot",
    no_shots: "No shots yet.",
    setup: "Setup",
    grind: "Grind",
    rating: "Rating",
    finer_coarser_minus: "One step down",
    finer_coarser_plus: "One step up",
    shot_notes_placeholder: "sour, bitter, balanced …",
    shot_save: "Save shot",
    shot_saved: "Shot saved.",
    shot_deleted: "Shot deleted.",
    shot_delete_confirm: "Delete this shot?",
    shot_setup_missing: "Please choose a setup.",
    reco_title: "Recommended",
    reco_apply: "Use",
    reco_this_bag: "From this bag's last shot",
    reco_same_coffee: "From earlier bags of this coffee",
    reco_similar: "From similar coffees",
    reco_regression: "with regression",
    reco_none: "No recommendation yet: log a few shots on this setup first.",
    scan_title: "Scan card",
    scan_intro: "Take photos of the card that came with the coffee. dial-in reads origin, variety, process and recipe; you check the fields before saving and choose the cover photo.",
    scan_intro_manual: "Take photos of the card that came with the coffee. Card OCR is off, so you fill in the fields yourself; the photo you choose becomes the coffee's cover.",
    take_photo: "Take or choose photos",
    scan_button: "Read card",
    scan_busy: "Reading the card …",
    scan_review: "Check the card",
    scan_check_hint: "Read from the card – please check the fields, OCR makes mistakes with names.",
    scan_failed: "The card could not be read. Please fill in the fields yourself.",
    scan_add_bag: "Add as new bag",
    scan_known_hint: "or save it below as a separate coffee",
    scan_privacy: "The photos are sent to Mistral for reading; the one you choose as cover is stored on your server.",
    setups_intro: "A setup is a grinder with its burrs. Grind settings and recommendations are kept per setup.",
    setup_add: "Add setup",
    setup_name: "Name",
    setup_name_placeholder: "e.g. Niche at home",
    grinder: "Grinder",
    burrs: "Burrs",
    scale: "Scale",
    scale_min: "Dial from",
    scale_max: "Dial to",
    scale_step: "Step",
    scale_hint: "The range and step of your grind dial, e.g. 0–50 in steps of 1, or 1–9 in steps of 0.1 for stepless grinders.",
    setup_saved: "Setup saved.",
    setup_deleted: "Setup deleted.",
    setup_invalid: "Please give a name and a valid scale (from < to, step > 0).",
    setup_in_use: "This setup has shots. Archive it instead.",
    setup_delete_confirm: "Delete this setup?",
    setup_archive_hint: "Archived setups keep their shots but are no longer offered for new ones.",
    archive: "Archive",
    unarchive: "Restore",
    archived: "archived",
    ocr_section: "Card reading (Mistral)",
    settings_saved: "Saved.",
    scan_mode_label: "Reading the photos",
    scan_mode_intro: "Both ways use the same model to assign the fields. They differ in whether Mistral OCR reads the text first: that is more exact, skipping it is cheaper.",
    more_exact: "more exact",
    cheaper: "cheaper",
    scan_mode_ocr: "OCR + model",
    scan_mode_ocr_hint: "Mistral OCR first reads the text of each photo, then the model assigns the fields from photos and texts. Reads small print reliably and keeps the card text. About 0.5 ct per photo.",
    scan_mode_model: "Model only",
    scan_mode_model_hint: "The model reads the photos itself. Well under 0.5 ct per scan, but small print is misread more often and no card text is kept.",
    scan_mode_invalid: "Unknown reading mode.",
    models_from_env: "Models are set in the .env file (DIALIN_MISTRAL_OCR_MODEL, DIALIN_MISTRAL_MODEL).",
    ocr_active: "active",
    ocr_inactive: "off",
    format_date: "%Y-%m-%d",
    format_datetime: "%Y-%m-%d %H:%M",
    ago_future: "in the future",
    ago_now: "just now",
    ago_never: "never",
    roast_levels: ["very light", "light", "medium", "medium-dark", "dark"],
    login_password_too_short: |min| format!("The password needs at least {min} characters."),
    login_locked: |count| {
        if count == 1 {
            "Too many failed attempts. Please try again in a minute.".into()
        } else {
            format!("Too many failed attempts. Please try again in {count} minutes.")
        }
    },
    login_signed_out_others: |count| {
        if count == 1 {
            "Signed out 1 other session.".into()
        } else {
            format!("Signed out {count} other sessions.")
        }
    },
    ago_minutes: |count| {
        if count == 1 {
            "1 min ago".into()
        } else {
            format!("{count} min ago")
        }
    },
    ago_hours: |count| {
        if count == 1 {
            "1 h ago".into()
        } else {
            format!("{count} h ago")
        }
    },
    ago_days: |count| {
        if count == 1 {
            "1 day ago".into()
        } else {
            format!("{count} days ago")
        }
    },
    days_since_roast: |count| {
        if count == 1 {
            "1 day since roast".into()
        } else {
            format!("{count} days since roast")
        }
    },
    shot_count: |count| {
        if count == 1 {
            "1 shot".into()
        } else {
            format!("{count} shots")
        }
    },
    bag_count: |count| {
        if count == 1 {
            "1 bag".into()
        } else {
            format!("{count} bags")
        }
    },
    scan_known: |name| format!("You already have “{name}”. Is this a new bag of it?"),
    photos_too_many: |max| format!("At most {max} photos at once."),
    scan_photos_hint: |max| {
        format!("Up to {max} photos, e.g. front and back of the card, the bag and the beans.")
    },
    reco_sensitivity: |s| format!("≈ {s} s per step on the dial"),
    shot_grind_out_of_range: |min, max| {
        format!("The grind must be between {min} and {max} on this setup.")
    },
};
