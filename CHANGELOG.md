# Changelog

## 0.3.0

- No more shots: dial-in now keeps a database of roasts. Each roast (formerly *bag*) has one rating and its recipe (dose, yield, time; taken from the card at first), and a history of grind settings per setup with a date. The newest grind setting counts.
- Existing shots are migrated: per roast and setup the best rated shot (on a tie the newest) becomes its grind setting, dated on the day it was pulled, and the best shot of a roast gives the roast its rating and recipe (roasts without shots get the card's recipe). The other shots are dropped.
- The recommendation uses the current grind setting of the other roasts on the setup, weighted by their rating. It is shown while a roast has no grind setting on the setup yet; after that the form starts at the current one.
- The roast page has the grind setting form, the grind history and the roast (rating, recipe, dates) on top.
- *Today* shows the current grind setting and the rating of each open roast.
- The UI says *roast* (*Röstung*) instead of *bag* (*Tüte*).

## 0.2.3

- *Scan card* has two buttons, *Take photo* and *Choose from gallery*. On Android the single picker that allowed several photos opened the gallery only, without the camera. Both buttons add to the same photos.
- The bean photo on the bag page offers camera and gallery too, not just the camera.

## 0.2.2

- Settings: *Model only* is marked as cheaper (blue), next to *OCR + model* marked as more exact (green).

## 0.2.1

- Settings: choose how scan photos are read – *OCR + model* (Mistral OCR reads the text of each photo first; more exact) or *Model only* (the model reads the photos itself; no card text kept). The models are still set in `.env`.
- README and `.env.example` say which kind of model each setting needs.

## 0.2.0

- *Scan card* takes up to five photos (e.g. front and back of the card, the bag, the beans). Mistral OCR reads the text of each; then one request to a Mistral chat model with vision (`DIALIN_MISTRAL_MODEL`, default `mistral-small-latest`) gets all photos with their texts and assigns the fields looking at everything together, e.g. the roaster rather than the farm, the roast date rather than best-before. With a photo of the beans it also judges the roast level.
- OCR no longer asks for a document annotation per photo, which Mistral bills extra.
- When checking the scan you pick one photo as the coffee's cover; the others are deleted on *Save*. Adding a new bag to a known coffee keeps its cover unless you pick a new one.
- Coffees have a cover photo, shown on the coffee page, in the coffee list and on the bag cards of *Today*. It can be added, replaced or removed later on the coffee page.
- Existing card photos become the cover of their coffee (the newest bag's).
- Photos of scans that were never saved are cleaned up after a day.

## 0.1.4

- Login page: the app name sits next to the logo, in the font of the top bar name, as in easy-rustic.
- README shows the app logo at the top.

## 0.1.3

- The login page looks like easy-rustic's: no top bar, the card centred on the page with the app logo above the title.

## 0.1.2

- Finer app icon: soft light-to-shade gradients on every surface and fading highlights, same shapes, colours and shadow. Light and dark themes as before.

## 0.1.1

- New app icon in the style of easy-rustic: a coffee bean in front of a grinder burr, in light and dark versions.
- The logo in the top bar follows the app's theme switch, not only the system theme.

## 0.1.0

First version.

- Coffees with origin, variety, process, altitude, roast level, tasting notes and the recipe from the roaster's card; each purchase is a bag with roast date and photos.
- Scan card: a photo of the card is read with Mistral OCR into the coffee form for review. A coffee bought before is recognised and gets a new bag.
- Setups (grinder + burrs) with the range and step of the grind dial.
- Log shots per bag and setup: grind with −/+ stepper, dose, yield, time, 1–5 stars, notes.
- Grind recommendation per setup: from the bag's own shots, earlier bags of the same coffee, or the most similar coffees (roast level, process, altitude, origin, roaster); a ridge regression joins in from 12 bags. Shots outside the target time are corrected with the setup's measured sensitivity (seconds per step).
- Installable web app (PWA), light/dark mode, English and German, built-in password sign-in or proxy authentication.
- Photos are scaled down in the browser before upload.
