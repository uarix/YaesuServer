use crate::{service::pixels, tr};
use ksni::{
    blocking::{Handle, TrayMethods},
    menu::StandardItem,
    Icon, MenuItem, ToolTip,
};
use std::sync::mpsc::{channel, Receiver, Sender};

pub enum Event {
    Open,
    Quit,
    Online(bool),
}
struct Item {
    events: Sender<Event>,
    label: String,
    rgb: [u8; 3],
}
impl Item {
    fn send(&self, event: Event) {
        let _ = self.events.send(event);
    }
}
impl ksni::Tray for Item {
    fn id(&self) -> String {
        "yaesu-server".into()
    }
    fn title(&self) -> String {
        "Yaesu Server".into()
    }
    fn activate(&mut self, _: i32, _: i32) {
        self.send(Event::Open)
    }
    fn icon_pixmap(&self) -> Vec<Icon> {
        let mut data = pixels(self.rgb);
        // StatusNotifierItem uses network-order ARGB, the source is RGBA.
        for pixel in data.chunks_exact_mut(4) {
            pixel.rotate_right(1);
        }
        vec![Icon {
            width: 32,
            height: 32,
            data,
        }]
    }
    fn tool_tip(&self) -> ToolTip {
        ToolTip {
            title: "Yaesu Server".into(),
            description: self.label.clone(),
            ..Default::default()
        }
    }
    fn menu(&self) -> Vec<MenuItem<Self>> {
        vec![
            StandardItem {
                label: self.label.clone(),
                enabled: false,
                ..Default::default()
            }
            .into(),
            MenuItem::Separator,
            StandardItem {
                label: tr(17).into(),
                activate: Box::new(|s: &mut Self| s.send(Event::Open)),
                ..Default::default()
            }
            .into(),
            StandardItem {
                label: tr(16).into(),
                activate: Box::new(|s: &mut Self| s.send(Event::Quit)),
                ..Default::default()
            }
            .into(),
        ]
    }
    fn watcher_offline(&self, _: ksni::OfflineReason) -> bool {
        self.send(Event::Online(false));
        true
    }
    fn watcher_online(&self) {
        self.send(Event::Online(true))
    }
}
pub struct Tray {
    handle: Option<Handle<Item>>,
    events: Receiver<Event>,
}
impl Tray {
    pub fn new() -> Self {
        let (events, rx) = channel();
        let item = Item {
            events,
            label: tr(18).into(),
            rgb: [100; 3],
        };
        let handle = item
            .spawn()
            .map_err(|e| eprintln!("StatusNotifierItem: {e}"))
            .ok();
        Self { handle, events: rx }
    }
    pub fn available(&self) -> bool {
        self.handle.as_ref().is_some_and(|h| !h.is_closed())
    }
    pub fn events(&self) -> impl Iterator<Item = Event> + '_ {
        self.events.try_iter()
    }
    pub fn update(&self, label: &str, rgb: [u8; 3]) {
        if let Some(h) = &self.handle {
            h.update(|s| {
                s.label = label.to_owned();
                s.rgb = rgb;
            });
        }
    }
}
