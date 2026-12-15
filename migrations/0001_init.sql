-- Key/value store: login password (meta:*) and future settings.
CREATE TABLE settings (
    key   TEXT PRIMARY KEY,
    value TEXT NOT NULL
);

-- Browser sessions of the web UI (only SHA-256 hashes of the cookies).
CREATE TABLE ui_sessions (
    token_hash   TEXT PRIMARY KEY,
    created_at   INTEGER NOT NULL,
    last_used_at INTEGER NOT NULL,
    user_agent   TEXT
);

-- A grinder with its burrs. Grind settings are only comparable within one setup.
CREATE TABLE setups (
    id          INTEGER PRIMARY KEY,
    name        TEXT NOT NULL,
    grinder     TEXT NOT NULL DEFAULT '',
    burrs       TEXT NOT NULL DEFAULT '',
    -- Scale of the grind dial, used for the steppers and to sanity-check input.
    scale_min   REAL NOT NULL DEFAULT 0,
    scale_max   REAL NOT NULL DEFAULT 50,
    scale_step  REAL NOT NULL DEFAULT 1,
    notes       TEXT NOT NULL DEFAULT '',
    archived    INTEGER NOT NULL DEFAULT 0,
    created_at  INTEGER NOT NULL
);

-- A coffee as the roaster sells it (one card). Re-buying it adds a bag.
CREATE TABLE coffees (
    id             INTEGER PRIMARY KEY,
    roaster        TEXT NOT NULL DEFAULT '',
    name           TEXT NOT NULL,
    country        TEXT NOT NULL DEFAULT '',
    region         TEXT NOT NULL DEFAULT '',
    producer       TEXT NOT NULL DEFAULT '',
    variety        TEXT NOT NULL DEFAULT '',
    process        TEXT NOT NULL DEFAULT '',
    altitude_m     INTEGER,
    -- 1 light … 5 dark
    roast_level    INTEGER CHECK (roast_level BETWEEN 1 AND 5),
    tasting_notes  TEXT NOT NULL DEFAULT '',
    -- Recipe printed on the card
    recipe_dose_g  REAL,
    recipe_yield_g REAL,
    recipe_time_s  REAL,
    recipe_temp_c  REAL,
    -- Raw OCR text of the card, kept for reference
    card_text      TEXT NOT NULL DEFAULT '',
    notes          TEXT NOT NULL DEFAULT '',
    created_at     INTEGER NOT NULL,
    updated_at     INTEGER NOT NULL
);

-- One bag of a coffee (one roast batch).
CREATE TABLE bags (
    id          INTEGER PRIMARY KEY,
    coffee_id   INTEGER NOT NULL REFERENCES coffees(id) ON DELETE CASCADE,
    roast_date  TEXT,             -- YYYY-MM-DD
    opened_date TEXT,             -- YYYY-MM-DD
    finished    INTEGER NOT NULL DEFAULT 0,
    card_photo  TEXT,             -- file name in <data>/photos
    bean_photo  TEXT,
    notes       TEXT NOT NULL DEFAULT '',
    created_at  INTEGER NOT NULL
);
CREATE INDEX bags_coffee ON bags(coffee_id);

-- One shot pulled from a bag on a setup.
CREATE TABLE shots (
    id         INTEGER PRIMARY KEY,
    bag_id     INTEGER NOT NULL REFERENCES bags(id) ON DELETE CASCADE,
    setup_id   INTEGER NOT NULL REFERENCES setups(id) ON DELETE RESTRICT,
    grind      REAL NOT NULL,
    dose_g     REAL,
    yield_g    REAL,
    time_s     REAL,
    -- 1 … 5 stars
    rating     INTEGER CHECK (rating BETWEEN 1 AND 5),
    notes      TEXT NOT NULL DEFAULT '',
    created_at INTEGER NOT NULL
);
CREATE INDEX shots_bag ON shots(bag_id);
CREATE INDEX shots_setup ON shots(setup_id);
