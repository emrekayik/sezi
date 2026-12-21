//! Native macOS accessibility. Never read AXValue or turn labels into commands.
use accessibility_sys::*;
use core_foundation::{
    array::CFArray,
    base::{CFType, TCFType},
    boolean::CFBoolean,
    string::CFString,
};
use serde::Serialize;
use std::{
    collections::VecDeque,
    ptr,
    time::{Duration, Instant},
};

const ACCESS: &str = "Enable Accessibility for the host terminal or Sezi in System Settings > Privacy & Security > Accessibility, then restart the host.";
const LIMIT: usize = 300;

pub fn status() -> serde_json::Value {
    // SAFETY: AXIsProcessTrusted has no arguments and never requests a prompt.
    let trusted = unsafe { AXIsProcessTrusted() };
    serde_json::json!({"trusted":trusted,"instructions":if trusted {None} else {Some(ACCESS)}})
}

#[derive(Clone, PartialEq)]
struct Element(CFType);
impl Element {
    fn raw(&self) -> AXUIElementRef {
        self.0.as_CFTypeRef() as AXUIElementRef
    }

    fn from_value(value: CFType) -> Option<Self> {
        // SAFETY: Only wrap actual AXUIElement instances.
        (value.type_of() == unsafe { AXUIElementGetTypeID() }).then_some(Self(value))
    }

    fn attribute(&self, key: &str) -> Option<CFType> {
        let mut out = ptr::null();
        let name = CFString::new(key);
        // SAFETY: The receiver and key are live. Copy returns an owned CF object.
        unsafe {
            if AXUIElementCopyAttributeValue(self.raw(), name.as_concrete_TypeRef(), &mut out) != 0
                || out.is_null()
            {
                return None;
            }
            Some(CFType::wrap_under_create_rule(out))
        }
    }
    fn child(&self, key: &str) -> Option<Self> {
        Self::from_value(self.attribute(key)?)
    }
    fn string(&self, key: &str) -> Option<String> {
        Some(self.attribute(key)?.downcast::<CFString>()?.to_string())
    }
    fn flag(&self, key: &str) -> Option<bool> {
        Some(self.attribute(key)?.downcast::<CFBoolean>()?.into())
    }
    fn pid(&self) -> Result<i32, String> {
        let mut pid = 0;
        // SAFETY: Valid element and writable PID.
        let code = unsafe { AXUIElementGetPid(self.raw(), &mut pid) };
        if code != 0 || pid <= 0 {
            return Err(format!("Cannot identify application ({code})."));
        }
        Ok(pid)
    }
    fn children(&self, limit: usize) -> Vec<Self> {
        let key = CFString::new("AXChildren");
        let mut array = ptr::null();
        // SAFETY: Copy owns the array. Retain each child before dropping it.
        unsafe {
            if AXUIElementCopyAttributeValues(
                self.raw(),
                key.as_concrete_TypeRef(),
                0,
                limit as _,
                &mut array,
            ) != 0
                || array.is_null()
            {
                return vec![];
            }
            let children = CFArray::<CFType>::wrap_under_create_rule(array);
            children
                .iter()
                .filter_map(|v| Self::from_value((*v).clone()))
                .collect()
        }
    }
}

fn application(pid: Option<i32>) -> Result<Element, String> {
    // SAFETY: Create functions return owned objects. Check for NULL before wrapping.
    unsafe {
        if !AXIsProcessTrusted() {
            return Err(ACCESS.into());
        }
        let raw = match pid {
            Some(id) => AXUIElementCreateApplication(id),
            None => AXUIElementCreateSystemWide(),
        };
        if raw.is_null() {
            return Err("Cannot create Accessibility client.".into());
        }
        let root = Element(CFType::wrap_under_create_rule(raw.cast()));
        AXUIElementSetMessagingTimeout(root.raw(), 0.5);
        if pid.is_some() {
            Ok(root)
        } else {
            root.child("AXFocusedApplication")
                .ok_or_else(|| "No focused application.".into())
        }
    }
}

#[derive(Serialize, Clone, PartialEq)]
struct Info {
    role: String,
    label: String,
    enabled: Option<bool>,
    focused: Option<bool>,
}

fn info(element: &Element) -> Option<Info> {
    let role = element.string("AXRole")?;
    if element.string("AXSubrole").as_deref() == Some("AXSecureTextField") {
        return None;
    }
    let label = ["AXTitle", "AXDescription", "AXPlaceholderValue"]
        .iter()
        .filter_map(|key| element.string(key))
        .find(|s| !s.trim().is_empty())
        .unwrap_or_default();
    Some(Info {
        role,
        label,
        enabled: element.flag("AXEnabled"),
        focused: element.flag("AXFocused"),
    })
}

#[derive(Serialize)]
struct Node {
    id: usize,
    parent: Option<usize>,
    #[serde(flatten)]
    info: Info,
}

#[derive(Serialize)]
pub struct Snapshot {
    pid: i32,
    application: String,
    scope: &'static str,
    truncated: bool,
    elements: Vec<Node>,
}

pub fn inspect(target: Option<&str>, menus: bool) -> Result<Snapshot, String> {
    let pid = target
        .map(|s| {
            s.parse::<i32>()
                .ok()
                .filter(|p| *p > 0)
                .ok_or("Expected a positive application PID.")
        })
        .transpose()?;
    let app = application(pid)?;
    let pid = app.pid()?;
    let application = app
        .string("AXTitle")
        .ok_or("Application is unavailable or unresponsive.")?;
    let (scope, key) = if menus {
        ("menu", "AXMenuBar")
    } else {
        ("window", "AXFocusedWindow")
    };
    let root = app
        .child(key)
        .ok_or_else(|| format!("No accessible {scope} for this application."))?;
    let mut snapshot = Snapshot {
        pid,
        application,
        scope,
        truncated: false,
        elements: Vec::new(),
    };
    let mut queue = VecDeque::from([(root, None)]);
    let deadline = Instant::now() + Duration::from_secs(4);
    while let Some((element, parent)) = queue.pop_front() {
        if Instant::now() >= deadline {
            snapshot.truncated = true;
            break;
        }
        let Some(info) = info(&element) else { continue };
        let id = snapshot.elements.len() + 1;
        let remaining = LIMIT - id - queue.len();
        let children = element.children(remaining + 1);
        snapshot.truncated |= children.len() > remaining;
        queue.extend(
            children
                .into_iter()
                .take(remaining)
                .map(|child| (child, Some(id))),
        );
        snapshot.elements.push(Node { id, parent, info });
    }
    if snapshot.elements.is_empty() {
        return Err("No readable Accessibility elements.".into());
    }
    Ok(snapshot)
}
