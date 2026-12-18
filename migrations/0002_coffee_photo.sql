-- One cover photo per coffee, chosen when scanning. It takes over the card
-- photo of the coffee's newest bag; older bags keep theirs.
ALTER TABLE coffees ADD COLUMN photo TEXT;

UPDATE coffees SET photo = (
    SELECT b.card_photo FROM bags b
    WHERE b.coffee_id = coffees.id AND b.card_photo IS NOT NULL
    ORDER BY coalesce(b.roast_date, '') DESC, b.id DESC
    LIMIT 1
);

UPDATE bags SET card_photo = NULL
WHERE card_photo IN (SELECT photo FROM coffees WHERE photo IS NOT NULL);
