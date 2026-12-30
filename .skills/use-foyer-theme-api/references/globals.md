# Which global is for what

Names only. The members, with their comments, are in `docs/themes/api-reference.md` and `themes/lco/api.slint`.

## Every theme uses these

| Global | What it gives | What you call |
|---|---|---|
| `Lco` | `px` (one design pixel), `screen-w`, `screen-h`, `overlay` (true in the panel over a game), `features` | `min-text()`, `icon(name)`, `asset(slot)`, `sound(slot)`, `tr(text)`, `log(text)` |
| `Nav` | `route`, `page`, `params`, `layer` (`"none"` when there is none), `zone`, `can-back`, `leaving` | `go(route, params)`, `back()`, `open-layer(id, params)`, `close-layer()` |
| `Library` | `recent`, `games` (the list in front), `favourites`, `tabs`, `active-tab`, `selected-index`, `selected` (a `GameDetail`), `view-title`, `view-subtitle`, `filter-summary`, `empty-text`, `sorts`, `facets`, `group-modes` | `select(i)`, `select-key(key)`, `select-tab(i)`, `open-collection(id)`, `cycle-sort()`, `set-sort(id)`, `cycle-facet(field, value)` |
| `Actions` | rows of buttons: `game`, `menu` with `menu-title`, `main`, `power` | `invoke(id, game-key)` for `game`, `main` and `power`; `invoke-menu(id)` for `menu` |
| `GuideMenu` | `menu-id` and `menu-items`: the small menu that "More options" opens. The rest is for the panel over a game | `menu-close()` |
| `Search` | `query`, `results`, `count-text`, `empty-text` | `begin(text)`, `cancel()` |
| `TextEntry` | the keyboard on the screen: `keys`, `title`, `value`, `before-cursor`, `error` | `press(action)`, `type(text)`, `commit()`, `cancel()` |
| `Forms` | the settings: `current` (a `Form` with `pages`, `rows`, `level`), `cursor-row` | `press(i)`, `back()`, `nudge(i, by)`, `look(i)`, `set-page-id("<")`, `save()`, `reset-row(id)` |
| `Dialog` | a question: `spec` with `title`, `body`, `buttons`, `default-index`, `danger-index`, `progress`, `tick-text` | `respond(index)`, `cancel()`, `tick(on)` |
| `Picker` | a list to choose from: `items`, `multi`, `title`, `empty-text` | `pick-id(id)`, `toggle-id(id)`, `done()`, `cancel()` |
| `Toasts` | `items`: messages that come and go. Draw `shown`. A title (`head`) and a picture come only with a table `[notices]` in `theme.toml` | `press(id)` |
| `Themes` | `installed`, `active-index`, `last-error` | `apply(id)`, `open-params(id)` |
| `Session` | `splash` (the game that starts), `running`, `has-running` | `play(key)`, `cancel-launch()` |
| `Input` | `hints` (the button prompts), `glyph-set`, `last-device` | |
| `Tokens` | the colours and shapes of `[tokens]` in `theme.toml` | |
| `Motion` | times ready to use: `focus`, `move`, `panel`, `page`, `leave`; `scale`, `reduced`, `idle` | `dur(ms)` |
| `Params` | the settings of your theme | `num(key)`, `flag(key)`, `text(key)`, `color(key)` |

## Often useful

| Global | For |
|---|---|
| `Presets` | saved filters of the library |
| `System` | `time-text`, `battery-pct` (-1: none), network, `user-name` |
| `Profile` | the name and picture of the user |
| `ThemeStore` | `set(key, value)` and `get(key)`: a small note your theme keeps |
| `Channels` | Home as rows of things of every kind (games, collections, apps, pages) instead of games alone. `[[channel]]` in `theme.toml` arranges them. Lumen and Iris do this |
| `Video` | trailers |
| `Scenery`, `WideCovers`, `GamePage` | large pictures, wide covers and the full page of a game |

## Pages under Home

These fill pages of their own. A theme without a design for one shows a page that B leaves.
`Downloads`, `Gallery` and `Captures` (clips and screenshots), `Backups` and `Saves` (save backups), `Nexus`, `ModList` and `ModsMenu` (mods),
`Shaders`, `Frames` (frame times), `Avatar`, `Creations`, `Intros`, `Music`, `Extensions`, `Artwork` (a game's pictures), `LogoEditor`.

## Widgets

Ready parts in `@lco/widgets.slint`. Their properties and callbacks are in `docs/themes/api-reference.md`:

```sh
sed -n '/^### `HRow`/,/^### `VGrid`/p' docs/themes/api-reference.md | cut -c1-200
```

| For | Widgets |
|---|---|
| games | `HRow` (a row), `VGrid` (a grid), `Tile` (one), `GroupedRows` (a grid in groups), `HeroBackdrop` (the large picture), `CoverArt` |
| menus and lists | `ActionList`, `ContextMenu`, `PickerList`, `ListRow`, `TabStrip`, `FilterPanes`, `CollectionList` |
| facts and forms | `FieldList`, `FieldRow`, `FormList`, `PropsList`, `Toggle`, `ProgressBar`, `ProgressRing`, `Skeleton` |
| over everything | `HintBar`, `DialogShell`, `TextEntryBox`, `OskGrid`, `ToastStack` (draws the text of a message, not its title) |
| small parts | `Button`, `Pill`, `Chip`, `RingFrame`, `Marquee`, `ScrimGradient`, `PageTransition`, `RunnerBadge` |

Other files: `@lco/shelf.slint` (`DepthRow`, `Ladder`: rows with depth), `@lco/glyphs.slint` (`Glyph`, `Keycap`: signs of buttons), `@lco/motion.slint` (`Curves`,
`Spring`, `Stagger`, `Timeline`), `@lco/figure.slint` (`Figure`: the user's figure). A list with a cursor that is no widget: `RowList` in
`components/look.slint` of the starter theme.

## Callbacks that nobody answers

They are in the API and compile, but the app does nothing (read from `crates/lco-nxe/src/live/e3spike/events.rs`, version 0.2.3):

- `Nav.step-root`
- `Library`: `toggle-favourite`, `toggle-hidden`, `reroll`, `create-collection`, `rename-collection`, `delete-collection`, `move-collection`
- `Search`: `pick-recent`, `clear-recent`, `set-scope`
- `Actions.open-sub`
- `Forms`: `set-num`, `set-text`, `add-pair`, `edit-pair`, `remove-pair`, `override-pair`, `disable-pair`. `press` and `nudge` do all of it.
- `Themes`: `reload`, `remove`, `set-palette`, `validate-all`
- `Input.rumble`
- `Artwork`: `open`, `auto`, `close`; `LogoPlaces.set`; `Decks`: `use`, `look`, `look-wall`
- `Manage`: `delete`, `move`, `set-flag`, `done`; `Rules`: `add-rule`, `add-group`, `remove`, `pick-op`, `edit-value`
- all of `Achievements`, `Stats` and `Reader`

Favourites, hiding and collections: open the game's menu (`Nav.open-layer("context-menu", key)`), whose rows do it.
