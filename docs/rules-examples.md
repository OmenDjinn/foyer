# Smart playlist examples

The console ships no ready-made smart playlists (they would crowd the tab strip). These are the
ones the first draft wanted to ship, written as examples you can build yourself, plus the three
"never played" rules that are easy to get wrong. The rules themselves are in `docs/phase4-spec.md`
section 5.

## How to build one

- **From the filter panel:** set the filters you want, then choose "Save as playlist" at the end of
  the Filter pane and type a name.
- **From scratch:** Main menu > Categories > "New smart playlist". The editor starts with the root
  row "All of:". Press A on a group row to step its mode (All of, Any of, None of). Press Menu on a
  group row and choose "Add rule here", then pick the field, the operator and the value. B in any of
  the three pickers leaves the rule as it was. Save is the last row.

Each example below shows the editor's sentence and the stored form (`playlist.rules` in
`state.db`). You never type the stored form; it is here so you can check what the editor made.

## Four example playlists

"Not installed" is not one of them: the console lists installed games only (spec 5.4).

| Playlist | Editor sentence | Stored rule | Notes |
|---|---|---|---|
| Never played | All of: Played is No | `{"v": 1, "all": [{"field": "play.played", "op": "eq", "value": false}]}` | Lutris has no record of a launch. Steam games are not listed (see "Steam games" below). |
| Played in the last 30 days (the draft's "Played this month") | All of: Last played is within the last 30 days | `{"v": 1, "all": [{"field": "play.last_played", "op": "age_lt", "value": {"days": 30}}]}` | There is no "this month" operator. For one calendar month use Last played is 2026-11 (`"op": "eq", "value": "2026-11"`) and change it each month. |
| Recently installed | All of: Installed on is within the last 30 days | `{"v": 1, "all": [{"field": "core.installed_at", "op": "age_lt", "value": {"days": 30}}]}` | Set Sort to "Installed on" to list them in install order. A game whose install date Lutris did not record is not listed. |
| Completed | All of: Completed is Yes | `{"v": 1, "all": [{"field": "state.completed", "op": "eq", "value": true}]}` | Lists games whose status counts as completed (Manage > Statuses). A game with no status is not listed: nothing sets a status for you. |

## Three "never played" recipes

A game you never started has **no** last-played date and **no** playtime: the value is unknown,
not zero. A rule on Last played or Playtime therefore leaves such games out. Add "Played is No"
in an "Any of" group to take them in. (A rule like "None of: Playtime is over 0" lists no Lutris
game at all, because an unknown playtime is never "over 0" and never "not over 0".)

| Recipe | Editor sentence | Stored rule |
|---|---|---|
| Never played | All of: Played is No | `{"v": 1, "all": [{"field": "play.played", "op": "eq", "value": false}]}` |
| Not played in 90 days, including never played | Any of: Last played is older than 90 days; Played is No | `{"v": 1, "any": [{"field": "play.last_played", "op": "age_gt", "value": {"days": 90}}, {"field": "play.played", "op": "eq", "value": false}]}` |
| Played under 1 hour, including never played | Any of: Playtime is under 1 hour; Played is No | `{"v": 1, "any": [{"field": "play.total_seconds", "op": "lt", "value": 3600}, {"field": "play.played", "op": "eq", "value": false}]}` |

To build the second and third: a new playlist, A on the root row once (it becomes "Any of"), then
Menu > Add rule here twice. Playtime is typed in hours (1) and stored in seconds (3600).

"Within the last N days" and "older than N days" count whole calendar days in your time zone, so
the list changes at midnight, not at the hour you made it.

## Steam games

Your rule: Steam games get their playtime from Steam, never from Lutris. The console does not
read Steam's own playtime yet (phase 5 in the plan, spec D81). Until it does, a Steam game (Steam
service or Steam runner) has an unknown playtime, last-played date and "Played", **whatever start
date Lutris holds for it**, so it is in none of the playlists above that use Play fields. Its tile
says "Last started in Lutris: <date>" instead.

## The hints the editor shows

| Where | Hint |
|---|---|
| A "None of" group | Games with an unknown value are not included. Add 'is unknown' to include them. |
| A rule on Playtime or Last played | Games never played have no value here. Add 'Played is No' to include them. |
| A rule on any Play field, while Steam games have no playtime yet | N Steam games have no playtime yet and are not counted (shown only when N is more than 0; an empty playlist says the same) |

"No tags" and "in no category" are known states, not unknown: "Tag has none of Co-op" lists a game
with no tags.

## How fast the filters are

The filter panel re-counts each facet after every change. The first measurement was a Python
script, `facet_bench.py`, on 5000 made-up games: 7 facets with 4 active choices, p95 4.1 ms
(counts taken from the last result instead of a fresh query showed 2 of 6 runners, which is why
each facet is queried again). **These numbers are synthetic:** made-up data, Python's SQLite, no
console sort order and no fold function. The real figure is the Rust benchmark `bench_rules_5000`,
case `facets_8` (8 facets, 4 active choices on 3 of them, 20 runs, the 95th percentile must stay
under 60 ms), which runs in the `bench` step of `make check-all`; its latest numbers are in
`docs/phase4/record.md`.
