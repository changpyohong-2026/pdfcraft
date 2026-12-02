//! vendor/winit patch (1) (vendor/README.md).

#[test]
fn winit_focuses_the_x11_input_context_it_replaces() {
    // egui-winit turns IME on when a text field gains focus, off when it loses it, and off and on
    // again to interrupt a composition (PdfCraft does that when focus moves between fields). On
    // X11, winit 0.30.13 replaces the window's input context each time and leaves focusing the new
    // one to the next focus event, which never comes while the window keeps the focus: the input
    // method stops composing in PdfCraft's fields. vendor/winit focuses the replacement once the
    // queued requests are handled (rust-windowing/winit#4727). A re-vendored copy without the patch
    // would silently bring the bug back.
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let manifest = std::fs::read_to_string(root.join("Cargo.toml")).unwrap();
    assert!(manifest.contains("winit = { path = \"vendor/winit\" }"), "the workspace no longer uses the vendored winit");
    let x11 = root.join("vendor/winit/src/platform_impl/linux/x11");
    let ime = std::fs::read_to_string(x11.join("ime/mod.rs")).unwrap();
    assert!(
        ime.contains("allowed: bool,\n    ) -> Result<bool, ImeContextCreationError> {"),
        "set_ime_allowed no longer says whether it replaced the context"
    );
    let events = std::fs::read_to_string(x11.join("event_processor.rs")).unwrap();
    assert!(events.contains("Ok(true) => ime_focus = Some(window_id),"), "a replaced input context is not focused");
    assert!(events.contains("let _ = ime.get_mut().focus(window_id);"), "a replaced input context is not focused");
}

/// vendor/winit patch (2) (vendor/README.md): a preedit update opens a composition instead of
/// being dropped, so fcitx5's next Hangul syllable after a commit shows at once.
#[test]
fn winit_keeps_preedit_updates_that_start_a_composition() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let events = std::fs::read_to_string(root.join("vendor/winit/src/platform_impl/linux/x11/event_processor.rs")).unwrap();
    assert!(!events.contains("ImeEvent::Update(text, position) if self.is_composing"), "preedit updates outside a composition are dropped again");
    assert!(
        events.contains("ImeEvent::Update(text, position) => {\n                    self.is_composing = true;"),
        "a preedit update no longer starts a composition"
    );
}
