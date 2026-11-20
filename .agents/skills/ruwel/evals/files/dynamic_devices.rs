use rune::{El, col, row, text};
use ruwel::{ButtonKind, HasIx, Ix, Theme, button};

pub struct TargetDevice {
    pub serial: String,
    pub label: String,
}

pub struct DevicesState {
    pub ix: Ix,
    pub devices: Vec<TargetDevice>,
    pub selected_serial: Option<String>,
}

impl HasIx for DevicesState {
    fn ix(&self) -> &Ix { &self.ix }
    fn ix_mut(&mut self) -> &mut Ix { &mut self.ix }
}

pub fn device_rows(s: &DevicesState, t: &Theme) -> El {
    let mut list = col().gap(6.0);
    for dev in &s.devices {
        let key: &'static str = Box::leak(format!("connect_{}", dev.serial).into_boxed_str());
        let label: &'static str = Box::leak(dev.label.clone().into_boxed_str());
        list = list.child(
            row()
                .gap(8.0)
                .child(text(label).font(t.body()))
                .child(button(s, t, key, "Connect", ButtonKind::Outlined, true, |_s| {
                })),
        );
    }
    list
}
