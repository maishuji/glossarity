//! Reads the label under the pointer through AT-SPI, the desktop's
//! accessibility interface.
//!
//! Open context menus are missing from an application's tree: asking the window
//! what is under the pointer returns whatever is *behind* the menu. Menus do
//! announce themselves when they open, so we remember them and ask them first.
//!
//! GTK is different: its menus are in the tree, but are not announced as such,
//! and GTK 4 does not reliably say what is under a point. We then compare
//! positions.

use std::error::Error;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread;
use std::time::{Duration, Instant};

use futures_util::future::join_all;
use zbus::blocking::{Connection, MessageIterator, connection};
use zbus::zvariant::{OwnedObjectPath, OwnedValue, Structure, Value};
use zbus::{MatchRule, message};

use crate::geometry::{Rect, Target};

type AnyError = Box<dyn Error>;
/// Bus name and object path of an accessible element.
type Element = (String, OwnedObjectPath);

const ACCESSIBLE: &str = "org.a11y.atspi.Accessible";
const COMPONENT: &str = "org.a11y.atspi.Component";
const REGISTRY: &str = "org.a11y.atspi.Registry";
const ROLE_FRAME: u32 = 23;
const ROLE_MENU: u32 = 33;
const ROLE_POPUP_MENU: u32 = 41;
/// Entries of a menu: check, plain, radio and tear-off.
const ROLES_MENU_ITEM: [u32; 4] = [8, 35, 45, 59];
/// Areas whose name, if any, describes a group and not what is under the pointer:
/// filler, list, panel, scroll pane, separator, table and tool bar.
const ROLES_AREA: [u32; 7] = [20, 31, 39, 49, 50, 55, 63];
/// Bit of the "active" state, set for the window that has the keyboard.
const STATE_ACTIVE: u32 = 1 << 1;
/// Bit of the "showing" state, for elements that are on screen.
const STATE_SHOWING: u32 = 1 << 25;
/// Bit of the "focused" state.
const STATE_FOCUSED: u32 = 1 << 12;
const SCREEN_COORDINATES: u32 = 0;
/// A stuck application must not block the lookup for long.
const CALL_TIMEOUT: Duration = Duration::from_millis(500);
const MAX_DEPTH: usize = 30;
/// Requests sent together. The connection can hold 64 unread messages.
const BATCH: usize = 32;
/// Searching a whole application for a menu stops after this time.
const SEARCH_TIMEOUT: Duration = Duration::from_millis(800);

#[derive(Debug, PartialEq)]
pub struct Label {
    pub text: String,
    pub role: String,
    pub in_menu: bool,
}

pub struct Reader {
    bus: Connection,
    open_menus: Arc<Mutex<Vec<Element>>>,
}

impl Reader {
    pub fn connect() -> Result<Self, AnyError> {
        let address: String = Connection::session()?
            .call_method(
                Some("org.a11y.Bus"),
                "/org/a11y/bus",
                Some("org.a11y.Bus"),
                "GetAddress",
                &(),
            )?
            .body()
            .deserialize()?;
        let connect = || {
            connection::Builder::address(address.as_str())?
                .method_timeout(CALL_TIMEOUT)
                .build()
        };
        let bus = connect()?;
        let open_menus = Arc::default();
        watch_menus(&connect()?, bus.clone(), Arc::clone(&open_menus))?;
        Ok(Self { bus, open_menus })
    }

    /// Returns nothing when the element has no text or cannot be found.
    pub fn label_at(&self, target: &Target) -> Result<Option<Label>, AnyError> {
        // The latest menu is on top, so a submenu wins over its parent.
        let menus = locked(&self.open_menus).clone();
        for menu in menus.iter().rev() {
            let Ok(bounds) = extents(&self.bus, menu) else {
                // Its application ended without closing the menu.
                locked(&self.open_menus).retain(|known| known != menu);
                continue;
            };
            if scale(bounds, target.window).is_some() {
                return self.read_inside(menu, bounds, target, true);
            }
        }
        for app in children(&self.bus, &registry_root()?)? {
            if process_id(&self.bus, &app.0).ok() != Some(target.pid) {
                continue;
            }
            if let Some((frame, bounds, window)) = self.frame(&app, target)? {
                let target = Target { window, ..*target };
                return self.read_inside(&frame, bounds, &target, false);
            }
            if target.popup {
                return self.read_unannounced_menu(&app, target);
            }
        }
        Ok(None)
    }

    /// Finds the element for the window under the pointer, with its bounds and
    /// the matching part of the window: some applications count their shadow.
    fn frame(
        &self,
        app: &Element,
        target: &Target,
    ) -> Result<Option<(Element, Rect, Rect)>, AnyError> {
        let frames = children(&self.bus, app)?.into_iter().filter_map(|frame| {
            // A popup can have the shape of the main window by coincidence.
            if target.popup && role(&self.bus, &frame).ok()? == ROLE_FRAME {
                return None;
            }
            let bounds = extents(&self.bus, &frame).ok()?;
            let (ratio, window) = best_match(bounds, target)?;
            let distance = (f64::from(bounds.x) * ratio - f64::from(window.x)).abs()
                + (f64::from(bounds.y) * ratio - f64::from(window.y)).abs();
            // GTK 4 reports every window at the same place: prefer the active one.
            let inactive = !has_state(&self.bus, &frame, STATE_ACTIVE).unwrap_or(false);
            Some((distance, inactive, frame, bounds, window))
        });
        let nearest = frames.min_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
        Ok(nearest.map(|(_, _, frame, bounds, window)| (frame, bounds, window)))
    }

    /// Reads a menu of GTK. In GTK 4, its position in the tree is wrong, but its
    /// size is right, and so are the positions of the entries relative to it. In
    /// GTK 3, the entries have the right position on the screen.
    fn read_unannounced_menu(
        &self,
        app: &Element,
        target: &Target,
    ) -> Result<Option<Label>, AnyError> {
        let deadline = Instant::now() + SEARCH_TIMEOUT;
        let is_menu = |role| [ROLE_MENU, ROLE_POPUP_MENU].contains(&role);
        let mut everywhere = Vec::new();
        let menu = self.search(app, deadline, |element, role| {
            // An entry that opens a submenu is a menu too.
            if is_menu(role) || ROLES_MENU_ITEM.contains(&role) {
                everywhere.push(element.clone());
            }
            let bounds = is_menu(role).then(|| extents(&self.bus, element).ok())??;
            scale(bounds, target.window).map(|_| (element.clone(), bounds))
        });
        let Some((menu, bounds)) = menu else {
            let areas = all_extents(&self.bus, &everywhere);
            let entry = everywhere.iter().zip(areas).rev().find(|(entry, area)| {
                // The innermost comes last, so a submenu wins over its parent.
                area.is_some_and(|area| area.contains(target.x, target.y))
                    && has_state(&self.bus, entry, STATE_SHOWING).unwrap_or(false)
            });
            let text = entry.and_then(|(entry, _)| name(&self.bus, entry).ok());
            return Ok(text.and_then(menu_label));
        };
        let (x, y) = to_application(bounds, target);
        // The margins at the sides belong to the entry too: compare rows only.
        let mut entries = Vec::new();
        self.search(&menu, deadline, |element, role| {
            if ROLES_MENU_ITEM.contains(&role) {
                entries.push(element.clone());
            }
            None::<()>
        });
        let areas = all_extents(&self.bus, &entries);
        let rows = entries.iter().zip(areas).filter(|(_, area)| {
            area.is_some_and(|area| area.width > 0 && area.contains(area.x, y))
        });
        let rows: Vec<_> = rows.map(|(entry, _)| entry).collect();
        let shown = match rows[..] {
            [] | [_] => rows.first(),
            // A submenu replaces the entries, but the hidden ones keep their
            // position. The keyboard focus is always on the visible page.
            _ => {
                let focused =
                    |entry: &&Element| has_state(&self.bus, entry, STATE_FOCUSED).unwrap_or(false);
                let page = entries.iter().find(focused).and_then(|e| self.page(e));
                let on_page = rows.iter().find(|row| self.page(row) == page);
                on_page.or(rows.first())
            }
        };
        let text = shown.and_then(|row| name(&self.bus, row).ok());
        // A menu can hold other things, such as a text beside two buttons.
        let text = text.or_else(|| {
            let other = self.search_at(&menu, (x, y), deadline, MAX_DEPTH)?;
            name(&self.bus, &other).ok()
        });
        Ok(text.and_then(menu_label))
    }

    /// The page of a GTK 4 menu that holds an entry. Pages are the only elements
    /// without a position.
    fn page(&self, entry: &Element) -> Option<Element> {
        let mut element = entry.clone();
        for _ in 0..MAX_DEPTH {
            element = parent(&self.bus, &element).ok()?;
            if extents(&self.bus, &element).is_err() {
                return Some(element);
            }
        }
        None
    }

    /// Looks through an element and everything inside it, nearest first, until
    /// `check` finds something. Elements that disappear meanwhile are skipped.
    fn search<T>(
        &self,
        start: &Element,
        deadline: Instant,
        mut check: impl FnMut(&Element, u32) -> Option<T>,
    ) -> Option<T> {
        let mut level = vec![start.clone()];
        while !level.is_empty() {
            let mut next = Vec::new();
            for elements in level.chunks(BATCH) {
                if Instant::now() > deadline {
                    log::warn!("gave up searching for an open menu");
                    return None;
                }
                let roles = call_all(&self.bus, elements, ACCESSIBLE, "GetRole", &());
                for (element, reply) in elements.iter().zip(roles) {
                    let role = reply.and_then(|reply| reply.body().deserialize().ok());
                    if let Some(found) = role.and_then(|role| check(element, role)) {
                        return Some(found);
                    }
                }
                let children = call_all(&self.bus, elements, ACCESSIBLE, "GetChildren", &());
                for reply in children.into_iter().flatten() {
                    next.extend(
                        reply
                            .body()
                            .deserialize::<Vec<Element>>()
                            .unwrap_or_default(),
                    );
                }
            }
            level = next;
        }
        None
    }

    /// Finds the innermost element with a text at a position, for applications
    /// that do not answer that question themselves.
    fn search_at(
        &self,
        container: &Element,
        (x, y): (i32, i32),
        deadline: Instant,
        depth: usize,
    ) -> Option<Element> {
        let children = children(&self.bus, container).ok()?;
        let areas = all_extents(&self.bus, &children);
        // The last child is drawn on top.
        for (child, area) in children.into_iter().zip(areas).rev() {
            if depth == 0 || Instant::now() > deadline {
                return None;
            }
            // Some GTK 4 elements have no position, but their children do.
            let contains = area.is_none_or(|area| area.contains(x, y));
            if !contains {
                continue;
            }
            let role = role(&self.bus, &child).unwrap_or_default();
            // Closed menus stay in the tree, with a position that means nothing.
            if [ROLE_MENU, ROLE_POPUP_MENU].contains(&role) {
                continue;
            }
            let inner = self.search_at(&child, (x, y), deadline, depth - 1);
            if inner.is_some() {
                return inner;
            }
            if !ROLES_AREA.contains(&role)
                && name(&self.bus, &child).is_ok_and(|text| is_label(&text))
            {
                return Some(child);
            }
        }
        None
    }

    fn read_inside(
        &self,
        container: &Element,
        bounds: Rect,
        target: &Target,
        in_menu: bool,
    ) -> Result<Option<Label>, AnyError> {
        let (x, y) = to_application(bounds, target);
        let mut element = container.clone();
        for _ in 0..MAX_DEPTH {
            let reply = call(
                &self.bus,
                &element,
                COMPONENT,
                "GetAccessibleAtPoint",
                &(x, y, SCREEN_COORDINATES),
            );
            let Ok(next) = reply.and_then(|r| Ok(r.body().deserialize::<Element>()?)) else {
                break;
            };
            if next == element || next.1.as_str().ends_with("/null") {
                break;
            }
            element = next;
        }
        if element == *container {
            let deadline = Instant::now() + SEARCH_TIMEOUT;
            let Some(found) = self.search_at(container, (x, y), deadline, MAX_DEPTH) else {
                return Ok(None);
            };
            element = found;
        }
        let text = name(&self.bus, &element)?;
        let role = call(&self.bus, &element, ACCESSIBLE, "GetRoleName", &())?
            .body()
            .deserialize()?;
        Ok(is_label(&text).then_some(Label {
            text,
            role,
            in_menu,
        }))
    }
}

fn menu_label(text: String) -> Option<Label> {
    is_label(&text).then(|| Label {
        text,
        role: "menu item".to_owned(),
        in_menu: true,
    })
}

/// GTK 4 names elements without a text after their class, such as "GtkImage".
fn is_label(text: &str) -> bool {
    let is_class = |prefix| {
        let rest = text.strip_prefix(prefix);
        rest.is_some_and(|rest| rest.starts_with(|c: char| c.is_ascii_uppercase()))
    };
    !text.trim().is_empty() && !is_class("Gtk") && !is_class("Adw")
}

/// Compares an element with the window, with and without its shadow. Returns
/// the scale and the variant whose shape is closest.
fn best_match(bounds: Rect, target: &Target) -> Option<(f64, Rect)> {
    let variants = [target.visible, target.window].into_iter();
    let matches = variants.filter_map(|window| Some((scale(bounds, window)?, window)));
    matches.min_by(|(_, a), (_, b)| distortion(bounds, *a).total_cmp(&distortion(bounds, *b)))
}

/// Zero if both have the same shape.
fn distortion(bounds: Rect, window: Rect) -> f64 {
    let horizontal = f64::from(window.width) / f64::from(bounds.width);
    let vertical = f64::from(window.height) / f64::from(bounds.height);
    (horizontal / vertical - 1.0).abs()
}

/// Physical pixels per application pixel, if both describe the same window.
/// Qt applications report unscaled sizes on a scaled display.
fn scale(bounds: Rect, window: Rect) -> Option<f64> {
    if bounds.width <= 0 || bounds.height <= 0 {
        return None;
    }
    let horizontal = f64::from(window.width) / f64::from(bounds.width);
    let same_shape = distortion(bounds, window) < 0.02;
    (same_shape && (0.4..=4.1).contains(&horizontal)).then_some(horizontal)
}

/// Converts the pointer position to the application's own coordinates.
fn to_application(bounds: Rect, target: &Target) -> (i32, i32) {
    let convert = |at: i32, window: i32, window_size: i32, start: i32, size: i32| {
        start + (at - window) * size / window_size
    };
    let w = target.window;
    (
        convert(target.x, w.x, w.width, bounds.x, bounds.width),
        convert(target.y, w.y, w.height, bounds.y, bounds.height),
    )
}

/// The list stays valid even if a thread stopped while holding it.
fn locked(menus: &Mutex<Vec<Element>>) -> MutexGuard<'_, Vec<Element>> {
    menus.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Listens on `events` and asks questions on `bus`. They must be different
/// connections: a burst of events fills the queue of the first one, and a reply
/// waiting behind them would never arrive.
fn watch_menus(
    events: &Connection,
    bus: Connection,
    open: Arc<Mutex<Vec<Element>>>,
) -> Result<(), AnyError> {
    let rule = MatchRule::builder()
        .msg_type(message::Type::Signal)
        .interface("org.a11y.atspi.Event.Object")?
        .member("StateChanged")?
        .arg(0, "showing")?
        .build();
    let signals = MessageIterator::for_match_rule(rule, events, None)?;
    // Applications send these events only when someone has asked for them.
    events.call_method(
        Some(REGISTRY),
        "/org/a11y/atspi/registry",
        Some(REGISTRY),
        "RegisterEvent",
        &("object:state-changed:showing", Vec::<String>::new(), ""),
    )?;
    thread::spawn(move || {
        for signal in signals.flatten() {
            let Some((element, showing)) = showing_change(&signal) else {
                continue;
            };
            locked(&open).retain(|known| *known != element);
            if showing && role(&bus, &element).ok() == Some(ROLE_POPUP_MENU) {
                locked(&open).push(element);
            }
        }
    });
    Ok(())
}

fn showing_change(signal: &zbus::Message) -> Option<(Element, bool)> {
    let header = signal.header();
    let body = signal.body();
    let body: Structure = body.deserialize().ok()?;
    let [Value::Str(state), Value::I32(on), ..] = body.fields() else {
        return None;
    };
    if state.as_str() != "showing" {
        return None;
    }
    let element = (
        header.sender()?.to_string(),
        header.path()?.to_owned().into(),
    );
    Some((element, *on != 0))
}

fn registry_root() -> Result<Element, AnyError> {
    Ok((
        REGISTRY.into(),
        "/org/a11y/atspi/accessible/root".try_into()?,
    ))
}

fn call<B>(
    bus: &Connection,
    element: &Element,
    interface: &str,
    method: &str,
    body: &B,
) -> Result<zbus::Message, AnyError>
where
    B: serde::ser::Serialize + zbus::zvariant::DynamicType,
{
    Ok(bus.call_method(
        Some(element.0.as_str()),
        &element.1,
        Some(interface),
        method,
        body,
    )?)
}

/// Asks every element the same question at once. A busy application answers
/// between two drawings, so asking one after another could take a second.
fn call_all<B>(
    bus: &Connection,
    elements: &[Element],
    interface: &str,
    method: &str,
    body: &B,
) -> Vec<Option<zbus::Message>>
where
    B: serde::ser::Serialize + zbus::zvariant::DynamicType,
{
    let batches = elements.chunks(BATCH).flat_map(|batch| {
        let calls = batch.iter().map(|(name, path)| {
            bus.inner()
                .call_method(Some(name.as_str()), path, Some(interface), method, body)
        });
        zbus::block_on(join_all(calls))
    });
    batches.map(Result::ok).collect()
}

fn all_extents(bus: &Connection, elements: &[Element]) -> Vec<Option<Rect>> {
    let replies = call_all(bus, elements, COMPONENT, "GetExtents", &SCREEN_COORDINATES);
    replies
        .into_iter()
        .map(|reply| to_rect(&reply?).ok())
        .collect()
}

fn children(bus: &Connection, element: &Element) -> Result<Vec<Element>, AnyError> {
    Ok(call(bus, element, ACCESSIBLE, "GetChildren", &())?
        .body()
        .deserialize()?)
}

fn role(bus: &Connection, element: &Element) -> Result<u32, AnyError> {
    Ok(call(bus, element, ACCESSIBLE, "GetRole", &())?
        .body()
        .deserialize()?)
}

fn has_state(bus: &Connection, element: &Element, state: u32) -> Result<bool, AnyError> {
    let reply = call(bus, element, ACCESSIBLE, "GetState", &())?;
    let states: Vec<u32> = reply.body().deserialize()?;
    Ok(states.first().is_some_and(|first| first & state != 0))
}

fn name(bus: &Connection, element: &Element) -> Result<String, AnyError> {
    Ok(String::try_from(property(bus, element, "Name")?)?)
}

fn parent(bus: &Connection, element: &Element) -> Result<Element, AnyError> {
    Ok(property(bus, element, "Parent")?.try_into()?)
}

fn property(bus: &Connection, element: &Element, name: &str) -> Result<OwnedValue, AnyError> {
    let properties = "org.freedesktop.DBus.Properties";
    let reply = call(bus, element, properties, "Get", &(ACCESSIBLE, name))?;
    Ok(reply.body().deserialize()?)
}

fn extents(bus: &Connection, element: &Element) -> Result<Rect, AnyError> {
    to_rect(&call(
        bus,
        element,
        COMPONENT,
        "GetExtents",
        &SCREEN_COORDINATES,
    )?)
}

fn to_rect(reply: &zbus::Message) -> Result<Rect, AnyError> {
    let ((x, y, width, height),): ((i32, i32, i32, i32),) = reply.body().deserialize()?;
    Ok(Rect {
        x,
        y,
        width,
        height,
    })
}

fn process_id(bus: &Connection, name: &str) -> Result<u32, AnyError> {
    let service = "org.freedesktop.DBus";
    let reply = bus.call_method(
        Some(service),
        "/org/freedesktop/DBus",
        Some(service),
        "GetConnectionUnixProcessID",
        &name,
    )?;
    Ok(reply.body().deserialize()?)
}

#[cfg(test)]
mod tests {
    use super::{Rect, Target, best_match, is_label, scale, to_application};

    const fn rect(x: i32, y: i32, width: i32, height: i32) -> Rect {
        Rect {
            x,
            y,
            width,
            height,
        }
    }

    #[test]
    fn scale_matches_windows_of_the_same_shape() {
        assert_eq!(scale(rect(0, 0, 200, 100), rect(0, 0, 300, 150)), Some(1.5));
        assert_eq!(scale(rect(0, 0, 200, 100), rect(0, 0, 300, 300)), None);
        assert_eq!(scale(rect(0, 0, 0, 0), rect(0, 0, 300, 300)), None);
    }

    #[test]
    fn pointer_is_converted_to_application_pixels() {
        let target = Target {
            x: 450,
            y: 330,
            pid: 1,
            window: rect(300, 300, 300, 150),
            visible: rect(300, 300, 300, 150),
            popup: false,
        };
        assert_eq!(
            to_application(rect(200, 200, 200, 100), &target),
            (300, 220)
        );
    }

    #[test]
    fn the_shadow_is_ignored_when_the_application_does_not_count_it() {
        // A large window, where both variants have nearly the same shape.
        let mut target = Target {
            x: 0,
            y: 0,
            pid: 1,
            window: rect(0, 0, 3922, 2182),
            visible: rect(61, 55, 3800, 2060),
            popup: false,
        };
        let without = best_match(rect(0, 0, 3800, 2060), &target);
        assert_eq!(without, Some((1.0, target.visible)));
        let with = best_match(rect(0, 0, 3922, 2182), &target);
        assert_eq!(with, Some((1.0, target.window)));
        target.visible = target.window;
        assert_eq!(best_match(rect(0, 0, 500, 500), &target), None);
    }

    #[test]
    fn class_names_are_not_labels() {
        assert!(!is_label("GtkImage"));
        assert!(!is_label("AdwTab"));
        assert!(!is_label(" "));
        assert!(is_label("잘라내기(T)"));
        assert!(is_label("Gtk"));
    }
}
