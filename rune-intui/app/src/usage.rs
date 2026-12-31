//! Shows how much memory and CPU the app uses, as a small text for its status bar. See `docs/usage.md`.
use rune::{Cx, El, Tx, WakeKey, col, text};
use ruwel::{HasIx, Theme, ruwel::{icon_button::icon_action_tooltip_placement, theme::TooltipStyle, tooltip::{TooltipState, tooltip_area, tooltip_popup, tooltip_text}}};
use ruwel_app_core::usage::{Meter, Usage, cores};

/// The key of the text.
pub const INDICATOR: &str = "usage";
/// The key of its tooltip.
pub const TOOLTIP: &str = "usage.tooltip";

/// Seconds between two readings.
const EVERY: f64 = 2.0;
const WAKE: WakeKey = WakeKey::new(0x7275_7765_6c75_7361);

/// What the app keeps. A window can have one.
pub struct UsageIndicator {
    read: Box<dyn Fn() -> Option<Usage>>,
    meter: Meter,
    /// The memory in bytes, and how many cores are busy.
    now: Option<(u64, Option<f64>)>,
    on_screen: bool,
    /// When to read again, on the window's clock. `None` while nobody can see the text.
    due: Option<f64>,
    tooltip: TooltipState,
}

impl UsageIndicator {
    /// `read` is [`ruwel_app_core::usage::read`], or the app's own, for example to add its child processes.
    pub fn new(read: impl Fn() -> Option<Usage> + 'static) -> Self {
        let now = read().map(|usage| (usage.memory, None));
        Self { read: Box::new(read), meter: Meter::default(), now, on_screen: false, due: None, tooltip: TooltipState::default() }
    }

    /// Reads again when it is time. Call it from the app's poll, with `s.ix().presses`: it says whether to draw again.
    pub fn poll(&mut self, style: &TooltipStyle, presses: u32, tx: &mut Tx) -> bool {
        let clock = tx.clock();
        let (tooltip, wake) = self.tooltip.poll(style, clock, presses);
        if let Some(at) = wake { tx.wake_at(at) }
        if !self.on_screen || !tx.window_visible() {
            if self.due.take().is_some() { tx.cancel_wake(WAKE) }
            return tooltip;
        }
        let before = self.texts();
        // After a pause, the load since the last reading says nothing about now.
        if self.due.is_none() { self.meter.restart() }
        if self.due.is_none_or(|due| due <= clock) {
            self.now = (self.read)().map(|usage| (usage.memory, self.meter.busy_cores(clock, usage.cpu)));
            self.due = Some(clock + EVERY);
        }
        if let Some(due) = self.due { tx.wake_at_key(WAKE, due) }
        tooltip || self.texts() != before
    }

    /// The text of the indicator, and the lines of its tooltip.
    fn texts(&self) -> Option<(String, Vec<String>)> {
        let (memory, busy) = self.now?;
        let mb = memory as f64 / f64::from(1 << 20);
        let memory = if mb < 1023.5 { format!("{mb:.0} MB") } else { format!("{:.1} GB", mb / 1024.0) };
        let mut lines = vec![format!("Memory that only this app uses: {memory}")];
        let Some(busy) = busy else { return Some((memory, lines)) };
        let cores = cores();
        let share = format!("{:.0}%", (100.0 * busy / cores as f64).min(100.0));
        lines.push(format!("CPU: {busy:.1} of {cores} cores, {share} of this computer"));
        Some((format!("{memory} · {share}"), lines))
    }
}

/// The text for the end of the status bar, such as "312 MB · 4%". `None` where the system doesn't say what the app uses, as in a
/// browser. It reads only while it is on screen, and a click on it does nothing.
pub fn usage_indicator<S: HasIx>(t: &Theme, usage: &UsageIndicator, usage_mut: impl Fn(&mut S) -> &mut UsageIndicator + Copy + 'static) -> Option<El> {
    let (shown, lines) = usage.texts()?;
    let content = text(shown).font(t.body()).rounded_lines().text_box_trim(rune::TextBoxTrim::Both).single_line().color(t.content_color)
        .key(INDICATOR).label(lines.join(". "))
        .on_visible(move |s: &mut S, on_screen, tx| {
            usage_mut(s).on_screen = on_screen;
            // The poll starts or stops the readings. The text itself didn't change.
            tx.wake_at(tx.clock());
            tx.live_only();
        });
    Some(tooltip_area(&t.tooltip, move |s: &mut S| &mut usage_mut(s).tooltip, content))
}

/// What the numbers mean, while the pointer is over the text. Attach it at the root of the window, after everything it covers.
pub fn usage_tooltip<S: HasIx>(s: &S, cx: &Cx<S>, t: &Theme, usage: &UsageIndicator) -> Option<El> {
    let (_, lines) = usage.texts()?;
    tooltip_popup(s, cx, &t.tooltip, &icon_action_tooltip_placement(), INDICATOR, TOOLTIP, &usage.tooltip,
        || col().children(lines.iter().map(|line| tooltip_text(t, &t.tooltip, cx.env().scale, line))))
}
