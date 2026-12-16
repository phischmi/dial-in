# Changelog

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
