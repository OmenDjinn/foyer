#!/usr/bin/env python3
"""Seed the canned answers of Nexus Mods for the picture net: `<fixture>/nexus-canned/*.json`, one file per request as
`lco_media::nexus::CannedWire` names them (the hidden run has no network, so the console's Nexus client reads these
instead; `LCO_NEXUS_CANNED` points here). The pictures are files of the test art (`file://` addresses), so the tiles are
drawn without a download. Figures and times are fixed: the pictures do not move (the clock is frozen at LCO_FROZEN_NOW)."""
import json
import pathlib
import sys

fx = pathlib.Path(sys.argv[1])
art = pathlib.Path(sys.argv[2]).resolve()
out = fx / "nexus-canned"
out.mkdir(parents=True, exist_ok=True)

wide = sorted((art / "wide").glob("*.jpg")) + sorted((art / "heroes").glob("*.jpg")) + sorted((art / "heroes").glob("*.png"))
def pic(i):
    return "file://" + str(wide[i % len(wide)]) if wide else ""

GAME = {"id": "3333", "domain_name": "cyberpunk2077", "name": "Cyberpunk 2077"}
MODS = [
    ("14315125997675", "107", "Cyber Engine Tweaks", "yamashi", "Modders Resources",
     "Scripting framework for modders and quality of life fixes.", "1.39.2", 254141, 21275306, 34109,
     "2020-12-12T22:39:34Z", "2026-12-17T01:52:28Z"),
    ("14315125997800", "3519", "Cyberpunk 2077 HD Reworked Project", "Halk Hogan", "Visuals and Graphics",
     "The most popular graphics mod: textures of the whole city remade in high quality.", "2.0", 41200, 2100000, 1258291,
     "2021-02-01T10:00:00Z", "2026-11-30T12:00:00Z"),
    ("14315125997900", "4056", "Cyber Vehicle Overhaul", "Lucas Fertl", "Vehicles",
     "Every vehicle rebalanced: speed, handling, brakes and the feel of the road.", "5.5", 8600, 420000, 52,
     "2021-05-10T10:00:00Z", "2026-10-20T12:00:00Z"),
    ("14315125998000", "2060", "Appearance Menu Mod", "MaximiliumM", "Gameplay",
     "Spawn, pose and dress any character; a photo mode with no limits.", "2.7", 61000, 3200000, 220000,
     "2021-01-05T10:00:00Z", "2026-12-01T12:00:00Z"),
    ("14315125998100", "1540", "redscript", "jekky", "Modders Resources",
     "Compiler for the REDscript language, used by most script mods.", "0.5.30", 92000, 9800000, 1200,
     "2020-12-20T10:00:00Z", "2026-12-10T12:00:00Z"),
    ("14315125998200", "3280", "Virtual Atelier", "pMarK", "User Interface",
     "A shop in your computer: clothes and weapons from mods, bought with eddies.", "1.3.6", 12000, 700000, 400,
     "2021-10-11T10:00:00Z", "2026-09-09T12:00:00Z"),
    ("14315125998300", "4760", "Night City Alive", "Deceptious", "Gameplay",
     "Crowds, traffic and police that behave like a living city.", "1.9", 4300, 150000, 8100,
     "2022-02-02T10:00:00Z", "2026-08-08T12:00:00Z"),
]

def mod_item(i, m):
    (mid, gid, name, author, cat, summary, version, endorse, downloads, kb, created, updated) = m
    return {"id": mid, "game_scoped_id": gid, "game": GAME, "name": name, "summary": summary, "version": version,
            "author": {"id": str(1000 + i), "name": author}, "category": {"id": str(10 + i), "name": cat},
            "thumbnail_url": pic(i), "blurred_thumbnail_url": pic(i), "endorsements": endorse, "downloads": downloads,
            "unique_downloads": downloads // 4, "file_size_kilobytes": kb, "created_at": created, "updated_at": updated,
            "adult": False, "supports_vortex": True}

(out / "post-v3-mods-search.json").write_text(json.dumps({
    "data": {"mods": [mod_item(i, m) for i, m in enumerate(MODS)]},
    "meta": {"type": "cursor", "page_size": 40, "next_cursor": None, "total_count": len(MODS)}}))
(out / "get-v3-games-cyberpunk2077-trending-mods.json").write_text(json.dumps({"data": {"mods": [
    {"name": m[2], "author": m[3], "summary": m[5], "picture_url": pic(i),
     "mod_page_url": f"https://www.nexusmods.com/cyberpunk2077/mods/{m[1]}"} for i, m in enumerate(MODS)]}}))
cet = MODS[0]
(out / "get-v3-games-cyberpunk2077-mods-107.json").write_text(json.dumps({"data": {
    "id": cet[0], "game_scoped_id": cet[1], "game_id": "3333", "name": cet[2],
    "description": "[b]Cyber Engine Tweaks[/b] is a framework giving modders a way to script mods using Lua with access to all the internal scripting features. It also adds a console, a set of fixes and quality of life settings.<br /><br />Please read the wiki before installing. Requires the latest game version.<br /><br />[list][*]Scripting in Lua[*]Console with Ctrl+~[*]Hotkeys and bindings[/list]",
    "version": cet[6], "author": cet[3], "adult_content": False, "uploader": {"id": "3386513", "name": cet[3]},
    "category": {"id": "12", "name": cet[4]},
    "stats": {"downloads": cet[8], "unique_downloads": cet[8] // 4, "views": 2825141, "endorsements": cet[7]},
    "tags": [{"id": "1044", "name": "English"}, {"id": "1075", "name": "Modder's Resource"}, {"id": "1200", "name": "Utilities for Modders"}],
    "status": "published",
    "primary_image": {"url": pic(0), "thumbnail_url": pic(0), "large_thumbnail_url": pic(0), "blurred_thumbnail_url": pic(0), "blurred_large_thumbnail_url": pic(0)},
    "gallery_images": [],
    "main_file_version": {"id": "14315126189843", "game_scoped_id": "192275", "is_primary": True, "supports_mod_managers": True, "count": 1}}}))
(out / "get-v3-mods-14315125997675-files.json").write_text(json.dumps({"data": {"mod_files": [
    {"id": "14315126189800", "name": "Cyber Engine Tweaks", "is_active": True, "last_file_uploaded_at": "2026-12-17T01:50:00Z", "versions_count": 2, "archived_count": 0, "removed_count": 0},
    {"id": "14315126189900", "name": "CET Debug Symbols", "is_active": True, "last_file_uploaded_at": "2026-12-17T01:51:00Z", "versions_count": 1, "archived_count": 0, "removed_count": 0}]}}))
def version(vid, fid, fname, gsid, name, ver, cat, when, primary, mgr, size, downloads, desc):
    return {"id": vid, "file": {"id": fid, "name": fname}, "position": "1", "game_scoped_id": gsid, "name": name, "version": ver,
            "category": cat, "uploaded_at": when, "manifest_url": "", "is_primary": primary, "supports_mod_managers": mgr,
            "security_scan_status": "cleared", "size_in_bytes": size, "stats": {"downloads": downloads, "unique_downloads": downloads // 2},
            "description": desc}
(out / "get-v3-mod-files-14315126189800-versions.json").write_text(json.dumps({"data": {"versions": [
    version("14315126189843", "14315126189800", "Cyber Engine Tweaks", "192275", "CET-1.39.2.zip", "1.39.2", "main", "2026-12-17T01:50:00Z", True, True, 34927616, 1200345, "Main build. Unpack into the game folder (bin/x64)."),
    version("14315126189842", "14315126189800", "Cyber Engine Tweaks", "192100", "CET-1.39.1.zip", "1.39.1", "old_version", "2026-11-02T10:00:00Z", False, True, 34800000, 500000, None)]}}))
(out / "get-v3-mod-files-14315126189900-versions.json").write_text(json.dumps({"data": {"versions": [
    version("14315126189901", "14315126189900", "CET Debug Symbols", "192276", "CET-1.39.2-symbols.zip", "1.39.2", "optional", "2026-12-17T01:51:00Z", False, False, 12000000, 3000, "For crash reports only.")]}}))
(out / "get-v3-games-cyberpunk2077-mod-file-versions-192275-download-link.json").write_text(json.dumps({"data": {
    "links": [{"name": "Nexus CDN", "short_name": "Nexus CDN", "url": "https://cf-files.nexusmods.com/cdn/3333/192275/CET-1.39.2.zip?md5=canned&expires=1797600000"}],
    "expires_at": "2026-12-17T03:00:00Z"}}))
(out / "get-v1-games-cyberpunk2077-mods-107-json.json").write_text(json.dumps({
    "name": "Cyber Engine Tweaks", "version": "1.39.2", "mod_id": 107, "domain_name": "cyberpunk2077",
    "endorsement": {"endorse_status": "Undecided", "timestamp": None, "version": None}}))
(out / "post-v1-games-cyberpunk2077-mods-107-endorse-json.json").write_text(json.dumps({
    "message": "Updated to: Endorsed", "status": "Endorsed"}))
(out / "get-v1-users-validate-json.json").write_text(json.dumps({
    "user_id": 1, "key": "canned", "name": "someone", "is_premium?": True, "is_premium": True, "is_supporter": False,
    "email": "", "profile_url": "https://www.nexusmods.com/users/1"}))
(out / "post-v2-graphql.json").write_text(json.dumps({"data": {"games": {"nodes": [
    {"id": 3333, "name": "Cyberpunk 2077", "domainName": "cyberpunk2077", "modCount": 29191}], "totalCount": 1}}}))
# the game of the Mods menu's pictures is known on Nexus Mods already ("domain<TAB>name", config.toml)
conf = fx / "config" / "lutris-console" / "config.toml"
conf.parent.mkdir(parents=True, exist_ok=True)
had = conf.read_text() if conf.exists() else ""
conf.write_text(had + '\n[nexus_games]\n900003 = "cyberpunk2077\\tCyberpunk 2077"\n')
print(out)
