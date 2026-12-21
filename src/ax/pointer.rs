//! Core Graphics events in global screen points. Check window ownership before posting.
mod youtube;
use super::*;
use core_foundation::base::CFTypeRef;
use serde::Deserialize;
use std::{
    ffi::c_void,
    sync::atomic::{AtomicBool, Ordering},
    thread,
};

#[derive(Serialize, Deserialize, Debug, PartialEq, Clone, Copy)]
#[serde(rename_all = "lowercase")]
pub enum Direction {
    Up,
    Down,
}

#[derive(Serialize, Deserialize, Debug, PartialEq, Clone, Copy)]
#[serde(rename_all = "snake_case")]
pub enum Gesture {
    Move,
    Hover,
    Click,
    DoubleClick,
    RightClick,
}

#[derive(Serialize, Deserialize, Debug, PartialEq)]
#[serde(
    tag = "name",
    content = "arguments",
    rename_all = "snake_case",
    deny_unknown_fields
)]
pub enum Task {
    FindControl {
        label: String,
    },
    BrowserNavigation {
        action: String,
    },
    PlayVisibleVideo {
        #[serde(deserialize_with = "video_position")]
        position: u8,
    },
    ArrangeWindow {
        layout: String,
    },
    FindYoutubeVideo {
        topic: String,
    },
    PlayRandomVideo {},
    SearchYoutubeAndPlayRandom {
        query: String,
    },
    Scroll {
        direction: Direction,
    },
    Mouse {
        gesture: Gesture,
        x: i32,
        y: i32,
    },
    Drag {
        x: i32,
        y: i32,
        to_x: i32,
        to_y: i32,
    },
}

#[derive(Serialize, Deserialize, Debug, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct PointerPlan {
    pub tool_calls: [Task; 1],
}

pub const ORDINALS: [&str; 10] = [
    "first", "second", "third", "fourth", "fifth", "sixth", "seventh", "eighth", "ninth", "tenth",
];
fn video_position<'de, D: serde::Deserializer<'de>>(d: D) -> Result<u8, D::Error> {
    let value = serde_json::Value::deserialize(d)?;
    if let Some(n) = value.as_u64() {
        return u8::try_from(n).map_err(serde::de::Error::custom);
    }
    ORDINALS
        .iter()
        .position(|w| Some(*w) == value.as_str())
        .map(|i| i as u8 + 1)
        .ok_or_else(|| serde::de::Error::custom("Invalid video position"))
}
impl PointerPlan {
    pub fn validate(&self) -> Result<(), String> {
        let valid = |x: i32, y: i32| x.unsigned_abs() <= 100000 && y.unsigned_abs() <= 100000;
        match &self.tool_calls[0] {
            Task::BrowserNavigation { action }
                if !matches!(
                    action.as_str(),
                    "back" | "forward" | "reload" | "new tab" | "next tab" | "previous tab"
                ) =>
            {
                Err("Unsupported browser action.".into())
            }
            Task::PlayVisibleVideo { position } if !(1..=10).contains(position) => {
                Err("Choose a video from 1 to 10.".into())
            }
            Task::ArrangeWindow { layout }
                if !matches!(
                    layout.as_str(),
                    "left" | "right" | "maximize" | "center" | "restore"
                ) =>
            {
                Err("Unknown window layout.".into())
            }
            Task::FindControl { label: topic }
            | Task::FindYoutubeVideo { topic }
            | Task::SearchYoutubeAndPlayRandom { query: topic }
                if topic.trim().is_empty()
                    || topic.len() > 160
                    || topic.chars().any(char::is_control) =>
            {
                Err("Expected a short, nonempty label or topic.".into())
            }
            Task::Mouse { x, y, .. } if !valid(*x, *y) => Err("Invalid screen coordinates.".into()),
            Task::Drag { x, y, to_x, to_y } if !valid(*x, *y) || !valid(*to_x, *to_y) => {
                Err("Invalid drag coordinates.".into())
            }
            _ => Ok(()),
        }
    }

    pub fn execute(self, pid: Option<i32>) -> Result<Vec<String>, String> {
        self.validate()?;
        let current = || {
            if pid.is_none() {
                eprintln!("Switch to the target window within 3 seconds. Hold Escape to cancel.");
                pause(3000)?;
            }
            Target::current(pid)
        };
        let [task] = self.tool_calls;
        match task {
            Task::FindControl { label } => return current()?.find_control(&label).map(|s| vec![s]),
            Task::BrowserNavigation { action } => {
                check_stop()?;
                crate::menu::navigate(
                    pid.ok_or("Use the menu app for browser navigation.")?,
                    &action,
                )?;
            }
            Task::PlayVisibleVideo { position } => {
                return current()?
                    .youtube(youtube::Mode::Number(position))
                    .map(|s| vec![s]);
            }
            Task::ArrangeWindow { layout } => {
                check_stop()?;
                crate::menu::arrange(pid.ok_or("Use the menu app for window layouts.")?, &layout)?;
            }
            Task::SearchYoutubeAndPlayRandom { query } => {
                return youtube::open_results(pid, &query).map(|s| vec![s]);
            }
            Task::FindYoutubeVideo { topic } => {
                return current()?
                    .youtube(youtube::Mode::Find(&topic))
                    .map(|s| vec![s]);
            }
            Task::PlayRandomVideo {} => {
                return current()?.youtube(youtube::Mode::Random).map(|s| vec![s]);
            }
            Task::Scroll { direction } => current()?.scroll(direction)?,
            Task::Mouse { gesture, x, y } => current()?.gesture(gesture, Point::new(x, y))?,
            Task::Drag { x, y, to_x, to_y } => {
                current()?.drag(Point::new(x, y), Point::new(to_x, to_y))?
            }
        }
        Ok(vec![])
    }
}

#[derive(Clone, Copy)]
#[repr(C)]
struct Point {
    x: f64,
    y: f64,
}
impl Point {
    fn new(x: i32, y: i32) -> Self {
        Self {
            x: x.into(),
            y: y.into(),
        }
    }
}

#[link(name = "CoreGraphics", kind = "framework")]
unsafe extern "C" {
    fn CGEventCreateMouseEvent(
        source: *const c_void,
        kind: u32,
        point: Point,
        button: u32,
    ) -> CFTypeRef;
    fn CGEventCreateScrollWheelEvent2(
        source: *const c_void,
        unit: u32,
        wheels: u32,
        y: i32,
        x: i32,
        z: i32,
    ) -> CFTypeRef;
    fn CGEventSetLocation(event: CFTypeRef, point: Point);
    fn CGEventSetIntegerValueField(event: CFTypeRef, field: u32, value: i64);
    fn CGEventPost(tap: u32, event: CFTypeRef);
    fn CGEventSourceKeyState(state: i32, key: u16) -> bool;
}

// The AppKit event handler must be able to interrupt a busy inference worker.
static STOP: AtomicBool = AtomicBool::new(false);

pub fn arm() {
    STOP.store(false, Ordering::Relaxed);
}

pub extern "C" fn stop() {
    STOP.store(true, Ordering::Relaxed);
}

pub(crate) fn check_stop() -> Result<(), String> {
    // SAFETY: Poll only the Escape virtual key (53) in combined session state.
    if STOP.load(Ordering::Relaxed) || unsafe { CGEventSourceKeyState(0, 53) } {
        Err("Cancelled with Escape.".into())
    } else {
        Ok(())
    }
}
pub(crate) fn pause(ms: u64) -> Result<(), String> {
    let until = Instant::now() + Duration::from_millis(ms);
    while Instant::now() < until {
        check_stop()?;
        thread::sleep(Duration::from_millis(15));
    }
    check_stop()
}

fn mouse(kind: u32, point: Point, right: bool, count: i64) -> Result<(), String> {
    // SAFETY: The event is owned until posting. Field 1 is kCGMouseEventClickState.
    unsafe {
        let raw = CGEventCreateMouseEvent(ptr::null(), kind, point, right.into());
        if raw.is_null() {
            return Err("Cannot create mouse event.".into());
        }
        let event = CFType::wrap_under_create_rule(raw);
        if count > 0 {
            CGEventSetIntegerValueField(raw, 1, count);
        }
        CGEventPost(0, event.as_CFTypeRef());
    }
    Ok(())
}

pub(super) fn visible_center(action: &Interaction, [x, y, w, h]: [i32; 4]) -> Result<bool, String> {
    let target = Target::current(Some(action.pid))?;
    if target.window != action.root {
        return Err("Target window changed during visual verification.".into());
    }
    target.owns_point(&action.handle, Point::new(x + w / 2, y + h / 2))
}

struct Target {
    pid: i32,
    window: Element,
    system: Element,
}
impl Target {
    fn current(expected: Option<i32>) -> Result<Self, String> {
        let app = application(None)?;
        let pid = app.pid()?;
        if expected.is_some_and(|id| pid != id) {
            return Err("Target application changed.".into());
        }
        let window = app.child("AXFocusedWindow").ok_or("No focused window.")?;
        // SAFETY: The create rule transfers ownership of the system element.
        let system = unsafe {
            let raw = AXUIElementCreateSystemWide();
            if raw.is_null() {
                return Err("Cannot inspect the screen.".into());
            }
            Element(CFType::wrap_under_create_rule(raw.cast()))
        };
        Ok(Self {
            pid,
            window,
            system,
        })
    }
    fn guard(&self) -> Result<(), String> {
        check_stop()?;
        let app = self
            .system
            .child("AXFocusedApplication")
            .ok_or("No active app.")?;
        if app.pid()? != self.pid || app.child("AXFocusedWindow").as_ref() != Some(&self.window) {
            return Err("Target window changed. Stopping.".into());
        }
        Ok(())
    }
    fn hit(&self, p: Point) -> Result<Element, String> {
        self.guard()?;
        let mut raw = ptr::null_mut();
        // SAFETY: Copy returns an owned AX element under the screen point.
        let hit = unsafe {
            if AXUIElementCopyElementAtPosition(self.system.raw(), p.x as f32, p.y as f32, &mut raw)
                != 0
                || raw.is_null()
            {
                return Err("No accessible element at target.".into());
            }
            Element(CFType::wrap_under_create_rule(raw.cast()))
        };
        if hit != self.window && hit.child("AXWindow").as_ref() != Some(&self.window) {
            return Err("Pointer target outside the active window.".into());
        }
        Ok(hit)
    }
    fn owns_point(&self, expected: &Element, point: Point) -> Result<bool, String> {
        let Ok(mut hit) = self.hit(point) else {
            self.guard()?;
            return Ok(false);
        };
        for _ in 0..8 {
            if hit == *expected {
                return Ok(true);
            }
            let Some(parent) = hit.child("AXParent") else {
                break;
            };
            hit = parent;
        }
        Ok(false)
    }

    fn find_control(&self, label: &str) -> Result<String, String> {
        let end = Instant::now() + Duration::from_secs(30);
        let control = Control::ClickElement {
            label: label.into(),
        };
        for attempt in 0..=8 {
            self.guard()?;
            let tree = inspect(Some(&self.pid.to_string()), false)?;
            self.guard()?;
            if tree.truncated {
                return Err("Incomplete window snapshot. Stopping search.".into());
            }
            let candidates = tree
                .elements
                .iter()
                .filter(|n| matches!(n.info.role.as_str(), "AXButton" | "AXLink"));
            for node in candidates {
                if locate([(node.id, &node.info)].into_iter(), &control).is_err() {
                    continue;
                }
                let Some([x, y, w, h]) = frame(&node.handle) else {
                    continue;
                };
                let point = Point {
                    x: x + w / 2.,
                    y: y + h / 2.,
                };
                if self.owns_point(&node.handle, point)? {
                    self.guard()?;
                    return Ok(format!(
                        "Found {} after {attempt} scrolls.",
                        node.info.label
                    ));
                }
            }
            if attempt == 8 || Instant::now() >= end {
                break;
            }
            self.scroll(Direction::Down)?;
            pause(500)?;
        }
        Err("No visible matching button or link within the search limit.".into())
    }

    fn scroll(&self, direction: Direction) -> Result<(), String> {
        let (p, h) = self.center()?;
        self.hit(p)?;
        self.wheel(direction, p, h)
    }
    fn center(&self) -> Result<(Point, f64), String> {
        let [x, y, w, h] = frame(&self.window).ok_or("Cannot locate window.")?;
        let p = Point {
            x: x + w * 0.55,
            y: y + h * 0.55,
        };
        Ok((p, h))
    }
    fn wheel(&self, direction: Direction, p: Point, h: f64) -> Result<(), String> {
        check_stop()?;
        let delta = (h * 0.6).clamp(100., 750.) as i32;
        let amount = if direction == Direction::Down {
            -delta
        } else {
            delta
        };
        // SAFETY: One vertical wheel, pixel units. Keep the event alive through post.
        unsafe {
            let raw = CGEventCreateScrollWheelEvent2(ptr::null(), 0, 1, amount, 0, 0);
            if raw.is_null() {
                return Err("Cannot create scroll event.".into());
            }
            let event = CFType::wrap_under_create_rule(raw);
            CGEventSetLocation(raw, p);
            CGEventPost(0, event.as_CFTypeRef());
        }
        Ok(())
    }
    fn gesture(&self, gesture: Gesture, p: Point) -> Result<(), String> {
        self.hit(p)?;
        mouse(5, p, false, 0)?;
        if matches!(gesture, Gesture::Move | Gesture::Hover) {
            return Ok(());
        }
        pause(80)?;
        let right = gesture == Gesture::RightClick;
        let clicks = if gesture == Gesture::DoubleClick {
            2
        } else {
            1
        };
        for count in 1..=clicks {
            self.hit(p)?;
            mouse(if right { 3 } else { 1 }, p, right, count)?;
            mouse(if right { 4 } else { 2 }, p, right, count)?;
            if count < clicks {
                pause(60)?;
            }
        }
        Ok(())
    }
    fn drag(&self, start: Point, end: Point) -> Result<(), String> {
        self.hit(end)?;
        self.hit(start)?;
        mouse(5, start, false, 0)?;
        mouse(1, start, false, 1)?;
        let mut current = start;
        let result = (|| {
            for step in 1..=20 {
                pause(15)?;
                let t = f64::from(step) / 20.;
                let p = Point {
                    x: start.x + (end.x - start.x) * t,
                    y: start.y + (end.y - start.y) * t,
                };
                self.hit(p)?;
                mouse(6, p, false, 0)?;
                current = p;
            }
            Ok(())
        })();
        // Always release, including cancellation or loss of focus.
        let release = mouse(2, current, false, 1);
        result.and(release)
    }
}

fn frame(element: &Element) -> Option<[f64; 4]> {
    let [x, y] = pair(&element.attribute("AXPosition")?, kAXValueTypeCGPoint)?;
    let [w, h] = pair(&element.attribute("AXSize")?, kAXValueTypeCGSize)?;
    ([x, y, w, h].iter().all(|v| v.is_finite()) && w > 0. && h > 0.).then_some([x, y, w, h])
}

pub fn manual(line: &str) -> Result<PointerPlan, String> {
    let fields: Vec<_> = line.split_whitespace().collect();
    let coordinate = |s: &str| {
        s.parse::<i32>()
            .map_err(|_| "Expected integer screen coordinates.")
    };
    let task = match fields.as_slice() {
        ["/mouse", "drag", x, y, tx, ty] => Task::Drag {
            x: coordinate(x)?,
            y: coordinate(y)?,
            to_x: coordinate(tx)?,
            to_y: coordinate(ty)?,
        },
        ["/mouse", name, x, y] => Task::Mouse {
            gesture: Gesture::deserialize(serde_json::Value::String(name.to_string()))
                .map_err(|_| "Unknown mouse gesture.")?,
            x: coordinate(x)?,
            y: coordinate(y)?,
        },
        _ => return Err("Use /mouse GESTURE X Y or /mouse drag X Y TO_X TO_Y.".into()),
    };
    let plan = PointerPlan { tool_calls: [task] };
    plan.validate()?;
    Ok(plan)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn strict_pointer_arguments() {
        assert!(manual("/mouse right_click 400 300").is_ok());
        assert!(manual("/mouse drag 10 20 300 400").is_ok());
        for bad in [
            "/mouse click 0",
            "/mouse hover 100001 10",
            "/mouse drag 1 2 3",
            "/mouse shell 10 20",
        ] {
            assert!(manual(bad).is_err());
        }
    }
}
