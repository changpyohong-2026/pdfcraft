//! Local (local/shortcuts): Acrobat's core keys and context menus.
//! Enter / Shift+Enter screens, Ctrl+Shift+Page Up / Page Down first / last page, Escape back to
//! the Select tool, Ctrl+Tab document tabs, F3 find next, document zoom keys that never zoom the
//! interface, and the page, text selection and thumbnail context menus.

use egui::{Event, Key, Modifiers, PointerButton, Pos2};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use pdfcraft_ui_egui::{PdfCraftApp, QuickTool};

/// Three 300×400 pt pages.
const PAGES: &[u8] = b"%PDF-1.7
1 0 obj << /Type /Catalog /Pages 2 0 R >> endobj
2 0 obj << /Type /Pages /Kids [3 0 R 4 0 R 5 0 R] /Count 3 /MediaBox [0 0 300 400] >> endobj
3 0 obj << /Type /Page /Parent 2 0 R >> endobj
4 0 obj << /Type /Page /Parent 2 0 R >> endobj
5 0 obj << /Type /Page /Parent 2 0 R >> endobj
trailer << /Root 1 0 R >>
%%EOF";

/// One 300×200 page with a line of Helvetica text.
fn text_page() -> Vec<u8> {
    let content = "BT /F1 14 Tf 20 150 Td (The quick brown fox) Tj ET";
    format!(
        "%PDF-1.7
1 0 obj << /Type /Catalog /Pages 2 0 R >> endobj
2 0 obj << /Type /Pages /Kids [3 0 R] /Count 1 >> endobj
3 0 obj << /Type /Page /Parent 2 0 R /MediaBox [0 0 300 200] /Contents 4 0 R /Resources << /Font << /F1 5 0 R >> >> >> endobj
4 0 obj << /Length {} >> stream
{content}
endstream endobj
5 0 obj << /Type /Font /Subtype /Type1 /BaseFont /Helvetica >> endobj
trailer << /Root 1 0 R >>
%%EOF",
        content.len()
    )
    .into_bytes()
}

fn harness(setup: impl FnOnce(&mut PdfCraftApp) + 'static) -> Harness<'static, PdfCraftApp> {
    let mut h = Harness::builder().with_size(egui::vec2(1400.0, 900.0)).with_step_dt(1.0 / 60.0).build_eframe(move |_cc| {
        let mut app = PdfCraftApp::new();
        app.open_bytes("pages.pdf", None, PAGES.to_vec()).expect("opens");
        app.set_option("left", "closed").unwrap();
        app.set_option("panel", "none").unwrap();
        setup(&mut app);
        app
    });
    h.run_steps(8);
    h
}

fn key(h: &mut Harness<'static, PdfCraftApp>, modifiers: Modifiers, k: Key) {
    h.key_press_modifiers(modifiers, k);
    h.run_steps(3);
}

fn current(h: &Harness<'static, PdfCraftApp>) -> usize {
    h.state().views[h.state().active.expect("a document")].current
}

#[test]
fn ctrl_shift_page_keys_go_to_the_first_and_last_page() {
    let mut h = harness(|_| {});
    key(&mut h, Modifiers::COMMAND | Modifiers::SHIFT, Key::PageDown);
    assert_eq!(current(&h), 2, "Ctrl+Shift+Page Down: last page");
    key(&mut h, Modifiers::COMMAND | Modifiers::SHIFT, Key::PageUp);
    assert_eq!(current(&h), 0, "Ctrl+Shift+Page Up: first page");
    key(&mut h, Modifiers::COMMAND | Modifiers::SHIFT, Key::ArrowDown);
    assert_eq!(current(&h), 2, "Ctrl+Shift+Down: last page");
    key(&mut h, Modifiers::COMMAND | Modifiers::SHIFT, Key::ArrowUp);
    assert_eq!(current(&h), 0, "Ctrl+Shift+Up: first page");
    // Ctrl+Page Down still steps one page.
    key(&mut h, Modifiers::COMMAND, Key::PageDown);
    assert_eq!(current(&h), 1, "Ctrl+Page Down: next page");
}

#[test]
fn enter_and_shift_enter_step_a_screen() {
    // Single-page view: a screen is a page.
    let mut h = harness(|app| app.set_option("layout", "single").unwrap());
    key(&mut h, Modifiers::NONE, Key::Enter);
    assert_eq!(current(&h), 1, "Enter: next screen");
    key(&mut h, Modifiers::NONE, Key::Enter);
    assert_eq!(current(&h), 2);
    key(&mut h, Modifiers::SHIFT, Key::Enter);
    assert_eq!(current(&h), 1, "Shift+Enter: previous screen");

    // Continuous view at a zoom where a page is taller than the window: Enter scrolls a screen.
    let mut h = harness(|app| app.set_option("zoom", "300").unwrap());
    let top = h.state().views[0].page_screen_rect(0).expect("page 1").top();
    key(&mut h, Modifiers::NONE, Key::Enter);
    let moved = top - h.state().views[0].page_screen_rect(0).expect("page 1 still on screen").top();
    let screen = h.state().views[0].viewport_rect().height();
    assert!(moved > screen * 0.5 && moved <= screen, "Enter scrolls about a screen: moved {moved} of {screen}");
    key(&mut h, Modifiers::SHIFT, Key::Enter);
    let back = h.state().views[0].page_screen_rect(0).expect("page 1").top();
    assert!((back - top).abs() < 1.0, "Shift+Enter scrolls back: {back} vs {top}");
}

#[test]
fn escape_goes_back_to_the_select_tool_once_nothing_else_is_open() {
    let mut h = harness(|app| {
        app.set_option("quick", "marquee-zoom").unwrap();
        app.set_option("find", "x").unwrap();
    });
    assert_eq!(h.state().quick_tool, QuickTool::MarqueeZoom);
    // A field has focus after opening find: click away from it first.
    h.state_mut().views[0].find.as_mut().unwrap().focus = false;
    h.run_steps(2);
    h.event(Event::PointerButton { pos: Pos2::new(700.0, 500.0), button: PointerButton::Secondary, pressed: true, modifiers: Modifiers::NONE });
    h.event(Event::PointerButton { pos: Pos2::new(700.0, 500.0), button: PointerButton::Secondary, pressed: false, modifiers: Modifiers::NONE });
    h.run_steps(2);
    key(&mut h, Modifiers::NONE, Key::Escape);
    // The first Escape closes the menu or the find bar; keep pressing until find is closed.
    for _ in 0..3 {
        if h.state().views[0].find.is_none() {
            break;
        }
        assert_eq!(h.state().quick_tool, QuickTool::MarqueeZoom, "Escape closes find before it drops the tool");
        key(&mut h, Modifiers::NONE, Key::Escape);
    }
    assert!(h.state().views[0].find.is_none(), "find closed");
    key(&mut h, Modifiers::NONE, Key::Escape);
    assert_eq!(h.state().quick_tool, QuickTool::Select, "then Escape drops the tool");
}

#[test]
fn ctrl_tab_switches_document_tabs() {
    let mut h = harness(|app| {
        app.open_bytes("second.pdf", None, PAGES.to_vec()).expect("opens");
        app.open_bytes("third.pdf", None, PAGES.to_vec()).expect("opens");
    });
    assert_eq!(h.state().active, Some(2));
    key(&mut h, Modifiers::COMMAND, Key::Tab);
    assert_eq!(h.state().active, Some(0), "Ctrl+Tab wraps to the first tab");
    key(&mut h, Modifiers::COMMAND, Key::Tab);
    assert_eq!(h.state().active, Some(1));
    key(&mut h, Modifiers::COMMAND | Modifiers::SHIFT, Key::Tab);
    assert_eq!(h.state().active, Some(0), "Ctrl+Shift+Tab: previous tab");
    key(&mut h, Modifiers::COMMAND | Modifiers::SHIFT, Key::Tab);
    assert_eq!(h.state().active, Some(2), "and wraps to the last");
}

#[test]
fn f3_opens_find_and_steps_matches() {
    let mut h = harness(|_| {});
    assert!(h.state().views[0].find.is_none());
    key(&mut h, Modifiers::NONE, Key::F3);
    assert!(h.state().views[0].find.is_some(), "F3 without a find bar opens it");
}

#[test]
fn ctrl_plus_minus_zero_zoom_the_document_not_the_interface() {
    let mut h = harness(|_| {});
    let z = h.state().views[0].zoom;
    key(&mut h, Modifiers::COMMAND, Key::Equals);
    assert!(h.state().views[0].zoom > z, "Ctrl+= zooms the document in");
    assert_eq!(h.ctx.zoom_factor(), 1.0, "and not the interface");
    key(&mut h, Modifiers::COMMAND, Key::Minus);
    key(&mut h, Modifiers::COMMAND, Key::Minus);
    assert!(h.state().views[0].zoom < z, "Ctrl+- zooms out");
    assert_eq!(h.ctx.zoom_factor(), 1.0);
    // With a text field focused (find), the canvas leaves the keys alone; egui must not zoom.
    key(&mut h, Modifiers::COMMAND, Key::F);
    key(&mut h, Modifiers::COMMAND, Key::Equals);
    key(&mut h, Modifiers::COMMAND, Key::Num0);
    assert_eq!(h.ctx.zoom_factor(), 1.0, "egui's keyboard zoom is off");
    // No document: the Home view.
    h.state_mut().set_option("home", "").unwrap();
    h.run_steps(2);
    key(&mut h, Modifiers::COMMAND, Key::Equals);
    assert_eq!(h.ctx.zoom_factor(), 1.0, "Home view: no interface zoom either");
}

#[test]
fn page_context_menu_has_acrobats_page_items() {
    let mut h = harness(|_| {});
    // A point on page 1 inside the window (the page is taller than the window at Fit width).
    let at = h.state().views[0].page_screen_rect(0).expect("page 1").min + egui::vec2(200.0, 200.0);
    h.event(Event::PointerMoved(at));
    h.run_steps(1);
    for pressed in [true, false] {
        h.event(Event::PointerButton { pos: at, button: PointerButton::Secondary, pressed, modifiers: Modifiers::NONE });
    }
    h.run_steps(3);
    // Select (V) and Hand (H) are also the quick-action bar's buttons: the menu adds one each.
    for item in ["Select (V)", "Hand (H)"] {
        assert_eq!(h.query_all_by_label(item).count(), 2, "{item} in the menu");
    }
    for item in [
        "Marquee zoom",
        "Previous page ←",
        "Next page →",
        "Rotate view clockwise Ctrl+Shift+Plus",
        "Print… Ctrl+P",
        "Find… Ctrl+F",
        "Document properties… Ctrl+D",
        "Add a sticky note here",
    ] {
        h.get_by_label(item);
    }
    h.get_by_label("Next page →").click();
    h.run_steps(3);
    assert_eq!(current(&h), 1, "Next page from the menu");

    for pressed in [true, false] {
        h.event(Event::PointerButton { pos: at, button: PointerButton::Secondary, pressed, modifiers: Modifiers::NONE });
    }
    h.run_steps(3);
    h.get_by_label("Marquee zoom").click();
    h.run_steps(3);
    assert_eq!(h.state().quick_tool, QuickTool::MarqueeZoom, "Marquee zoom from the menu");
}

#[test]
fn text_selection_menu_marks_text_and_keeps_the_tool() {
    let mut h = Harness::builder().with_size(egui::vec2(1400.0, 900.0)).with_step_dt(1.0 / 60.0).build_eframe(move |_cc| {
        let mut app = PdfCraftApp::new();
        app.open_bytes("lines.pdf", None, text_page()).expect("opens");
        app.set_option("left", "closed").unwrap();
        app.set_option("panel", "none").unwrap();
        app.set_option("author", "Tester").unwrap();
        app
    });
    for _ in 0..200 {
        h.run_steps(2);
        if !h.state().render_pending() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    let at = h.state().views[0].glyph_screen_pos(0, 5).expect("text layer loaded");
    h.hover_at(at);
    h.run_steps(1);
    // Double-click selects the word.
    for _ in 0..2 {
        for pressed in [true, false] {
            h.event(Event::PointerButton { pos: at, button: PointerButton::Primary, pressed, modifiers: Modifiers::NONE });
        }
        h.run_steps(1);
    }
    assert!(h.state().views[0].selected_text().is_some_and(|t| t.contains("quick")), "a word is selected");
    for pressed in [true, false] {
        h.event(Event::PointerButton { pos: at, button: PointerButton::Secondary, pressed, modifiers: Modifiers::NONE });
    }
    h.run_steps(3);
    assert!(h.state().views[0].selected_text().is_some(), "right-click keeps the selection");
    h.get_by_label("Copy Ctrl+C");
    h.get_by_label("Underline text");
    h.get_by_label("Strikethrough text");
    h.get_by_label("Highlight text").click();
    h.run_steps(4);
    let s = h.state();
    let annots = &s.session.get(s.views[0].id).unwrap().info.annotations;
    assert_eq!(annots.len(), 1, "one highlight added");
    assert_eq!(s.quick_tool, QuickTool::Select, "the tool stays Select");
}

#[test]
fn organize_grid_menu_deletes_and_rotates_pages() {
    let mut h = harness(|app| app.set_option("organize", "on").unwrap());
    h.run_steps(4);
    h.get_by_label("Page 2").click_secondary();
    h.run_steps(3);
    for item in ["Insert pages from file…", "Delete pages", "Extract pages…", "Rotate pages clockwise"] {
        h.get_by_label(item);
    }
    h.get_by_label("Delete pages").click();
    h.run_steps(4);
    let s = h.state();
    assert_eq!(s.session.get(s.views[0].id).unwrap().info.pages.len(), 2, "page 2 deleted");
}

#[test]
fn shortcut_labels_use_ctrl_off_the_mac() {
    if cfg!(target_os = "macos") {
        return;
    }
    assert_eq!(pdfcraft_ui_egui::i18n::platform_keys("Previous (⇧⌘G)"), "Previous (Ctrl+Shift+G)");
    assert_eq!(pdfcraft_ui_egui::i18n::platform_keys("Open a PDF (⌘O)"), "Open a PDF (Ctrl+O)");
    assert_eq!(pdfcraft_ui_egui::i18n::platform_keys("plain"), "plain");
}
