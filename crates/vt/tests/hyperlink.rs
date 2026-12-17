//! OSC 8 超链接：GridRef.hyperlink_uri 与 snapshot 标记。
use vt::VtTerminal;

#[test]
fn osc8_hyperlink_uri_and_cell_marker() {
    let mut term = VtTerminal::new(40, 4).expect("vt");
    term.feed(b"\x1b]8;;https://example.com/a?b=1\x1b\\click\x1b]8;;\x1b\\ plain");
    assert_eq!(
        term.hyperlink_uri_at(0, 0).expect("query"),
        Some("https://example.com/a?b=1".to_string())
    );
    assert_eq!(term.hyperlink_uri_at(5, 0).expect("query"), None);
    let snap = term.snapshot().expect("snap");
    let row = &snap.cells[0];
    let linked: Vec<bool> = row[..5].iter().map(|c| c.hyperlink).collect();
    assert!(linked.iter().all(|v| *v), "hyperlink cells must be marked");
    assert!(!row[6].hyperlink, "plain cell must not be marked");
}
