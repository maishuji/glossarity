//! Reads the label under the pointer through AT-SPI, the desktop's
//! accessibility interface.
//!
//! Open context menus are missing from an application's tree: asking the window
//! what is under the pointer returns whatever is *behind* the menu. Menus do
//! announce themselves when they open, so we remember them and ask them first.

use std::error::Error;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread;
use std::time::Duration;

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
const ROLE_POPUP_MENU: u32 = 41;
const SCREEN_COORDINATES: u32 = 0;
/// A stuck application must not block the lookup for long.
const CALL_TIMEOUT: Duration = Duration::from_millis(500);
const MAX_DEPTH: usize = 30;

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
            let frame = children(&self.bus, &app)?
                .into_iter()
                .filter_map(|frame| {
                    let bounds = extents(&self.bus, &frame).ok()?;
                    let ratio = scale(bounds, target.window)?;
                    let distance = (f64::from(bounds.x) * ratio - f64::from(target.window.x)).abs()
                        + (f64::from(bounds.y) * ratio - f64::from(target.window.y)).abs();
                    Some((distance, frame, bounds))
                })
                .min_by(|a, b| a.0.total_cmp(&b.0));
            if let Some((_, frame, bounds)) = frame {
                return self.read_inside(&frame, bounds, target, false);
            }
        }
        Ok(None)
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
            return Ok(None);
        }
        let text = name(&self.bus, &element)?;
        let role = call(&self.bus, &element, ACCESSIBLE, "GetRoleName", &())?
            .body()
            .deserialize()?;
        Ok((!text.trim().is_empty()).then_some(Label {
            text,
            role,
            in_menu,
        }))
    }
}

/// Physical pixels per application pixel, if both describe the same window.
/// Qt applications report unscaled sizes on a scaled display.
fn scale(bounds: Rect, window: Rect) -> Option<f64> {
    if bounds.width <= 0 || bounds.height <= 0 {
        return None;
    }
    let horizontal = f64::from(window.width) / f64::from(bounds.width);
    let vertical = f64::from(window.height) / f64::from(bounds.height);
    let same_shape = (horizontal / vertical - 1.0).abs() < 0.02;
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

fn name(bus: &Connection, element: &Element) -> Result<String, AnyError> {
    let properties = "org.freedesktop.DBus.Properties";
    let reply = call(bus, element, properties, "Get", &(ACCESSIBLE, "Name"))?;
    let value: OwnedValue = reply.body().deserialize()?;
    Ok(String::try_from(value)?)
}

fn extents(bus: &Connection, element: &Element) -> Result<Rect, AnyError> {
    let reply = call(bus, element, COMPONENT, "GetExtents", &SCREEN_COORDINATES)?;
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
    use super::{Rect, Target, scale, to_application};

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
        };
        assert_eq!(
            to_application(rect(200, 200, 200, 100), &target),
            (300, 220)
        );
    }
}
