use super::*;
pub(super) fn apply(kit: &mut Kit, dark: bool) {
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
    if dark {
        kit.c.bg_deep = basalt;
        kit.c.page = basalt;
        kit.c.bg_base = Color::srgb(0x232936);
        kit.c.icon_muted = Color::srgb(0xc8a97e);
    }
    kit.ty.body_medium.family = rune::Family::Named("Kantumruy Pro");
}
