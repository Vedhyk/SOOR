use super::*;

/// Canonical 5-tower Angkor Wat silhouette shared by the Sidebar brand header,
/// Selection Pill trigger, and Result cards.
pub(in crate::rune_ui) static ANGKOR_MARK: rune::Icon = rune::Icon {
    name: "soor-angkor-mark",
    view: 36.0,
    body: "<path d=\"M2 25v-6l2-5 2 5v3h2V14l2-6 2 6v5h3V10l3-7 3 7v9h3v-5l2-6 2 6v8h2v-3l2-5 2 5v6H21v-3a3 3 0 0 0-6 0v3zM3 27h30v2H3zM7 31h22v2H7z\" fill=\"currentColor\"/>",
};

pub(in crate::rune_ui) fn apply(kit: &mut Kit, dark: bool) {
    // Warm brass against basalt. Keep dark ink on a light window.
    let brass = Color::srgb(0xe5a93b);
    let basalt = Color::srgb(0x131720);
    let accent = if dark {
        Color::srgb(0xffd166)
    } else {
        Color::srgb(0x805216)
    };
    kit.c.text_accent = accent;
    kit.c.icon_accent = accent;
    kit.c.border_focus = brass;
    kit.c.bg_accent = brass;
    kit.c.knob_on = basalt;
    kit.c.bg_contrast = brass;
    kit.c.text_contrast = basalt;
    kit.c.icon_contrast = basalt;
    if dark {
        kit.c.bg_deep = basalt;
        kit.c.page = basalt;
        kit.c.bg_base = Color::srgb(0x191f2a);
        kit.c.surface_base = Color::srgb(0x232936);
        kit.c.layer_01 = kit.c.surface_base;
        kit.c.surface_raised = Color::srgb(0x2b3241);
        kit.c.border_muted = Color::srgb(0x363e4c);
        kit.c.text_base = Color::srgb(0xf5f5f7);
        kit.c.text_muted = Color::srgb(0xa8adb8);
        kit.c.icon_muted = Color::srgb(0xc8a97e);
    }
    let heading = rune::Family::Named("Kantumruy Pro");
    kit.ty.body_medium.family = heading;
    kit.ty.ui.family = heading;
    kit.ty.ui_medium.family = heading;
    kit.ty.body.family = rune::Family::Named("Noto Sans Khmer");
    kit.ty.body.line_height = kit.ty.body.line_height.max(22.0);
}

// Keep a single text run for shaping, accessibility and settings search.
impl Paint {
    pub(in crate::rune_ui) fn branded(self, title: &str) -> El {
        let spans = ["SOOR", "សូរ"]
            .into_iter()
            .flat_map(|name| {
                title
                    .match_indices(name)
                    .map(move |(i, word)| rune::Span::new(i, i + word.len()).color(self.accent()))
            })
            .collect::<Vec<_>>();
        text(title).spans(spans)
    }
}
