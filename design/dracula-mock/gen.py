#!/usr/bin/env python3 -I
"""Generates the static mock pages from the Lutris library (read-only)."""
import sqlite3, os, shutil, html, time
L = os.path.expanduser('~/.local/share/lutris')
HERE = os.path.dirname(os.path.abspath(__file__))
c = sqlite3.connect(f'file:{L}/pga.db?mode=ro', uri=True)
rows = list(c.execute("select name,slug,runner,platform,playtime,lastplayed from games where installed=1 order by lastplayed desc"))
allg = [dict(name=n, slug=s, runner=r, plat=p, pt=pt or 0, lp=lp or 0, cover=os.path.exists(f'{L}/coverart/{s}.jpg')) for n, s, r, p, pt, lp in rows]
G = {g['slug']: g for g in allg}
TOTAL = len(allg)
# forced "missing art" test cards (they do have art in Lutris; art is hidden to test the fallback and long titles)
for s in ('efootball-pes-2021-season-update', 'vampire-the-masquerade-bloodlines'):
    G[s]['cover'] = False
home_slugs = ['cyberpunk-2077', 'doom-eternal', 'gears-5', 'dragon-ball-sparking-zero', 'army-of-two',
              'the-witcher-3-wild-hunt-remastered', 'uncharted-legacy-of-thieves-collection', 'split-fiction', 'gang-beasts', 'tekken-7']
def home_list(focus_slug):
    # strip order: two cards before the focused one, then the rest of the recent list
    rest = [x for x in home_slugs if x != focus_slug]
    return [G[x] for x in rest[:2]] + [G[focus_slug]] + [G[x] for x in rest[2:]]
lib = [g for g in allg if g['slug'] != 'wallpaper-engine'][:18]
need = {g['slug'] for g in allg if os.path.exists(f'{L}/coverart/{g["slug"]}.jpg')}
os.makedirs(f'{HERE}/assets', exist_ok=True)
for s in need:
    shutil.copy(f'{L}/coverart/{s}.jpg', f'{HERE}/assets/{s}.jpg')


def e(s): return html.escape(s)
def ico(name, cls='i'):
    P = {
     'search': '<circle cx="11" cy="11" r="8"/><path d="m21 21-4.3-4.3"/>',
     'bell': '<path class="solid" d="M6 8a6 6 0 0 1 12 0c0 7 3 9 3 9H3s3-2 3-9"/><path d="M10.3 21a1.94 1.94 0 0 0 3.4 0"/>',
     'help': '<circle class="solid" cx="12" cy="12" r="10"/><path class="mark" d="M9.09 9a3 3 0 0 1 5.83 1c0 2-3 3-3 3"/><path class="mark" d="M12 17h.01"/>',
     'gear': '<path class="solid" d="M12.22 2h-.44a2 2 0 0 0-2 2v.18a2 2 0 0 1-1 1.73l-.43.25a2 2 0 0 1-2 0l-.15-.08a2 2 0 0 0-2.73.73l-.22.38a2 2 0 0 0 .73 2.73l.15.1a2 2 0 0 1 1 1.72v.51a2 2 0 0 1-1 1.74l-.15.09a2 2 0 0 0-.73 2.73l.22.38a2 2 0 0 0 2.73.73l.15-.08a2 2 0 0 1 2 0l.43.25a2 2 0 0 1 1 1.73V20a2 2 0 0 0 2 2h.44a2 2 0 0 0 2-2v-.18a2 2 0 0 1 1-1.73l.43-.25a2 2 0 0 1 2 0l.15.08a2 2 0 0 0 2.73-.73l.22-.39a2 2 0 0 0-.73-2.73l-.15-.08a2 2 0 0 1-1-1.74v-.5a2 2 0 0 1 1-1.74l.15-.09a2 2 0 0 0 .73-2.73l-.22-.38a2 2 0 0 0-2.73-.73l-.15.08a2 2 0 0 1-2 0l-.43-.25a2 2 0 0 1-1-1.73V4a2 2 0 0 0-2-2z"/><circle class="hole" cx="12" cy="12" r="3"/>',
     'wifi': '<path d="M12 20h.01"/><path d="M2 8.82a15 15 0 0 1 20 0"/><path d="M5 12.859a10 10 0 0 1 14 0"/><path d="M8.5 16.429a5 5 0 0 1 7 0"/>',
     'pad': '<line x1="6" x2="10" y1="11" y2="11"/><line x1="8" x2="8" y1="9" y2="13"/><line x1="15" x2="15.01" y1="12" y2="12"/><line x1="18" x2="18.01" y1="10" y2="10"/><path d="M17.32 5H6.68a4 4 0 0 0-3.978 3.59c-.006.052-.01.101-.017.152C2.604 9.416 2 14.456 2 16a3 3 0 0 0 3 3c1 0 1.5-.5 2-1l1.414-1.414A2 2 0 0 1 9.828 16h4.344a2 2 0 0 1 1.414.586L17 18c.5.5 1 1 2 1a3 3 0 0 0 3-3c0-1.545-.604-6.584-.685-7.258-.007-.05-.011-.1-.017-.151A4 4 0 0 0 17.32 5z"/>',
     'more': '<circle cx="12" cy="12" r="1.3"/><circle cx="19" cy="12" r="1.3"/><circle cx="5" cy="12" r="1.3"/>',
     'down': '<path d="m6 9 6 6 6-6"/>',
     'lr': '<path d="m8 7-5 5 5 5"/><path d="m16 7 5 5-5 5"/>',
    }
    return f'<svg class="{cls}" viewBox="0 0 24 24" aria-hidden="true">{P[name]}</svg>'

def head(title, cls):
    return f'''<!doctype html>
<html lang="en"><head><meta charset="utf-8"><title>{title}</title>
<meta name="viewport" content="width=device-width,initial-scale=1">
<link rel="stylesheet" href="tokens.css"><link rel="stylesheet" href="screens.css">
</head><body><div class="screen {cls}">'''
FOOT = '</div></body></html>\n'
RUNNER = {'wine': 'Wine', 'steam': 'Steam', 'linux': 'Native'}

def card(g, focused=False, cap=False):
    cls = 'card' + (' focused' if focused else '')
    capx = f'<div class="cap"><b>{e(g["name"])}</b><span class="badge">{RUNNER.get(g["runner"], g["runner"])}</span></div>' if cap and focused else ''
    if not g['cover']:
        init = e(g['name'].strip()[:1].upper())
        t = f'<div class="initial">{init}</div><div class="nt">{e(g["name"])}</div>'
        return f'<div class="{cls} nocover">{t}<div class="rays"></div>{capx}</div>'
    return f'<div class="{cls}"><img src="assets/{g["slug"]}.jpg" alt="{e(g["name"])}"><div class="rays"></div>{capx}</div>'

# hints: glyph helpers
def gl(k): return f'<span class="glyph {k}">{k.upper()}</span>'
GUIDE = '<span class="glyph guide"></span>'
def hint(label, g): return f'<span class="hint">{label} {g}</span>'
BUMP = '<span class="bump">LB</span><span class="bump">RB</span>'
DPAD = f'<span class="glyph dpad">{ico("lr")}</span>'
def ctx(left, right):
    return f'''<div class="context-bar"><div class="l">{left}</div>
<div class="c"><span>9:41pm</span>{ico('pad')}<span>1</span></div>
<div class="r">{right}</div></div>'''
QA = f'<span>Quick Access Menu</span>{GUIDE}<span class="plus">+</span>{gl("a")}'
HOME_L = hint('Play', gl('a')) + hint('Search', gl('y'))
LIB_L = hint('Open', gl('a')) + hint('Back', gl('b')) + hint('Tabs', BUMP) + hint('Search', gl('y'))
MENU_L = hint('Select', gl('a')) + hint('Close', gl('b'))
MENU_R = f'<span>Quick Access Menu</span>{GUIDE}'
QUICK_L = hint('Toggle', gl('a')) + hint('Adjust', DPAD) + hint('Close', gl('b'))
QUICK_R = f'<span>Close</span>{GUIDE}'

def hero(g, y='40%'):
    return (f'<div class="hero" style="--art:url(assets/{g["slug"]}.jpg);--hero-y:{y}"><div class="hero-art"></div><div class="hero-cover"></div></div>')

def hero_title(g):
    n = len(g['name'])
    fs = 2.8 if n <= 14 else 2.0
    return (f'<div class="hero-title"><div class="name clamp2" style="font-size:{fs}rem">{e(g["name"])}</div>'
            f'<div class="meta"><span>{g["pt"]:.1f} h played</span><span class="badge">{RUNNER.get(g["runner"], g["runner"])}</span></div></div>')

def topright():
    return f'<div class="bar toprow">{ico("bell")}{ico("help")}{ico("gear")}</div>'
def search():
    return f'<div class="bar search">{ico("search")}<div class="field">What should you play?</div></div>'

def home_body(focus):
    g = G[focus]
    return (hero(g) + hero_title(g) + f'<div class="strip"><div class="strip-row">' +
            ''.join(card(x, x['slug'] == focus) for x in home_list(focus)) + '</div></div>' + search() + topright())

def w(name, s): open(f'{HERE}/{name}.html', 'w').write(s)

# home
w('home', head('Home', 'home') + home_body('gears-5') + ctx(HOME_L, QA) + FOOT)

# library
tabs = ['All', 'Recent', 'Wine', 'Steam', 'Native']
tb = (f'<div class="bar tabbar">{ico("search")}<div class="field">What should you play?</div><span class="sep"></span><span class="bump">LB</span>' +
      ''.join(f'<div class="tab{" active" if t == "Recent" else ""}">{t}</div>' for t in tabs) + '<span class="bump">RB</span></div>')
w('library', head('Library', 'library dim') + tb + topright() + f'<div class="count">2 / {TOTAL}</div><div class="track"><i></i></div><div class="grid-viewport"><div class="grid">' +
  ''.join(card(g, i == 1, cap=True) for i, g in enumerate(lib)) + '</div></div>' + ctx(LIB_L, QA) + FOOT)

# game page
def ago(ts):
    d = (time.time() - ts) / 86400
    return 'today' if d < 1 else f'{int(d)} days ago'
def title_fs(name):
    n = len(name)
    return 3.4 if n <= 12 else max(2.4, 3.4 - 0.06 * (n - 12))
def game_page(g, pill_focus=False, name='game'):
    n = len(g['name'])
    ls = '0.04em' if n <= 20 else '0'
    play_cls = 'btn play' + ('' if pill_focus else ' focused')
    pill = (f'<div class="pill"><span class="pbtn">{ico("pad")}</span><span class="pbtn sm f">{ico("gear")}<span class="tip">Game options</span></span><span class="pbtn sm">{ico("more")}</span></div>'
            if pill_focus else
            f'<div class="pill"><span class="pbtn">{ico("pad")}</span><span class="pbtn sm">{ico("gear")}</span><span class="pbtn sm">{ico("more")}</span></div>')
    left = (hint('Open', gl('a')) + hint('Move', DPAD) + hint('Back', gl('b'))) if pill_focus else (hint('Play', gl('a')) + hint('Back', gl('b')))
    chips = f'<div class="chips"><span class="chip">{g["pt"]:.1f} h played</span><span class="chip">Last played {ago(g["lp"])}</span><span class="chip">{RUNNER.get(g["runner"], g["runner"])}</span></div>'
    w(name, head('Game', 'game') + f'''<div class="hero-top" style="--art:url(assets/{g["slug"]}.jpg);--hero-y:40%"><div class="hero-art"></div></div>
<div class="lower"></div>
<div class="logo"><div class="logo-title clamp2" style="font-size:{title_fs(g['name']):.2f}rem;letter-spacing:{ls}">{e(g["name"])}</div>
<!-- DELIBERATE ADDITION (not in OpenGamepadUI): playtime / last played / runner chips, which lutris-gamepad-ui shows today -->
{chips}</div>
<div class="launch-row"><div class="{play_cls}"><span>Play now</span></div>{pill}</div>''' + ctx(left, MENU_R.replace('Quick Access Menu', 'Menu')) + FOOT)
game_page(G['gears-5'])
game_page(G['efootball-pes-2021-season-update'], name='game-long')
game_page(G['gears-5'], pill_focus=True, name='game-pill')

# main menu
status = f'<div class="status">{ico("wifi")}<span>{ico("pad")}</span></div>'
def menu_page(pn, name):
    n = len(pn['name'])
    fs, ls = (1.6, '0.04em') if n <= 10 else ((1.3, '0.02em') if n <= 20 else (1.05, '0'))
    panel = f'''<div class="panel left">{status}
<div class="playing-card"><div class="t">Playing Now</div><div class="logo"><span class="clamp2" style="font-size:{fs}rem;letter-spacing:{ls}">{e(pn["name"])}</span></div></div>
<div class="menu-list"><div class="btn"><span>Home</span></div><div class="btn focused"><span>Library</span></div><div class="btn"><span>Settings</span></div><div class="btn"><span>Power</span></div></div></div>'''
    w(name, head('Main menu', 'menu') + '<div class="backdrop">' + home_body(pn['slug']) + '</div><div class="scrim"></div>' + panel + ctx(MENU_L, MENU_R) + FOOT)
menu_page(G['tekken-7'], 'menu')
menu_page(G['efootball-pes-2021-season-update'], 'menu-long')

# quick panel
def tog(label, on=True, f=False): return f'<div class="row{" f" if f else ""}"><span>{label}</span><span class="toggle{"" if on else " off"}"></span></div>'
def sl(label, val, p): return f'<div class="row"><span>{label}</span><span class="v">{val}</span></div><div class="slider" style="--p:{p}%"><i></i></div>'
def quick_page(pn, name):
    q = f'''<div class="panel right">{status}
<div class="qicons">{ico("bell")}{ico("help")}<span class="gear">{ico("gear")}</span></div>
<div class="qhead" style="--art:url(assets/{pn["slug"]}.jpg)"><div class="txt"><b>Playing Now</b><span>{e(pn["name"])}</span></div><div class="ico"></div></div>
<div class="xcard open"><div class="xt">Performance</div>
{tog("MangoHud overlay", True, True)}{tog("VRR / Adaptive sync", True)}{sl("FPS limit", "144", 72)}{sl("GPU power limit", "85%", 85)}</div>
<div class="xcard open"><div class="xt">Controllers</div>
<div class="row"><span>GameSir G7 Pro</span><span class="v">Player 1</span></div>{sl("Rumble strength", "70", 70)}{tog("Gyro aiming", False)}</div>
<div class="xcard closed"><span class="nm">Audio</span><span class="chev">{ico("down")}</span></div></div>'''
    w(name, head('Quick panel', 'quick') + f'<div class="backdrop"><div class="hero" style="--art:url(assets/{pn["slug"]}.jpg);--hero-y:40%;height:100%"><div class="hero-art"></div></div></div><div class="scrim"></div>' + q + ctx(QUICK_L, QUICK_R) + FOOT)
quick_page(G['tekken-7'], 'quick')
quick_page(G['efootball-pes-2021-season-update'], 'quick-long')
print('lib', [g['name'] for g in lib])
