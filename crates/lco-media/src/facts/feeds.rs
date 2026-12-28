//! What the press writes about a game Steam has no news of: the feeds a few papers keep for everyone, one per game. Only
//! the headline, the first words, the date and the name of the paper are taken. SPDX-License-Identifier: GPL-3.0-only
use super::net::Net;
use super::news::Item;
use super::sources::{DAY, now};
use super::text::{line, lines, plain, short_name, unescape};
use lco_ext::cache::{Cache, Lookup};
use lco_ext::registry::SourceError;
use serde_json::{Value, json};
use std::collections::HashSet;

/// The paper, its host, what ends the address of a feed, and whether its pictures may be asked for at once.
const PAPERS: [(&str, &str, &str, bool); 3] = [
    ("Siliconera", "www.siliconera.com", "/feed/", true),
    ("GamingBolt", "gamingbolt.com", "/feed", true),
    // it wants ten seconds between two questions: the last, and without its pictures
    ("Gematsu", "www.gematsu.com", "/feed", false),
];
const NS: &str = "nxe.press";
/// those of them that are kept
const MOST: usize = 12;

/// Whether it is an item of these papers.
pub fn outside(i: &Item) -> bool {
    i.key.starts_with("press:")
}

/// The name as a tag of a paper.
fn slug(name: &str) -> String {
    let mut out = String::new();
    for c in name.chars().flat_map(char::to_lowercase) {
        if c.is_ascii_alphanumeric() {
            out.push(c);
        } else if !matches!(c, '\'' | '’' | '™' | '®' | '©')
            && !out.is_empty()
            && !out.ends_with('-')
        {
            out.push('-');
        }
    }
    out.trim_end_matches('-').to_string()
}

/// What stands in an element, the first time.
fn inside<'a>(t: &'a str, name: &str) -> &'a str {
    let Some(i) = t.find(&format!("<{name}")) else {
        return "";
    };
    let Some(a) = t[i..].find('>').map(|n| i + n + 1) else {
        return "";
    };
    let end = t[a..].find(&format!("</{name}>")).map_or(a, |n| a + n);
    let s = t[a..end].trim();
    s.strip_prefix("<![CDATA[")
        .and_then(|s| s.strip_suffix("]]>"))
        .unwrap_or(s)
}

/// "Fri, 06 Nov 2026 15:44:35 +0000"
fn when(t: &str) -> Option<i64> {
    const M: &str = "JanFebMarAprMayJunJulAugSepOctNovDec";
    let w: Vec<&str> = t.split(", ").last()?.split_whitespace().collect();
    let [d, m, y, clock, ..] = w[..] else {
        return None;
    };
    let m = M.find(m).filter(|i| m.len() == 3 && i % 3 == 0)? as i64 / 3 + 1;
    let d: i64 = d.parse().ok().filter(|d| (1..=31).contains(d))?;
    let y: i64 = y.parse().ok().filter(|y| (1970..=9999).contains(y))?;
    let c: Vec<i64> = clock.split(':').filter_map(|n| n.parse().ok()).collect();
    let [h, min, s] = c[..] else { return None };
    if !((0..24).contains(&h) && (0..60).contains(&min) && (0..=60).contains(&s)) {
        return None;
    }
    let days = crate::data::day_number(y as i32, m as u32, d as u32);
    let zone = w.get(4).and_then(|z| z.parse::<i64>().ok()).unwrap_or(0);
    let zone = (zone / 100) * 3600 + (zone % 100) * 60;
    Some(days * DAY + h * 3600 + min * 60 + s - zone)
}

/// The first picture of a piece that the paper keeps itself.
fn image(t: &str, host: &str) -> String {
    let mark = format!("https://{host}/wp-content/uploads/");
    let mut rest = t;
    while let Some(i) = rest.find(&mark) {
        let end = rest[i..]
            .find(|c: char| !(c.is_ascii_alphanumeric() || "./:_-@%".contains(c)))
            .map_or(rest.len(), |n| i + n);
        let u = &rest[i..end];
        let low = u.to_ascii_lowercase();
        if !u.contains("..")
            && [".jpg", ".jpeg", ".png", ".webp"]
                .iter()
                .any(|e| low.ends_with(e))
        {
            return u.to_string();
        }
        rest = &rest[end..];
    }
    String::new()
}

/// Lists, charts and the like are about many games.
fn many(title: &str, name: &str) -> bool {
    let low = title.to_lowercase();
    let first = |t: &str| {
        let w = t.split_whitespace().next().unwrap_or("");
        w.to_lowercase()
    };
    let list = low.starts_with(|c: char| c.is_ascii_digit())
        || low.starts_with("top ")
        || low.starts_with("best ");
    (list && first(title) != first(name))
        || [
            "famitsu",
            "media create",
            "free games",
            "games on demand",
            "which of these",
            "npd",
        ]
        .iter()
        .any(|w| low.contains(w))
}

/// The wares that are made of a game, and what helps to play it.
fn wares(title: &str) -> bool {
    let low = title.to_lowercase();
    [
        "merch",
        "keychain",
        "figure",
        "statue",
        "amiibo",
        "badge",
        "plush",
        "watches",
        "restocked",
        " guide",
    ]
    .iter()
    .any(|w| low.contains(w))
}

/// The words a name is known by.
fn words(name: &str) -> Vec<String> {
    let l: Vec<String> = name
        .split(|c: char| !c.is_alphanumeric())
        .map(plain)
        .filter(|w| !w.is_empty())
        .collect();
    let some: Vec<String> = l
        .iter()
        .filter(|w| {
            !matches!(
                w.as_str(),
                "the" | "of" | "a" | "an" | "and" | "in" | "to" | "s"
            )
        })
        .cloned()
        .collect();
    if some.is_empty() { l } else { some }
}

/// A piece is the game's when its headline names about half of it.
fn about(title: &str, name: &str) -> bool {
    let t: HashSet<String> = words(title).into_iter().collect();
    let w: HashSet<String> = words(name).into_iter().collect();
    // a number alone is no name, but a wrong one is another game
    let n = w.iter().filter(|w| t.contains(*w)).count();
    n * 2 >= w.len() && w.iter().any(|w| t.contains(w) && w.len() > 1)
}

fn read(t: &str, paper: &str, host: &str, pictures: bool, name: &str) -> Vec<Item> {
    let mut out = vec![];
    for i in t.split("<item>").skip(1).take(40) {
        let i = i.split("</item>").next().unwrap_or("");
        let title = line(&unescape(inside(i, "title")), 140);
        let id = [inside(i, "link"), inside(i, "guid")];
        let Some(id) = id.into_iter().find(|t| !t.is_empty()) else {
            continue;
        };
        let Some(at) = when(inside(i, "pubDate")).filter(|t| *t > 0) else {
            continue;
        };
        if title.is_empty() || many(&title, name) || !about(&title, name) {
            continue;
        }
        let words = lines(inside(i, "description"), 400);
        out.push(Item {
            key: format!("press:{}", line(id, 200)),
            title,
            text: words.split("\nThe post ").next().unwrap_or("").to_string(),
            at,
            source: paper.into(),
            image: if pictures {
                image(inside(i, "content:encoded"), host)
            } else {
                String::new()
            },
            ..Item::default()
        });
    }
    out
}

fn arrange(v: &[Item]) -> Vec<Item> {
    let mut v = v.to_vec();
    v.sort_by_key(|i| std::cmp::Reverse(i.at));
    let mut seen = HashSet::new();
    v.retain(|i| seen.insert(i.key.clone()) && seen.insert(plain(&i.title)));
    // the wares only when there is little else
    if v.iter().filter(|i| !wares(&i.title)).count() >= 4 {
        v.retain(|i| !wares(&i.title));
    }
    v.truncate(MOST);
    v
}

/// Only what was kept.
pub fn kept(cache: &Cache, name: &str) -> Vec<Item> {
    match cache.get(NS, 1, "get", &slug(name), "", now()) {
        Lookup::Fresh(v) | Lookup::Stale(v) => serde_json::from_value(v).unwrap_or_default(),
        _ => vec![],
    }
}

/// All of it. `tell` gets what is there already while the last paper makes us wait; `stop` ends the wait.
pub fn news(
    net: &Net,
    cache: &Cache,
    name: &str,
    stop: &dyn Fn() -> bool,
    tell: &dyn Fn(Vec<Item>),
) -> Vec<Item> {
    let t = now();
    let id = slug(name);
    if id.is_empty() {
        return vec![];
    }
    let of = |v: Value| serde_json::from_value::<Vec<Item>>(v).unwrap_or_default();
    let old = match cache.get(NS, 1, "get", &id, "", t) {
        Lookup::Fresh(v) => return of(v),
        Lookup::Stale(v) => of(v),
        _ => vec![],
    };
    let mut names = vec![name.to_string(), short_name(name)];
    names.dedup_by_key(|n| slug(n));
    let mut v = vec![];
    let mut lost = false;
    for n in names {
        for (paper, host, end, pictures) in PAPERS {
            if stop() {
                return arrange(&v);
            }
            if !pictures && !v.is_empty() {
                tell(arrange(&v));
            }
            let url = format!("https://{host}/tag/{}{end}", slug(&n));
            match net.text(&url, stop) {
                Ok(t) => v.extend(read(&t, paper, host, pictures, &n)),
                // it has nothing, or it does not want to say
                Err(SourceError::NotFound | SourceError::Unauthorized(_)) => {}
                Err(e) => {
                    tracing::debug!("the news of {paper}: {e}");
                    lost = true;
                }
            }
        }
        if !v.is_empty() {
            break;
        }
    }
    let v = arrange(&v);
    if stop() || (lost && v.is_empty()) {
        return if v.is_empty() { old } else { v };
    }
    let ttl = match (lost, v.is_empty()) {
        (true, _) => 300,
        (_, true) => DAY,
        _ => 6 * 3600,
    };
    cache.put_ok(NS, 1, "get", &id, "", &json!(v), ttl, t);
    v
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_name_is_a_tag() {
        for (a, b) in [
            ("Super Smash Bros. Ultimate", "super-smash-bros-ultimate"),
            (
                "Vampire The Masquerade – Bloodlines",
                "vampire-the-masquerade-bloodlines",
            ),
            ("The Last of Us™ Part II", "the-last-of-us-part-ii"),
            ("Director's Cut!", "directors-cut"),
            ("™", ""),
        ] {
            assert_eq!(slug(a), b);
        }
    }
    #[test]
    fn the_dates_are_read() {
        assert_eq!(when("Thu, 01 Jan 1970 00:00:10 +0000"), Some(10));
        assert_eq!(when("Thu, 24 Feb 2022 23:07:58 +0000"), Some(1_645_744_078));
        assert_eq!(when("Thu, 24 Feb 2022 18:07:58 -0500"), Some(1_645_744_078));
        for t in [
            "",
            "yesterday",
            "Thu, 99 Feb 2022 00:00:00 +0000",
            "1 anJ 2000 1:1:1",
        ] {
            assert_eq!(when(t), None, "{t}");
        }
    }
    #[test]
    fn only_what_is_about_the_game() {
        let n = "Super Smash Bros. Ultimate";
        assert!(about("Super Smash Bros Ultimate gets a patch", n));
        assert!(!about("Minecraft and others top December charts", n));
        assert!(about("Bloodborne animated movie", "Bloodborne"));
        assert!(!about("Arc the Lad Soundtracks", "Bloodborne"));
        assert!(about("EA Announces Army of Two Sequel", "Army of Two"));
        assert!(!about("GTA IV, Dead Space and more", "Army of Two"));
        assert!(many("15 Games Everyone Wants", "Gears 5"));
        assert!(!many("7 Days to Die leaves early access", "7 Days to Die"));
        assert!(many("Famitsu Review Scores: Issue 1408", "Bloodborne"));
    }
    #[test]
    fn a_feed_is_read() {
        let t = r#"<rss><channel><title>Bloodborne of all</title><image><url>x</url></image>
        <item><title>Bloodborne &#8220;Patch&#8221;</title><link>https://gamingbolt.com/a</link>
          <pubDate>Thu, 24 Feb 2022 23:07:58 +0000</pubDate><guid isPermaLink="false">https://gamingbolt.com/?p=1</guid>
          <description><![CDATA[<img src="https://gamingbolt.com/x.jpg"> It is here &hellip;]]></description>
          <content:encoded><![CDATA[<p>no</p><img src="https://else.com/wp-content/uploads/z.png">
            <img src="https://gamingbolt.com/wp-content/uploads/../b.jpg"><img src="https://gamingbolt.com/wp-content/uploads/2022/b@2x.webp">]]></content:encoded></item>
        <item><title>Another thing</title><link>https://gamingbolt.com/b</link><pubDate>Thu, 24 Feb 2022 23:07:58 +0000</pubDate></item>
        <item><title>Bloodborne undated</title><link>https://gamingbolt.com/c</link></item>
        <item><title>Bloodborne cut off"#;
        let l = read(t, "GamingBolt", "gamingbolt.com", true, "Bloodborne");
        assert_eq!(l.len(), 1, "{l:?}");
        assert_eq!(l[0].title, "Bloodborne “Patch”");
        assert_eq!(l[0].key, "press:https://gamingbolt.com/a");
        assert_eq!(
            (l[0].text.as_str(), l[0].at),
            ("It is here …", 1_645_744_078)
        );
        assert_eq!(
            l[0].image,
            "https://gamingbolt.com/wp-content/uploads/2022/b@2x.webp"
        );
        assert!(Net::knows(&l[0].image) && outside(&l[0]));
        let l = read(t, "GamingBolt", "gamingbolt.com", false, "Bloodborne");
        assert_eq!(l[0].image, "");
    }
    #[test]
    fn the_wares_give_way() {
        let i = |t: &str, at| Item {
            key: format!("press:{t}"),
            title: t.into(),
            at,
            ..Item::default()
        };
        let mut l = vec![
            i("A", 1),
            i("A!", 2),
            i("Figure of B", 9),
            i("B", 3),
            i("C", 4),
        ];
        let t = |l: &[Item]| arrange(l).into_iter().map(|i| i.title).collect::<Vec<_>>();
        assert_eq!(t(&l), ["Figure of B", "C", "B", "A!"]);
        l.push(i("D", 5));
        assert_eq!(t(&l), ["D", "C", "B", "A!"]);
    }
}
