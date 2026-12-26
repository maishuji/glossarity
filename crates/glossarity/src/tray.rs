//! The icon in the system tray.

use std::sync::mpsc::Sender;

use ksni::blocking::{Handle, TrayMethods};
use ksni::menu::{CheckmarkItem, MenuItem, StandardItem};
use ksni::{Icon, Status, ToolTip};

use crate::background::Event;
use crate::draw::Renderer;

/// Sizes for normal and scaled panels, in pixels.
const ICON_SIZES: [u16; 4] = [22, 32, 48, 64];

pub struct Tray {
    enabled: bool,
    icons_on: Vec<Icon>,
    icons_off: Vec<Icon>,
    events: Sender<Event>,
}

/// Shows the icon. If the desktop has no tray yet, it appears later.
pub fn start(
    renderer: &mut Renderer,
    enabled: bool,
    events: Sender<Event>,
) -> Result<Handle<Tray>, ksni::Error> {
    let mut icons = |enabled| {
        let icon = |size| Icon {
            width: i32::from(size),
            height: i32::from(size),
            data: renderer.icon(size, enabled),
        };
        ICON_SIZES.map(icon).into()
    };
    let tray = Tray {
        enabled,
        icons_on: icons(true),
        icons_off: icons(false),
        events,
    };
    tray.assume_sni_available(true).spawn()
}

impl Tray {
    pub fn set_enabled(&mut self, enabled: bool) {
        self.enabled = enabled;
    }

    fn send(&self, event: Event) {
        // Sending fails only while the program is ending.
        let _ = self.events.send(event);
    }
}

impl ksni::Tray for Tray {
    fn id(&self) -> String {
        "glossarity".to_owned()
    }

    fn title(&self) -> String {
        "Glossarity".to_owned()
    }

    /// Nothing here needs attention, so the desktop may hide the icon.
    fn status(&self) -> Status {
        Status::Passive
    }

    fn icon_pixmap(&self) -> Vec<Icon> {
        let icons = if self.enabled {
            &self.icons_on
        } else {
            &self.icons_off
        };
        icons.clone()
    }

    fn tool_tip(&self) -> ToolTip {
        let description = if self.enabled {
            "On: double-tap Left Ctrl on a label"
        } else {
            "Off"
        };
        ToolTip {
            title: self.title(),
            description: description.to_owned(),
            ..ToolTip::default()
        }
    }

    fn activate(&mut self, _x: i32, _y: i32) {
        self.send(Event::OpenSettings);
    }

    fn menu(&self) -> Vec<MenuItem<Self>> {
        vec![
            CheckmarkItem {
                label: "Translate labels".to_owned(),
                checked: self.enabled,
                activate: Box::new(|tray: &mut Self| tray.send(Event::Toggle)),
                ..CheckmarkItem::default()
            }
            .into(),
            StandardItem {
                label: "Settings…".to_owned(),
                activate: Box::new(|tray: &mut Self| tray.send(Event::OpenSettings)),
                ..StandardItem::default()
            }
            .into(),
            MenuItem::Separator,
            StandardItem {
                label: "Quit".to_owned(),
                activate: Box::new(|tray: &mut Self| tray.send(Event::Quit)),
                ..StandardItem::default()
            }
            .into(),
        ]
    }
}
