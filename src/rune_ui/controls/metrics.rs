/// The pane title and card edges frame a page. Inside that frame, a
/// section heading starts above the first row's mark; its actions end
/// above the row controls. Sheets use the same two edges.
#[derive(Clone, Copy)]
#[allow(dead_code)]
pub(in crate::rune_ui) struct Metrics {
    /// The common edge for section labels, row marks and actions.
    pub(in crate::rune_ui) gutter: f32,
    pub(in crate::rune_ui) section_gap: f32,
    /// From a section label to its card.
    pub(in crate::rune_ui) label_gap: f32,
    /// A row's text inset inside its card: from the page's edge to the
    /// gutter.
    pub(in crate::rune_ui) row_px: f32,
    /// Let a value's hover fill pass its chevron, to put the ink on the rail.
    pub(in crate::rune_ui) value_bleed: f32,
    /// Extra space below a two-line block: Inter's top bearing is larger.
    pub(in crate::rune_ui) copy_tail: f32,
    pub(in crate::rune_ui) row_h: f32,
    pub(in crate::rune_ui) row_h_described: f32,
    /// Pane header height.
    pub(in crate::rune_ui) header_h: f32,
    /// The sidebar holds global search, navigation and the update footer.
    pub(in crate::rune_ui) sidebar_w: f32,
    pub(in crate::rune_ui) nav_h: f32,
    /// Compact row height (menu rows).
    pub(in crate::rune_ui) row_h_compact: f32,
    /// Two-line list item height in split panes.
    pub(in crate::rune_ui) item_h: f32,
    /// Leading row icon size.
    pub(in crate::rune_ui) icon: f32,
    /// Leading icon column width (icon + gap) in settings rows and list rows.
    pub(in crate::rune_ui) icon_lead: f32,
    /// Leave the detail this much room to read before growing the list.
    pub(in crate::rune_ui) reading_w: f32,
    /// Preferred list column width in list + detail panes.
    pub(in crate::rune_ui) list_w: f32,
    /// Gap between list column and detail card.
    pub(in crate::rune_ui) split_gap: f32,
    /// Detail card inner padding on all sides.
    pub(in crate::rune_ui) detail_pad: f32,
    /// Fact label column width in detail views.
    pub(in crate::rune_ui) fact_label_w: f32,
    /// Centred empty-state and option copy width.
    pub(in crate::rune_ui) copy_w: f32,
    /// The Meetings setup column: its header, card, and action.
    pub(in crate::rune_ui) setup_w: f32,
}

pub(in crate::rune_ui) const METRICS: Metrics = Metrics {
    gutter: 32.0,
    section_gap: 24.0,
    label_gap: 8.0,
    row_px: 16.0,
    value_bleed: 8.0,
    copy_tail: 2.0,
    row_h: 44.0,
    row_h_described: 60.0,
    header_h: 56.0,
    sidebar_w: 200.0,
    nav_h: 32.0,
    row_h_compact: 28.0,
    item_h: 52.0,
    icon: 16.0,
    icon_lead: 28.0,
    reading_w: 320.0,
    list_w: 320.0,
    split_gap: 12.0,
    detail_pad: 24.0,
    fact_label_w: 120.0,
    copy_w: 280.0,
    setup_w: 480.0,
};
