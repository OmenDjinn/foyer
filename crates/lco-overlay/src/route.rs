//! What a pick in the guide means for the overlay: a pure function from what the GuideView asked
//! for (`globals::Ev`) to one thing to do, and the request file the console reads afterwards.

use crate::globals::Ev;
use lco_core::guide::{self, GuideRequest, GuideRequestFile, PowerAction};
use lco_core::{guide_cards, guide_menu};
use std::path::Path;

/// Exit code: raise the console, and act on the request when there is one.
pub const EXIT_RAISE: i32 = 10;
/// Exit code: act on the request without raising the console.
pub const EXIT_QUIET: i32 = 12;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Route {
    /// nothing to do
    Stay,
    /// back to the game
    Back,
    /// write the request, leave with the code
    Request(GuideRequest, i32),
    /// ask "Stop the game?" ("Close the app?" over an app of the Apps channel)
    ConfirmQuit,
    /// ask "Restart / Shut down the computer?"
    ConfirmPower(PowerAction),
    /// the overlay's own page
    Controllers,
    /// the System tab's power rows (the row "nav.power")
    PowerTab,
    /// the user's friends on Steam (1.60): "" the list, "messages" the conversations
    Friends(&'static str),
    /// the Share part of the guide (1.49, the card of the captures)
    ShareTab,
    /// a row of the Share tab: done in this process, the guide stays
    Share(String),
    /// a row the console carries out while the guide stays (1.49, the card of the song; 1.53, Sleep)
    Press(&'static str),
}

/// What a batch of events means. A pick wins over a close that came with it (a pick closes the
/// layer too); several picks: the first.
pub fn route(evs: &[Ev]) -> Route {
    for e in evs {
        let (key, menu) = match e {
            Ev::OpenGame(key) => (key, false),
            Ev::GameMenu(key) => (key, true),
            _ => continue,
        };
        let uuid = key.clone();
        return Route::Request(GuideRequest::OpenGame { uuid, menu }, EXIT_RAISE);
    }
    for e in evs {
        if let Ev::Invoke(id) = e {
            return invoke(id);
        }
    }
    for e in evs {
        if let Ev::Go(r) = e
            && r == "home"
        {
            return Route::Request(GuideRequest::Home, EXIT_RAISE);
        }
    }
    if evs.contains(&Ev::CloseLayer) {
        Route::Back
    } else {
        Route::Stay
    }
}

fn invoke(id: &str) -> Route {
    match id {
        guide::RESUME => Route::Back,
        guide::QUIT_GAME => Route::ConfirmQuit,
        guide::CONTROLLERS | guide::CONTROLLER_ORDER => Route::Controllers,
        guide::FRIENDS => Route::Friends(""),
        guide::MESSAGES => Route::Friends("messages"),
        "nav.power" => Route::PowerTab,
        guide_cards::OPEN_SHARE => Route::ShareTab,
        // (with a key it came as `Ev::OpenGame`)
        guide_cards::OPEN_GAME => Route::Stay,
        other if other.starts_with("share.") => Route::Share(other.to_string()),
        other if guide_cards::music_id(other).is_some() => {
            guide_cards::music_id(other).map_or(Route::Stay, Route::Press)
        }
        guide_menu::SLEEP => Route::Press(guide_menu::SLEEP),
        "power.restart" => Route::ConfirmPower(PowerAction::Restart),
        "power.shutdown" => Route::ConfirmPower(PowerAction::Shutdown),
        other if other.starts_with("nav.") => Route::Request(
            GuideRequest::OpenPage {
                page: other.to_string(),
            },
            EXIT_RAISE,
        ),
        _ => Route::Stay,
    }
}

/// Write the request file atomically (the console reads and deletes it).
pub fn write_request(path: &Path, request: GuideRequest) -> Result<(), String> {
    let seq = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(1, |d| d.as_millis() as u64);
    GuideRequestFile {
        version: guide::FORMAT_VERSION,
        seq,
        request,
    }
    .write(path)
    .map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn open_game(uuid: &str, menu: bool) -> GuideRequest {
        let uuid = uuid.into();
        GuideRequest::OpenGame { uuid, menu }
    }

    fn inv(s: &str) -> Vec<Ev> {
        vec![Ev::Invoke(s.into())]
    }

    #[test]
    fn a_game_opens_in_the_console() {
        assert_eq!(
            route(&[Ev::CloseLayer, Ev::OpenGame("u1".into())]),
            Route::Request(open_game("u1", false), 10)
        );
        // 1.53: "Game options" of the card's menu
        assert_eq!(
            route(&[Ev::GameMenu("u1".into())]),
            Route::Request(open_game("u1", true), 10)
        );
    }

    #[test]
    fn the_friends_are_shown_over_the_game() {
        assert_eq!(route(&inv(guide::FRIENDS)), Route::Friends(""));
        assert_eq!(route(&inv(guide::MESSAGES)), Route::Friends("messages"));
    }

    #[test]
    fn controller_settings_is_a_request_for_the_console_not_the_pads_page() {
        // the console's page_ok admits ids that start with "nav."; it maps this one to its
        // settings page, so the page string is the guide id itself and the exit raises the console
        assert_eq!(
            route(&inv(guide::CONTROLLER_SETTINGS)),
            Route::Request(
                GuideRequest::OpenPage {
                    page: "nav.controller-settings".into()
                },
                EXIT_RAISE
            )
        );
        assert_eq!(EXIT_RAISE, 10);
    }

    #[test]
    fn the_rows_of_the_song_are_for_the_console_and_the_guide_stays() {
        assert_eq!(route(&inv("music.toggle")), Route::Press("music.toggle"));
        assert_eq!(route(&inv("music.next")), Route::Press("music.next"));
        assert_eq!(route(&inv("music.else")), Route::Stay);
    }

    #[test]
    fn rows_of_the_game_and_of_the_console() {
        assert_eq!(route(&inv("nav.resume")), Route::Back);
        assert_eq!(route(&inv("nav.quit-game")), Route::ConfirmQuit);
        assert_eq!(route(&inv("nav.controller-order")), Route::Controllers);
        assert_eq!(route(&inv("nav.controllers")), Route::Controllers);
        // the layout row is a request for the console now (the profiles live on its page)
        assert_eq!(
            route(&inv("nav.layout")),
            Route::Request(
                GuideRequest::OpenPage {
                    page: "nav.layout".into()
                },
                EXIT_RAISE
            )
        );
        assert_eq!(route(&inv("nav.power")), Route::PowerTab);
        assert_eq!(
            route(&inv("nav.settings")),
            Route::Request(
                GuideRequest::OpenPage {
                    page: "nav.settings".into()
                },
                10
            )
        );
    }

    #[test]
    fn what_a_card_asks_for() {
        // the captures are in this guide, the downloads in the console; a game without a key is no game
        assert_eq!(route(&inv("nav.share")), Route::ShareTab);
        assert_eq!(route(&inv("nav.game")), Route::Stay);
        assert_eq!(
            route(&inv("nav.downloads")),
            Route::Request(
                GuideRequest::OpenPage {
                    page: "nav.downloads".into()
                },
                EXIT_RAISE
            )
        );
    }

    #[test]
    fn share_rows_stay_in_the_overlay_and_the_settings_row_goes_to_the_console() {
        assert_eq!(route(&inv("share.shot")), Route::Share("share.shot".into()));
        assert_eq!(
            route(&inv("share.save.30")),
            Route::Share("share.save.30".into())
        );
        assert_eq!(
            route(&inv("nav.captures")),
            Route::Request(
                GuideRequest::OpenPage {
                    page: "nav.captures".into()
                },
                EXIT_RAISE
            )
        );
    }

    #[test]
    fn the_computer_sleeps_under_the_guide() {
        // not asked, and no way out of the guide: the game goes on standing still
        assert_eq!(route(&inv("power.sleep")), Route::Press("power.sleep"));
        // what opens a small menu is the overlay's own
        for id in ["power.menu", "hot.card", "hot.levels", "game.menu"] {
            assert_eq!(route(&inv(id)), Route::Stay, "{id}");
        }
    }

    #[test]
    fn power_asks_first() {
        assert_eq!(
            route(&inv("power.shutdown")),
            Route::ConfirmPower(PowerAction::Shutdown)
        );
        assert_eq!(
            route(&inv("power.restart")),
            Route::ConfirmPower(PowerAction::Restart)
        );
    }

    #[test]
    fn the_game_page_route_opens_the_game_in_the_console() {
        use crate::globals::go_event;
        // Nav.go("game", key) from a Games row or the playing block
        assert_eq!(
            route(&[go_event("game", "42")]),
            Route::Request(open_game("42", false), 10)
        );
        // no key: nothing to open
        assert_eq!(route(&[go_event("game", "")]), Route::Stay);
        assert_eq!(
            route(&[go_event("home", "")]),
            Route::Request(GuideRequest::Home, 10)
        );
    }

    #[test]
    fn home_and_close() {
        assert_eq!(
            route(&[Ev::Go("home".into())]),
            Route::Request(GuideRequest::Home, 10)
        );
        assert_eq!(route(&[Ev::Go("elsewhere".into())]), Route::Stay);
        assert_eq!(route(&[Ev::CloseLayer]), Route::Back);
        assert_eq!(route(&[]), Route::Stay);
        assert_eq!(route(&inv("mystery")), Route::Stay);
    }

    #[test]
    fn a_pick_beats_the_close_that_comes_with_it() {
        assert_eq!(
            route(&[Ev::CloseLayer, Ev::Invoke("nav.library".into())]),
            Route::Request(
                GuideRequest::OpenPage {
                    page: "nav.library".into()
                },
                10
            )
        );
    }

    #[test]
    fn the_request_file_is_written_and_read_back() {
        let d = std::env::temp_dir().join(format!("lco-overlay-req-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        let p = d.join("request.json");
        write_request(&p, GuideRequest::Home).unwrap();
        assert_eq!(
            GuideRequestFile::read(&p).unwrap().request,
            GuideRequest::Home
        );
        let _ = std::fs::remove_dir_all(&d);
    }
}
