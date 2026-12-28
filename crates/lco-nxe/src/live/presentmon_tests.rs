/// the page keeps the parts the texts need: the one-line sub text of the figures, whole labels, the fallback letter from the host
#[test]
fn the_sessions_page_keeps_room_for_its_texts() {
    let src = std::fs::read_to_string(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../nxe/nxe/pages/presentmon.slint"),
    )
    .unwrap();
    let at = src.find("text: root.t.sub").unwrap();
    assert!(
        src[at - 200..at].contains("overflow: elide")
            && !src[at - 200..at].contains("wrap: word-wrap"),
        "the sub text of a figure is one line (the host keeps it short)"
    );
    assert!(
        src.contains("text: s.initial"),
        "the fallback picture shows the letter the host gives"
    );
    assert!(
        !src.contains(".substring"),
        "Slint has no substring: the host gives the letter"
    );
}
