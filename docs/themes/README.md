# Writing a theme

A theme is a folder of Slint files that draws every screen of Foyer. The app (Rust)
owns the library, the route and layer stacks, the selection, search, settings, launching and
every action; a theme only draws what the contract globals say and asks for things through their
callbacks. Because of that a theme can change both the layout and the navigation (a tile row, a
hero area, blades) without any special case in the app.

| File | What it is |
|---|---|
| [AGENTS.md](../../AGENTS.md) | for AI agents and chatbots, and a quick way in for people: step-by-step skills, a working starter theme, scripts that take pictures of a theme |
| [guide.md](guide.md) | package layout, manifest, loading, fallback, tools, live reload, licensing rules |
| [api-reference.md](api-reference.md) | every global, struct and component of theme API (1.59 now), generated from `themes/lco/api.slint` |
| [theme.schema.json](theme.schema.json) | the manifest as a JSON Schema |
| `../phase3-spec.md` sections 3, 4 and 5 | the rules in full (engine, route and layer vocabulary, API) |
| `themes/lumen/` | the theme that ships beside NXE and the worked example: every screen and page, the guide over a game, its own sounds and music |
| `themes/iris/` | the third theme that ships: large square games, a bar of round buttons, a panel over the running game |
| `themes/lco/` | the shipped library: `api.slint` (the contract), `widgets.slint` (33 widgets), `nav.slint`, `glyphs.slint` |
