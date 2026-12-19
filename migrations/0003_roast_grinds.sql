-- No more shots: a roast (bag) has one rating and its recipe, and a history
-- of grind settings per setup with a date; the newest one counts.
ALTER TABLE bags ADD COLUMN rating  INTEGER CHECK (rating BETWEEN 1 AND 5);
ALTER TABLE bags ADD COLUMN dose_g  REAL;
ALTER TABLE bags ADD COLUMN yield_g REAL;
ALTER TABLE bags ADD COLUMN time_s  REAL;

CREATE TABLE grinds (
    id         INTEGER PRIMARY KEY,
    bag_id     INTEGER NOT NULL REFERENCES bags(id) ON DELETE CASCADE,
    setup_id   INTEGER NOT NULL REFERENCES setups(id) ON DELETE RESTRICT,
    grind      REAL NOT NULL,
    day        TEXT NOT NULL,      -- YYYY-MM-DD
    notes      TEXT NOT NULL DEFAULT '',
    created_at INTEGER NOT NULL
);
CREATE INDEX grinds_bag ON grinds(bag_id);
CREATE INDEX grinds_setup ON grinds(setup_id);

-- The best shot of each bag on each setup (ties: the newest) becomes its grind.
INSERT INTO grinds (bag_id, setup_id, grind, day, notes, created_at)
SELECT bag_id, setup_id, grind, date(created_at, 'unixepoch'), notes, created_at
FROM (
    SELECT s.*, row_number() OVER (
        PARTITION BY bag_id, setup_id
        ORDER BY coalesce(rating, 0) DESC, created_at DESC, id DESC
    ) AS rn
    FROM shots s
)
WHERE rn = 1;

-- The best shot of each bag gives the roast its rating and recipe.
UPDATE bags
SET rating = best.rating, dose_g = best.dose_g, yield_g = best.yield_g, time_s = best.time_s
FROM (
    SELECT bag_id, rating, dose_g, yield_g, time_s, row_number() OVER (
        PARTITION BY bag_id
        ORDER BY coalesce(rating, 0) DESC, created_at DESC, id DESC
    ) AS rn
    FROM shots
) AS best
WHERE best.rn = 1 AND best.bag_id = bags.id;

-- Roasts without a recipe from their shots start with the card's, as new ones do.
UPDATE bags
SET dose_g = c.recipe_dose_g, yield_g = c.recipe_yield_g, time_s = c.recipe_time_s
FROM coffees c
WHERE c.id = bags.coffee_id AND bags.dose_g IS NULL AND bags.yield_g IS NULL AND bags.time_s IS NULL;

DROP TABLE shots;
