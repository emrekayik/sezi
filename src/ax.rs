//! Native macOS accessibility. Never read AXValue or turn labels into commands.
pub mod pointer;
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

pub fn require_focus(pid: i32) -> Result<(), String> {
    if application(None)?.pid()? != pid {
        return Err("Foreground app changed.".into());
    }
    Ok(())
}

pub struct ControlWindow {
    pid: i32,
    root: Element,
}

impl ControlWindow {
    pub fn current(pid: i32) -> Result<Observation<Self>, String> {
        require_focus(pid)?;
        // A newly activated app can take a moment to create its first window.
        let Some(root) = application(Some(pid))?.child("AXFocusedWindow") else {
            return Ok(Observation::Waiting("No focused window appeared."));
        };
        Ok(Observation::Ready(Self { pid, root }))
    }

    pub fn observe(&self, control: &Control) -> Result<Observation<Interaction>, String> {
        require_focus(self.pid)?;
        let snapshot = inspect(Some(&self.pid.to_string()), false)?;
        if snapshot.elements[0].handle != self.root {
            return Err("Target window changed during lookup.".into());
        }
        snapshot.observe_control(control)
    }
}

pub enum Observation<T> {
    Ready(T),
    Waiting(&'static str),
}

pub fn active_bundle(bundle: &std::path::Path) -> Result<Observation<i32>, String> {
    use std::os::unix::ffi::OsStrExt;
    unsafe extern "C" {
        fn proc_pidpath(pid: i32, buf: *mut u8, size: u32) -> i32;
    }
    let pid = application(None)?.pid()?;
    let mut buf = [0u8; 4096];
    // SAFETY: proc_pidpath writes at most the supplied buffer capacity.
    let len = unsafe { proc_pidpath(pid, buf.as_mut_ptr(), buf.len() as u32) };
    if len <= 0
        || !std::path::Path::new(std::ffi::OsStr::from_bytes(&buf[..len as usize]))
            .starts_with(bundle)
    {
        return Ok(Observation::Waiting(
            "The requested application did not become active.",
        ));
    }
    Ok(Observation::Ready(pid))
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
        .or_else(|| {
            // Some apps attach the accessible label to a separate title element.
            if !matches!(
                role.as_str(),
                "AXTextField" | "AXComboBox" | "AXTextArea" | "AXButton"
            ) {
                return None;
            }
            let title = element.child("AXTitleUIElement")?;
            if title.string("AXRole")?.as_str() != "AXStaticText" {
                return None;
            }
            title
                .string("AXTitle")
                .or_else(|| title.string("AXDescription"))
        })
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
    #[serde(skip)]
    handle: Element,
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
        snapshot.elements.push(Node {
            id,
            parent,
            info,
            handle: element,
        });
    }
    if snapshot.elements.is_empty() {
        return Err("No readable Accessibility elements.".into());
    }
    Ok(snapshot)
}

#[derive(Serialize, Debug, PartialEq)]
#[serde(rename_all = "snake_case")]
enum Operation {
    Press,
    Focus,
    SetText(String),
}

fn parse_operation(command: &str) -> Result<(usize, Operation), String> {
    let (verb, args) = command.split_once(' ').ok_or("Expected an element ID.")?;
    let (id, text) = match args.trim().split_once(' ') {
        Some((id, text)) => (id, Some(text)),
        None => (args.trim(), None),
    };
    let id = id
        .parse::<usize>()
        .ok()
        .filter(|id| (1..=LIMIT).contains(id))
        .ok_or("Invalid element ID.")?;
    let op = match (verb, text) {
        ("/press", None) => Operation::Press,
        ("/focus", None) => Operation::Focus,
        ("/set", Some(value))
            if !value.trim().is_empty()
                && value.len() <= 2048
                && !value.chars().any(char::is_control) =>
        {
            Operation::SetText(value.to_owned())
        }
        _ => {
            return Err(
                "Use /press ID, /focus ID or /set ID single-line text (up to 2048 bytes).".into(),
            );
        }
    };
    Ok((id, op))
}

impl Element {
    fn settable(&self, key: &str) -> bool {
        let key = CFString::new(key);
        let mut value = 0;
        // SAFETY: Live CF objects and a writable Boolean output.
        unsafe {
            AXUIElementIsAttributeSettable(self.raw(), key.as_concrete_TypeRef(), &mut value) == 0
                && value != 0
        }
    }

    fn pressable(&self) -> bool {
        let mut out = ptr::null();
        // SAFETY: AX returns an owned array of action names on success.
        unsafe {
            if AXUIElementCopyActionNames(self.raw(), &mut out) != 0 || out.is_null() {
                return false;
            }
            let actions = CFArray::<CFType>::wrap_under_create_rule(out);
            actions
                .iter()
                .any(|v| v.downcast::<CFString>().is_some_and(|s| s == "AXPress"))
        }
    }

    fn apply(&self, operation: &Operation) -> Result<(), String> {
        // SAFETY: The retained handle and all CF arguments live until each call returns.
        let code = unsafe {
            match operation {
                Operation::Press => AXUIElementPerformAction(
                    self.raw(),
                    CFString::new("AXPress").as_concrete_TypeRef(),
                ),
                Operation::Focus => AXUIElementSetAttributeValue(
                    self.raw(),
                    CFString::new("AXFocused").as_concrete_TypeRef(),
                    CFBoolean::true_value().as_CFTypeRef(),
                ),
                Operation::SetText(text) => AXUIElementSetAttributeValue(
                    self.raw(),
                    CFString::new("AXValue").as_concrete_TypeRef(),
                    CFString::new(text).as_CFTypeRef(),
                ),
            }
        };
        if code == 0 {
            Ok(())
        } else {
            Err(format!(
                "Accessibility action failed ({}). Refresh the snapshot.",
                error_string(code)
            ))
        }
    }
}

fn validate_target(old: &Info, new: &Info, op: &Operation) -> Result<(), String> {
    if old.role != new.role
        || old.label != new.label
        || new.enabled == Some(false)
        || old.enabled != new.enabled
    {
        return Err("Element changed or disabled. Inspect again.".into());
    }
    if matches!(op, Operation::SetText(_))
        && !matches!(
            new.role.as_str(),
            "AXTextField" | "AXTextArea" | "AXComboBox"
        )
    {
        return Err("Only editable text controls accept /set.".into());
    }
    Ok(())
}

#[derive(Serialize)]
pub struct Interaction {
    application: String,
    pid: i32,
    scope: &'static str,
    id: usize,
    root_label: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    mirage_verified_bounds: Option<[i32; 4]>,
    target: Info,
    operation: Operation,
    #[serde(skip)]
    root: Element,
    #[serde(skip)]
    handle: Element,
}

impl Snapshot {
    pub fn prepare(&self, command: &str) -> Result<Interaction, String> {
        let (id, operation) = parse_operation(command)?;
        self.prepare_operation(id, operation)
    }

    fn prepare_operation(&self, id: usize, operation: Operation) -> Result<Interaction, String> {
        let node = self
            .elements
            .get(id - 1)
            .ok_or("No such ID in the current snapshot.")?;
        let action = Interaction {
            application: self.application.clone(),
            pid: self.pid,
            scope: self.scope,
            id,
            mirage_verified_bounds: None,
            root_label: self.elements[0].info.label.clone(),
            target: node.info.clone(),
            operation,
            root: self.elements[0].handle.clone(),
            handle: node.handle.clone(),
        };
        action.check()?;
        Ok(action)
    }
}

// On 64-bit macOS both CGPoint and CGSize are two consecutive CGFloats.
fn pair(value: &CFType, kind: AXValueType) -> Option<[f64; 2]> {
    let mut out = [0f64; 2];
    // SAFETY: Check the CF type and embedded tag before copying the matching
    // two-double structure. No other AXValue layout is accepted.
    unsafe {
        if !matches!(kind, 1 | 2) || value.type_of() != AXValueGetTypeID() {
            return None;
        }
        let raw = value.as_CFTypeRef() as AXValueRef;
        if AXValueGetType(raw) != kind || !AXValueGetValue(raw, kind, out.as_mut_ptr().cast()) {
            return None;
        }
    }
    Some(out)
}

fn bounds(origin: [f64; 2], size: [f64; 2]) -> Option<[i32; 4]> {
    let [x, y] = origin;
    let [w, h] = size;
    if ![x, y, w, h].iter().all(|n| n.is_finite())
        || x.abs() > 100000.
        || y.abs() > 100000.
        || !(4.0..=2048.).contains(&w)
        || !(4.0..=1024.).contains(&h)
    {
        return None;
    }
    Some([
        x.floor() as i32,
        y.floor() as i32,
        (x + w).ceil() as i32 - x.floor() as i32,
        (y + h).ceil() as i32 - y.floor() as i32,
    ])
}

fn confirms_label(result: &serde_json::Value, label: &str) -> bool {
    let expected = normalized(label);
    !expected.is_empty()
        && result["mirage"]["text"].as_array().is_some_and(|items| {
            items.iter().any(|entry| {
                entry["string"]
                    .as_str()
                    .is_some_and(|s| normalized(s) == expected)
            })
        })
}

impl Element {
    fn bounds(&self) -> Option<[i32; 4]> {
        bounds(
            pair(&self.attribute("AXPosition")?, kAXValueTypeCGPoint)?,
            pair(&self.attribute("AXSize")?, kAXValueTypeCGSize)?,
        )
    }
}

impl Interaction {
    fn check(&self) -> Result<(), String> {
        if self.mirage_verified_bounds.is_some()
            && self.handle.bounds() != self.mirage_verified_bounds
        {
            return Err("Control moved. Inspect again.".into());
        }
        let app = application(Some(self.pid))?;
        let key = if self.scope == "menu" {
            "AXMenuBar"
        } else {
            "AXFocusedWindow"
        };
        if self.handle.pid()? != self.pid
            || app.child(key).as_ref() != Some(&self.root)
            || app.string("AXTitle").as_ref() != Some(&self.application)
            || info(&self.root).is_none_or(|root| root.label != self.root_label)
        {
            return Err("Application or window changed. Inspect again.".into());
        }
        let current =
            info(&self.handle).ok_or("Element unavailable or protected. Inspect again.")?;
        validate_target(&self.target, &current, &self.operation)?;
        let supported = match self.operation {
            Operation::Press => self.handle.pressable(),
            Operation::Focus => self.handle.settable("AXFocused"),
            Operation::SetText(_) => self.handle.settable("AXValue"),
        };
        if !supported {
            return Err("This element does not support that operation.".into());
        }
        Ok(())
    }
    pub fn verify(&mut self, engine: &mut crate::needle::Engine) -> Result<(), String> {
        match self.visual_observation(engine, false)? {
            Observation::Ready(()) => Ok(()),
            Observation::Waiting(message) => Err(message.into()),
        }
    }

    pub fn visual_observation(
        &mut self,
        engine: &mut crate::needle::Engine,
        workflow: bool,
    ) -> Result<Observation<()>, String> {
        self.check()?;
        let rect = self
            .handle
            .bounds()
            .ok_or("Control bounds unavailable or too large for visual verification.")?;
        if self.mirage_verified_bounds.is_some_and(|old| old != rect) {
            return Err("Control moved. Inspect again.".into());
        }
        if workflow && !pointer::visible_center(self, rect)? {
            return Ok(Observation::Waiting(
                "The target is covered or outside the visible window.",
            ));
        }
        let observation = engine.control_image(rect)?;
        self.check()?;
        if self.handle.bounds() != Some(rect) {
            return Err("Control moved during visual verification.".into());
        }
        if !confirms_label(&observation, &self.target.label) {
            return Ok(Observation::Waiting(
                "Mirage could not confirm the label. Make the control visible and retry.",
            ));
        }
        if workflow && !pointer::visible_center(self, rect)? {
            return Err("Target became obscured during verification.".into());
        }
        self.mirage_verified_bounds = Some(rect);
        Ok(Observation::Ready(()))
    }
    pub fn execute(mut self, engine: &mut crate::needle::Engine) -> Result<(), String> {
        if self.mirage_verified_bounds.is_some() {
            self.verify(engine)?;
        }
        self.dispatch(|| Ok(()))
    }

    pub fn dispatch(&self, guard: impl FnOnce() -> Result<(), String>) -> Result<(), String> {
        self.check()?;
        guard()?;
        if let Some(bounds) = self.handle.bounds() {
            crate::menu::highlight(bounds);
        }
        self.handle.apply(&self.operation)
    }

    pub fn focus_result(&self) -> Result<Observation<()>, String> {
        if matches!(self.operation, Operation::Focus) {
            require_focus(self.pid)?;
            self.check()?;
            if self.handle.flag("AXFocused") != Some(true) {
                return Ok(Observation::Waiting(
                    "Could not confirm field focus. The action was not repeated.",
                ));
            }
        }
        Ok(Observation::Ready(()))
    }
}

use crate::needle::Control;

fn normalized(s: &str) -> String {
    s.split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_lowercase()
}

#[derive(Debug, PartialEq)]
enum Lookup {
    Missing,
    Disabled,
    Invalid(&'static str),
}
impl Lookup {
    fn message(self) -> &'static str {
        match self {
            Self::Missing => "No matching control. Check the exact label.",
            Self::Disabled => "The requested control is disabled.",
            Self::Invalid(message) => message,
        }
    }
}

fn locate<'a>(
    nodes: impl Iterator<Item = (usize, &'a Info)>,
    control: &Control,
) -> Result<usize, Lookup> {
    let (label, roles): (_, &[&str]) = match control {
        Control::ClickElement { label } => (
            label,
            &[
                "AXButton",
                "AXMenuItem",
                "AXMenuBarItem",
                "AXLink",
                "AXCheckBox",
                "AXRadioButton",
                "AXPopUpButton",
            ],
        ),
        Control::FocusField { label } | Control::SetFieldValue { label, .. } => {
            (label, &["AXTextField", "AXTextArea", "AXComboBox"])
        }
    };
    let label = normalized(label);
    if label.is_empty() {
        return Err(Lookup::Invalid("Missing control label."));
    }
    let mut matches = nodes.filter(|(_, node)| {
        if !roles.contains(&node.role.as_str()) {
            return false;
        }
        let candidate = normalized(&node.label);
        if candidate.is_empty() {
            return false;
        }
        let suffix = match node.role.as_str() {
            "AXButton" | "AXRadioButton" | "AXPopUpButton" => "button",
            "AXMenuBarItem" => "menu",
            "AXMenuItem" => "menu item",
            "AXLink" => "link",
            "AXCheckBox" => "checkbox",
            _ => "field",
        };
        candidate == label || label.strip_suffix(&format!(" {suffix}")) == Some(candidate.as_str())
    });
    let (id, node) = matches.next().ok_or(Lookup::Missing)?;
    if matches.next().is_some() {
        return Err(Lookup::Invalid(
            "Multiple controls match. Choose a unique target.",
        ));
    }
    if node.enabled == Some(false) {
        return Err(Lookup::Disabled);
    }
    Ok(id)
}

impl Snapshot {
    pub fn resolve(&self, control: Control) -> Result<Interaction, String> {
        match self.observe_control(&control)? {
            Observation::Ready(action) => Ok(action),
            Observation::Waiting(reason) => Err(reason.into()),
        }
    }

    pub fn observe_control(&self, control: &Control) -> Result<Observation<Interaction>, String> {
        if self.truncated {
            return Err("Incomplete snapshot. Inspect and choose an ID manually.".into());
        }
        let id = match locate(self.elements.iter().map(|n| (n.id, &n.info)), control) {
            Ok(id) => id,
            Err(error @ Lookup::Invalid(_)) => return Err(error.message().into()),
            Err(error) => return Ok(Observation::Waiting(error.message())),
        };
        let operation = match control {
            Control::ClickElement { .. } => Operation::Press,
            Control::FocusField { .. } => Operation::Focus,
            Control::SetFieldValue { value, .. } => {
                if value.trim().is_empty()
                    || value.len() > 2048
                    || value.chars().any(char::is_control)
                {
                    return Err("Expected single-line text up to 2048 bytes.".into());
                }
                Operation::SetText(value.clone())
            }
        };
        self.prepare_operation(id, operation)
            .map(Observation::Ready)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn operations_require_exact_ids_and_arguments() {
        assert_eq!(
            parse_operation("/set 5 Hello world").unwrap(),
            (5, Operation::SetText("Hello world".into()))
        );
        assert_eq!(parse_operation("/press 1").unwrap(), (1, Operation::Press));
        assert_eq!(parse_operation("/focus 3").unwrap(), (3, Operation::Focus));
        for invalid in [
            "/press 0",
            "/press 301",
            "/focus 1 x",
            "/set 2",
            "/set 2 a\nb",
            "/press",
            "/quit 1",
        ] {
            assert!(parse_operation(invalid).is_err());
        }
    }
    #[test]
    fn refuse_changed_disabled_and_non_text_controls() {
        let button = Info {
            role: "AXButton".into(),
            label: "Save".into(),
            enabled: Some(true),
            focused: None,
        };
        let mut changed = button.clone();
        changed.label = "Delete".into();
        assert!(validate_target(&button, &changed, &Operation::Press).is_err());
        changed = button.clone();
        changed.enabled = Some(false);
        assert!(validate_target(&button, &changed, &Operation::Press).is_err());
        assert!(validate_target(&button, &button, &Operation::SetText("hello".into())).is_err());
        assert!(validate_target(&button, &button, &Operation::Press).is_ok());
    }

    #[test]
    fn resolve_only_unique_enabled_labels() {
        let save = Info {
            role: "AXButton".into(),
            label: "Save".into(),
            enabled: Some(true),
            focused: None,
        };
        let mut other = save.clone();
        other.label = "Save As".into();
        let click = Control::ClickElement {
            label: " SAVE button ".into(),
        };
        assert_eq!(locate([(1, &other), (2, &save)].into_iter(), &click), Ok(2));
        assert_eq!(
            locate([(1, &other)].into_iter(), &click),
            Err(Lookup::Missing)
        );
        assert!(matches!(
            locate([(1, &save), (2, &save)].into_iter(), &click),
            Err(Lookup::Invalid(_))
        ));
        let mut disabled = save.clone();
        disabled.enabled = Some(false);
        assert_eq!(
            locate([(1, &disabled)].into_iter(), &click),
            Err(Lookup::Disabled)
        );
        assert!(
            locate(
                [(1, &save)].into_iter(),
                &Control::FocusField {
                    label: "Save".into()
                }
            )
            .is_err()
        );
    }
    #[test]
    #[ignore = "requires ./setup-needle.sh --vision"]
    fn real_needle_and_mirage_target_named_controls() {
        use crate::needle::{Engine, Intent};
        let _exclusive = crate::needle::MODEL_TEST.lock().unwrap();
        let mut engine = Engine::load().unwrap();
        for (query, role, label) in [
            ("Click the Save button", "AXButton", "Save"),
            ("Focus the Search field", "AXTextField", "Search"),
            ("Fill the Name field with Alice", "AXTextField", "Name"),
            ("Click the File menu", "AXMenuBarItem", "File"),
        ] {
            let Intent::Control(control) = engine.plan(query).unwrap() else {
                panic!("Expected a control")
            };
            let node = Info {
                role: role.into(),
                label: label.into(),
                enabled: Some(true),
                focused: None,
            };
            assert_eq!(
                locate([(3, &node)].into_iter(), &control),
                Ok(3),
                "{control:?}"
            );
            if label == "Name" {
                assert!(matches!(control,Control::SetFieldValue{value,..} if value=="Alice"));
            }
        }
        let Intent::Control(click) = engine.plan("Click the Open Safari button").unwrap() else {
            panic!("Expected button request")
        };
        let button = Info {
            role: "AXButton".into(),
            label: "Open Safari".into(),
            enabled: Some(true),
            focused: None,
        };
        assert_eq!(locate([(1, &button)].into_iter(), &click), Ok(1));
        let observation = engine
            .image(std::path::Path::new("tests/fixtures/open-safari.png"))
            .unwrap();
        assert!(confirms_label(&observation, &button.label));
        assert!(!confirms_label(&observation, "Safari"));
        assert!(engine.infer("Do not click Save", true).is_err());
        assert!(matches!(engine.plan("Open Figma"), Ok(Intent::Desktop(_))));
    }

    #[test]
    fn native_ax_geometry_and_ocr_checks() {
        let origin = [-103.5f64, 30.0];
        // SAFETY: AXValueCreate copies this two-double CGPoint before returning.
        let point = unsafe {
            let raw = AXValueCreate(kAXValueTypeCGPoint, origin.as_ptr().cast());
            assert!(!raw.is_null());
            CFType::wrap_under_create_rule(raw.cast())
        };
        assert_eq!(pair(&point, kAXValueTypeCGPoint), Some(origin));
        assert_eq!(pair(&point, kAXValueTypeCGSize), None);
        assert_eq!(bounds(origin, [101.0, 30.0]), Some([-104, 30, 102, 30]));
        assert_eq!(bounds(origin, [0.0, 200.0]), None);
        assert_eq!(bounds([f64::NAN, 1.0], [100.0, 20.0]), None);
        let observation = serde_json::json!({"mirage":{"text":[{"string":"Save As"}]}});
        assert!(!confirms_label(&observation, "Save"));
        assert!(confirms_label(&observation, "save as"));
        assert!(!confirms_label(&serde_json::Value::Null, "Save"));
    }
}
