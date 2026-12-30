# Pages, layers and keys

Read from `crates/lco-nxe/src/live.rs`, `crates/lco-nxe/src/live/controller.rs` and `themes/lco/page.slint` (version 0.2.3, Theme API 1.59).

## Pages: `Nav.route`

| Route | What it shows | Global |
|---|---|---|
| `home` | the first page. `Nav.page` is `""`, or the name of a page under Home | `Library`, `Channels` |
| `library` | all games, with lists to turn to | `Library.games`, `Library.tabs` |
| `collection` | one collection, opened with `Library.open-collection(id)` (`"favourites"`, `"cat:NAME"`) | `Library.games` |
| `hidden` | the hidden games | `Library.games` |
| `search` | what was found, opened with `Search.begin("")` | `Search` |
| `game` | one game, `Nav.params` is its key | `Library.selected`, `Actions.game` |
| `details` | more about it (may be the same screen) | `Library.selected` |
| `settings` | the settings. `Nav.params` may name a page | `Forms` |
| `properties` | another form: launch options, a controller layout, an extension. The app opens it | `Forms` |
| `theme-picker` | choosing a theme | `Themes` |
| `extensions` | the extensions | `Extensions` |
| `pictures` | choosing a game's pictures, `Nav.params` is its key | `Artwork` |
| `splash` | a game starts. B must call `Session.cancel-launch()` | `Session.splash` |
| `panel` | a page of a mod manager. The app opens it | `Panels` |

`Nav.go` refuses every other route with a message.

Pages under Home that the app opens (`Nav.route` is `"home"`): `collections`, `creations`, `downloads`, `editor`, `figures`, `first`, `gallery`,
`group`, `intros`, `mods`, `nexus`, `presentmon`, `profile`, `saves`, `shaders`, `spotify`. Your own pages, named in `[screens] pages`, are opened with
`Nav.open-page(name)`.

## Layers: `Nav.layer`

| Layer | What it shows | Global |
|---|---|---|
| `none` | no layer is open | |
| `main-menu` | the menu of the Guide button | `Actions.main` |
| `context-menu` | the menu of a game or collection, opened with `Nav.open-layer("context-menu", key)` | `Actions.menu`, and `GuideMenu.menu-items` while `GuideMenu.menu-id` is not `""` |
| `submenu` | a menu opened from it | `Actions.menu` |
| `power` | sleep, restart, shut down, quit | `Actions.power` |
| `dialog` | a question or a message | `Dialog.spec` |
| `osk` | the keyboard for the search or a name | `TextEntry` |
| `text-entry` | the keyboard for a field of a form (may be the same screen) | `TextEntry` |
| `add-to-category` | choosing from a list. The app opens it | `Picker` |
| `filter` | sorting and filtering, opened with `Nav.open-layer("filter", "")` | `Library`, `Presets` |
| `logo` | placing a game's logo. The app opens it | `LogoEditor` |

The app never opens `picker` and `pause`. Messages (`Toasts.items`) are no layer: draw them always, over everything.

## Buttons

Names are those of an Xbox controller. The prompts show the user's own.

| Button | Slint key | Callback of `Page` | What `Page` does by itself |
|---|---|---|---|
| D-pad, left stick | arrow keys | `left right up down` | |
| A | `Key.Return` | `activate` | |
| B | `Key.Escape` | `back`, with `own-back: true` | closes the layer, else goes back |
| X | `Key.F2` | `secondary` | |
| Y | `Key.F3` | `tertiary`, with `own-search: true` or in a layer | begins the search |
| Start | `Key.Menu` | `options` | |
| Select | `Key.F4` | `view` | |
| LB, RB | `Key.PageUp`, `Key.PageDown` | `shoulder(-1)`, `shoulder(1)`, with `own-shoulder: true` | nothing that can be seen |
| LT, RT | `Key.Home`, `Key.End` | `trigger(-1)`, `trigger(1)` | |
| Guide | `Key.F1` (also Tab) | | opens and closes `main-menu` |
| L3, R3 | `Key.F7`, `Key.F8` | | |
| right stick | | | read `Input.right-stick-x`, `Input.right-stick-y` |
| a letter | the letter | | begins the search with it |

`root.repeating` is true while a held key repeats. The app keeps for itself: Select and Start held for 3 seconds, and
Ctrl+Alt+Shift+F12. Both open the safe screen.

## Zones the checker knows

`shelf` `top` `tabs` `grid` `buttons` `form` `list` `page` `picker` `osk-keys` `primary` `details` `gear` `properties` `more` `filter-sections` `filter-oneof` `filter-range`
`filter-values` `presets` `group-header` `manage-list` `rule-tree` `props-pages` `props-rows` `picker-multi` `osk-suggestions` `empty` `blades` `rows` `guide` `quick` `quick-none`

Any other word needs a table in `[hints]`.

## Prompts: `[hints]` in `theme.toml`

```toml
[hints]
"library/grid" = [{ key = "a", label = "Open" }, { key = "lb+rb", label = "List" }]
```

| Where | Name of the table, the first that exists counts |
|---|---|
| a page | `"route/zone"`, then `"zone"`, then `"route"` |
| a page under Home | only `"home/PAGE/zone"`, for example `"home/about/list"` |
| a layer | `"layer/zone"`, then `"zone"`, then `"layer"` |

A name that fits nothing is not reported by the check: look at the prompts in the pictures. At most 8 prompts. Keys: `a b x y lb rb lb+rb lt rt start select guide dpad dpad-h dpad-v`.
