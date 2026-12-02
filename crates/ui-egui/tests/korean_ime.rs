//! Korean (Hangul) IME composition in PdfCraft's text fields, driven headlessly (egui_kittest).
//!
//! The events mirror what egui-winit forwards from winit 0.30 on X11 with fcitx5-hangul
//! (`vendor/winit/src/platform_impl/linux/x11/event_processor.rs`): a composition starts with an
//! empty `Preedit`, each jamo replaces the preedit text, and a finished syllable arrives as an
//! empty `Preedit` followed by `Commit` in the same batch, often with the next syllable's first
//! `Preedit` right behind it. The field text must hold the committed syllables plus the current
//! preedit, never a syllable twice and never a dropped jamo.

use egui::{Event, ImeEvent};
use egui_kittest::Harness;
use pdfcraft_ui_egui::PdfCraftApp;

fn harness() -> Harness<'static, PdfCraftApp> {
    let mut h = Harness::builder().with_size(egui::vec2(1400.0, 900.0)).build_eframe(|_cc| {
        let mut app = PdfCraftApp::new();
        app.open_bytes("form.pdf", None, include_bytes!("data/form.pdf").to_vec()).unwrap();
        app.set_option("left", "closed").unwrap();
        app.set_option("zoom", "150").unwrap();
        app
    });
    for _ in 0..60 {
        h.run_steps(2);
        if !h.state().render_pending() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    h
}

/// Click the centre of a form field's widget (as `tests/forms.rs` does).
fn click_field(h: &mut Harness<'static, PdfCraftApp>, name: &str) {
    let p = {
        let s = h.state();
        let doc = s.session.get(s.views[0].id).unwrap();
        let f = doc.form.iter().find(|f| f.name == name).unwrap();
        pdfcraft_ui_egui::forms_ui::field_screen_rect(&s.views[0], &doc.info, f, 0).expect("on screen").center()
    };
    h.hover_at(p);
    h.run_steps(1);
    h.drag_at(p);
    h.run_steps(1);
    h.drop_at(p);
    h.run_steps(3);
}

fn value(h: &Harness<'static, PdfCraftApp>, name: &str) -> Vec<String> {
    let s = h.state();
    s.session.get(s.views[0].id).unwrap().form.iter().find(|f| f.name == name).unwrap().value.clone()
}

/// The text the open field editor holds right now (committed text plus any preedit).
fn draft(h: &Harness<'static, PdfCraftApp>) -> String {
    h.state().views[0].forms.focus.as_ref().map(|f| f.text.clone()).expect("a field editor is open")
}

fn preedit(text: &str) -> Event {
    let n = text.chars().count();
    Event::Ime(ImeEvent::Preedit { text: text.to_owned(), active_range_chars: Some(n..n) })
}

fn preedit_end() -> Event {
    Event::Ime(ImeEvent::Preedit { text: String::new(), active_range_chars: None })
}

fn commit(text: &str) -> Event {
    Event::Ime(ImeEvent::Commit(text.to_owned()))
}

/// One frame with these events. While a syllable is composed in one field, the shell must never
/// ask the platform to interrupt the composition (that would drop jamo on X11).
fn frame(h: &mut Harness<'static, PdfCraftApp>, events: Vec<Event>) {
    for e in events {
        h.event(e);
    }
    h.run_steps(1);
    let ime = h.output().platform_output.ime.expect("the focused field keeps asking for IME");
    assert!(!ime.should_interrupt_composition, "a composition frame interrupted the input method");
}

#[test]
fn a_focused_field_asks_for_the_input_method() {
    let mut h = harness();
    click_field(&mut h, "name");
    h.run_steps(1);
    let ime = h.output().platform_output.ime.expect("a focused text field must ask the platform for IME");
    // The candidate window is placed at the field: the IME rect lies inside the field's box.
    let field = {
        let s = h.state();
        let doc = s.session.get(s.views[0].id).unwrap();
        let f = doc.form.iter().find(|f| f.name == "name").unwrap();
        pdfcraft_ui_egui::forms_ui::field_screen_rect(&s.views[0], &doc.info, f, 0).expect("on screen")
    };
    assert!(ime.rect.height() > 0.0 && field.expand(2.0).contains_rect(ime.rect), "{ime:?} outside {field:?}");
}

#[test]
fn hangul_composition_shows_preedit_and_commits_each_syllable_once() {
    let mut h = harness();
    click_field(&mut h, "name");
    assert!(h.state().views[0].forms.focus.is_some(), "the editor opened");
    // 한: ㅎ → 하 → 한 (each preedit replaces the last one).
    frame(&mut h, vec![preedit_end(), preedit("ㅎ")]);
    assert_eq!(draft(&h), "ㅎ");
    frame(&mut h, vec![preedit("하")]);
    assert_eq!(draft(&h), "하");
    frame(&mut h, vec![preedit("한")]);
    assert_eq!(draft(&h), "한");
    // ㄱ finishes 한: empty preedit + commit, then the next syllable's preedit, in one batch.
    frame(&mut h, vec![preedit_end(), commit("한"), preedit_end(), preedit("ㄱ")]);
    assert_eq!(draft(&h), "한ㄱ");
    frame(&mut h, vec![preedit("그")]);
    assert_eq!(draft(&h), "한그");
    frame(&mut h, vec![preedit("글")]);
    assert_eq!(draft(&h), "한글");
    // A jamo that moves to the next syllable (글 + ㅏ → 그 + 라): commit 그, preedit 라.
    frame(&mut h, vec![preedit_end(), commit("그"), preedit_end(), preedit("라")]);
    assert_eq!(draft(&h), "한그라");
    // Space ends the composition: commit 라, then a plain space.
    frame(&mut h, vec![preedit_end(), commit("라"), Event::Text(" ".into())]);
    assert_eq!(draft(&h), "한그라 ");
    h.key_press(egui::Key::Enter);
    h.run_steps(3);
    assert_eq!(value(&h, "name"), ["한그라 "]);
}

#[test]
fn commit_and_next_preedit_in_separate_frames_do_not_duplicate() {
    let mut h = harness();
    click_field(&mut h, "name");
    for (events, want) in [
        (vec![preedit_end(), preedit("ㅎ")], "ㅎ"),
        (vec![preedit("한")], "한"),
        (vec![preedit_end()], ""),
        (vec![commit("한")], "한"),
        (vec![preedit_end()], "한"),
        (vec![preedit("ㄱ")], "한ㄱ"),
        (vec![preedit("글")], "한글"),
        (vec![preedit_end(), commit("글")], "한글"),
    ] {
        frame(&mut h, events.clone());
        assert_eq!(draft(&h), want, "after {events:?}");
    }
    h.key_press(egui::Key::Enter);
    h.run_steps(3);
    assert_eq!(value(&h, "name"), ["한글"]);
}

/// Backspace inside a composition: the input method shortens the preedit (fcitx5-hangul drops
/// the last jamo), and an empty preedit removes it; committed text before it stays.
#[test]
fn shrinking_and_cancelling_the_preedit_keeps_committed_text() {
    let mut h = harness();
    click_field(&mut h, "name");
    frame(&mut h, vec![preedit_end(), preedit("한")]);
    frame(&mut h, vec![preedit_end(), commit("한"), preedit_end(), preedit("글")]);
    assert_eq!(draft(&h), "한글");
    frame(&mut h, vec![preedit("그")]);
    assert_eq!(draft(&h), "한그");
    frame(&mut h, vec![preedit("ㄱ")]);
    assert_eq!(draft(&h), "한ㄱ");
    frame(&mut h, vec![preedit_end()]);
    assert_eq!(draft(&h), "한");
}

/// Moving to another field while a syllable is still being composed: egui asks the platform to
/// interrupt the composition (winit then replaces the X input context, which the vendored winit
/// focuses; see vendor/README.md). The syllable shown in the first field stays there as typed text
/// exactly once, and the second field composes from scratch.
#[test]
fn moving_to_another_field_mid_composition_keeps_the_syllable_once() {
    let mut h = harness();
    click_field(&mut h, "name");
    frame(&mut h, vec![preedit_end(), preedit("한")]);
    frame(&mut h, vec![preedit_end(), commit("한"), preedit_end(), preedit("그")]);
    assert_eq!(draft(&h), "한그");
    // Click the city field: the name field's draft is committed with what it shows.
    let p = {
        let s = h.state();
        let doc = s.session.get(s.views[0].id).unwrap();
        let f = doc.form.iter().find(|f| f.name == "city").unwrap();
        pdfcraft_ui_egui::forms_ui::field_screen_rect(&s.views[0], &doc.info, f, 0).expect("on screen").center()
    };
    // Per frame: does a field ask for IME (None: no), and is the composition interrupted?
    let mut frames = Vec::new();
    let mut step = |h: &mut Harness<'static, PdfCraftApp>| {
        h.run_steps(1);
        frames.push(h.output().platform_output.ime.as_ref().map(|ime| ime.should_interrupt_composition));
    };
    h.hover_at(p);
    step(&mut h);
    h.drag_at(p);
    step(&mut h);
    h.drop_at(p);
    for _ in 0..3 {
        step(&mut h);
    }
    // egui-winit turns IME off and on again for either form (X11: a new input context each
    // time, which the vendored winit focuses), so the old composition never reaches the new field.
    let interrupted = frames.iter().any(|f| matches!(f, None | Some(true)));
    assert_eq!(h.state().views[0].forms.focus.as_ref().map(|f| f.name.as_str()), Some("city"));
    assert_eq!(value(&h, "name"), ["한그"], "the shown preedit is kept once");
    // The input method starts over in the new field.
    frame(&mut h, vec![preedit_end(), preedit("ㅅ")]);
    frame(&mut h, vec![preedit("서")]);
    frame(&mut h, vec![preedit("서울")]);
    frame(&mut h, vec![preedit_end(), commit("서울")]);
    assert_eq!(draft(&h), "서울");
    h.key_press(egui::Key::Enter);
    h.run_steps(3);
    assert_eq!(value(&h, "city"), ["서울"]);
    assert_eq!(value(&h, "name"), ["한그"], "nothing leaked back into the first field");
    assert!(interrupted, "the platform must be told to end the old field's composition: {frames:?}");
}
