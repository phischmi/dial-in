<img src="static/logo.svg" alt="" width="72" align="right">

# dial-in

Self-hosted log for espresso beans: photograph the roaster's card, let
Mistral OCR fill in origin, variety, process and recipe, note the grind
setting and a rating for each roast, and get a grind recommendation for the
next one.

A small Rust web app (axum, askama, htmx, SQLite) in one static binary and a
`FROM scratch` image, built like its siblings
[oxwire](https://github.com/phischmi/oxwire) and
[easy-rustic](https://github.com/phischmi/easy-rustic). It runs well on a
NAS (a few MB of RAM) and installs on the phone as a web app.

## How it works

- **Coffee** – what the roaster sells: name, roaster, country, region, farm,
  variety, process, altitude, roast level, tasting notes, the recipe from
  the card and a cover photo.
- **Roast** – one bag of a coffee you bought, with roast date, bean photo,
  1–5 stars and its recipe (dose, yield, time; taken from the card at
  first). Buying the same coffee again adds a roast.
- **Setup** – a grinder with its burrs, with the range and step of the dial.
  Grind settings are only compared within one setup.
- **Grind setting** – the dial value of a roast on a setup, with a date and
  a note. Save a new one whenever you change it; the newest counts, the
  older ones stay as history.

dial-in does not log single shots: it builds up a database of roasts and
where you ended up with each of them.

### Scan card

*Scan card* takes up to five photos, e.g. front and back of the card, the bag
and the beans (the browser scales them down first), and reads them in two steps:

1. Mistral OCR reads the printed text of each photo.
2. One request to a Mistral chat model with vision (`DIALIN_MISTRAL_MODEL`,
   default `mistral-small-latest`) gets all photos with their texts and
   fills a JSON schema of the card's fields. It looks at everything together
   before assigning anything: the roaster is the company behind the logo or
   website, not the farm printed in large letters; a best-before date is not
   the roast date; if a photo shows the beans, it judges the roast level from
   their colour.

On the settings page you can switch to *Model only*: step 1 is skipped and
the model reads the photos itself. That is cheaper, but small print may be
misread and no card text is kept.

**Card reading currently works only with Mistral.** It uses Mistral's own
endpoints (`/v1/ocr` and `/v1/chat/completions` in Mistral's format); other
providers are not supported yet.

The models are set in `.env`. `DIALIN_MISTRAL_OCR_MODEL` must be a Mistral
OCR model; `DIALIN_MISTRAL_MODEL` must be a Mistral chat model that takes
images and supports structured output (JSON schema). The defaults fit. With a wrong
model a scan fails and you fill in the fields yourself; the log says why.

The result opens in the coffee form for review, where you also pick
one photo as the coffee's cover; the others are deleted when you press
*Save*, and nothing is saved before. If the coffee is already known (same
roaster and name), dial-in offers to add a new roast to it instead, keeping its
cover unless you pick a new one. Without `DIALIN_MISTRAL_API_KEY` the photos
are kept for that choice and you fill in the fields yourself.

The cover can be added, replaced or removed later on the coffee's page.
Photos that nothing refers to any more (a scan that was never saved) are
deleted after a day.

### Grind recommendation

On a roast page, for a setup the roast has no grind setting on yet, with
the reasoning shown next to the value. It uses the current grind setting of
the other roasts on that setup, weighted by their rating (well rated roasts
count more):

1. **Same coffee** – earlier roasts of the coffee you bought again.
2. **Similar coffees** – the 5 nearest roasts by roast level, process,
   altitude, origin and roaster. From 12 roasts on, a ridge regression
   (roast level, altitude, process, roast age) is averaged in.

Once the roast has a grind setting on the setup, the form starts at it.

## Run it

```bash
cp .env.example .env   # set DIALIN_HOST, optionally DIALIN_MISTRAL_API_KEY
docker compose up -d
docker compose logs dial-in | grep -i setup
```

Open `https://<DIALIN_HOST>/setup`, enter the setup code from the log and
choose a password. Then add your grinder under *Setups*.

On the phone, open the page and choose *Add to Home Screen* (iOS) or
*Install app* (Android).

All settings are environment variables, see [`.env.example`](.env.example).
Data (SQLite database and photos) lives in `/data`; back up that volume.

Forgot the password:

```bash
docker compose exec dial-in /dial-in reset-password
```

## Development

```bash
DIALIN_DATA_DIR=./data DIALIN_LOG_FORMAT=pretty cargo run
```

Before every push: `cargo fmt`, `cargo clippy --all-targets -- -D warnings`,
`cargo test`. See [CLAUDE.md](CLAUDE.md) for the conventions shared with the
sibling projects.

## License

AGPL-3.0-or-later.
