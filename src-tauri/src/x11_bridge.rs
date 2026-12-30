//! Linux: connects Chromium's window with the GTK window around it.
//!
//! Chromium is an X11 child of a GTK window, but the desktop only talks to the outer one:
//!
//! - *Keyboard*: the focus goes to GTK, which has no use for it. This hands it on, so that typing,
//!   copying and pasting work.
//! - *Drops*: file managers and browsers offer what is dragged to the outer window, where GTK
//!   turns everything down: no picture for a token, no map, no module file. This hands the
//!   messages of the XDND protocol to the inner window under the name of the outer one, and its
//!   answers back. The data itself takes the usual way from the source to Chromium.
//!
//! - *Moving and resizing* a window without a frame: GTK would need to have seen the mouse button
//!   go down, which Chromium did instead.
//!
//! - *Round corners* of a window without a frame, which the desktop would have rounded.
//!
//! It also tells the desktop which program the windows belong to, for the icon in the task bar and
//! for pinning it there.
//!
//! See <https://www.freedesktop.org/wiki/Specifications/XDND/> and
//! <https://tronche.com/gui/x/icccm/sec-4.html#s-4.1.7>.

use std::cell::RefCell;
use std::collections::HashMap;
use std::ffi::{CStr, c_int, c_long, c_uchar, c_uint, c_ulong};
use std::ptr;
use std::time::Duration;

use gdk4_x11::gdk::prelude::*;
use gdk4_x11::{X11Display, gdk, glib};
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use tauri::WebviewWindow;
use x11_dl::xfixes::Xlib as Xfixes;
use x11_dl::xlib::{self, Xlib};

struct Bridge {
    xlib: Xlib,
    display: X11Display,
    atoms: Atoms,
    /// By outer window: the drag that is over it.
    windows: HashMap<c_ulong, Drag>,
    /// Missing on systems without the library, where corners stay square.
    xfixes: Option<Xfixes>,
    corners: HashMap<c_ulong, Corners>,
}

/// How round the corners of a window are, in pixels, and the size they were last cut for.
#[derive(Clone, Copy)]
struct Corners {
    radius: c_int,
    done: Option<(c_int, c_int, c_int)>,
}

#[derive(Clone, Copy, Default)]
struct Drag {
    source: c_ulong,
    /// Chromium's window, or 0 if there is none.
    inner: c_ulong,
}

struct Atoms {
    protocols: xlib::Atom,
    take_focus: xlib::Atom,
    move_resize: xlib::Atom,
    desktop_file: xlib::Atom,
    state: xlib::Atom,
    /// States in which a window fills the screen.
    filling: [xlib::Atom; 3],
    utf8: xlib::Atom,
    aware: xlib::Atom,
    enter: xlib::Atom,
    position: xlib::Atom,
    status: xlib::Atom,
    leave: xlib::Atom,
    drop: xlib::Atom,
    finished: xlib::Atom,
    /// Properties the target reads from the source.
    source_properties: [xlib::Atom; 2],
}

thread_local! {
    static BRIDGE: RefCell<Option<Bridge>> = const { RefCell::new(None) };
}

/// Makes X11 connections opened from now on wait for the server after every request, or not.
///
/// The window around Chromium and Chromium's own one inside it are created over two connections.
/// tauri-runtime-cef only sends the first request without waiting for it, so now and then the
/// server got to the second one first. Then there was nothing to put Chromium's window into, and
/// the window stayed black for good. This is Xlib's own switch for debugging. The connections it
/// concerns are only used for a few requests per window, the graphics are not affected.
pub fn wait_for_server(wait: bool) {
    // SAFETY: Xlib documents this variable as an int that programs may set. The main thread is the
    // only one that opens connections.
    unsafe {
        let switch = libc::dlsym(libc::RTLD_DEFAULT, c"_Xdebug".as_ptr()).cast::<c_int>();
        if switch.is_null() {
            eprintln!("Windows may stay black: Xlib has no _Xdebug");
        } else {
            switch.write(wait.into());
        }
    }
}

/// The name of the menu entry, `ascandir-flc.desktop`, without its ending.
const APP_ID: &CStr = c"ascandir-flc";

/// GTK puts this name on every window (`WM_CLASS`), so it has to be set before GTK starts.
pub fn name_program() {
    glib::set_prgname(APP_ID.to_str().ok());
}

fn xid(window: &WebviewWindow) -> Option<c_ulong> {
    match window.window_handle().ok()?.as_raw() {
        RawWindowHandle::Xlib(handle) => Some(handle.window),
        RawWindowHandle::Xcb(handle) => Some(handle.window.get().into()),
        _ => None,
    }
}

/// Has to run on the main thread, like everything of GTK.
pub fn connect(window: &WebviewWindow) {
    let Some(outer) = xid(window) else {
        return;
    };
    BRIDGE.with_borrow_mut(|bridge| {
        if bridge.is_none() {
            *bridge = Bridge::start();
        }
        match bridge {
            Some(bridge) => {
                bridge.name_window(outer);
                bridge.windows.insert(outer, Drag::default());
            }
            None => eprintln!("Keyboard and drops may not work in this window: no X11 display"),
        }
    });
}

impl Bridge {
    fn start() -> Option<Self> {
        let xlib = Xlib::open().ok()?;
        let display = gdk::Display::default()?.downcast::<X11Display>().ok()?;
        // SAFETY: the display outlives this struct, and GDK hands out valid events.
        let atoms = unsafe {
            let x = display.xdisplay().cast::<xlib::Display>();
            let atom = |name: &CStr| (xlib.XInternAtom)(x, name.as_ptr(), xlib::False);
            display.connect_xevent(|_, event| {
                let event = &*event.cast::<xlib::XEvent>();
                // The new size, or being maximized.
                if matches!(
                    event.get_type(),
                    xlib::ConfigureNotify | xlib::PropertyNotify
                ) {
                    BRIDGE.with(|bridge| {
                        if let Ok(mut bridge) = bridge.try_borrow_mut()
                            && let Some(bridge) = bridge.as_mut()
                        {
                            bridge.round_corners(Some(event.any.window));
                        }
                    });
                }
                let handled = event.get_type() == xlib::ClientMessage
                    && BRIDGE.with(|bridge| {
                        bridge.try_borrow_mut().is_ok_and(|mut bridge| {
                            bridge
                                .as_mut()
                                .is_some_and(|bridge| bridge.pass_on(event.client_message))
                        })
                    });
                handled.into()
            });
            Atoms {
                protocols: atom(c"WM_PROTOCOLS"),
                take_focus: atom(c"WM_TAKE_FOCUS"),
                move_resize: atom(c"_NET_WM_MOVERESIZE"),
                desktop_file: atom(c"_KDE_NET_WM_DESKTOP_FILE"),
                state: atom(c"_NET_WM_STATE"),
                filling: [
                    atom(c"_NET_WM_STATE_MAXIMIZED_VERT"),
                    atom(c"_NET_WM_STATE_MAXIMIZED_HORZ"),
                    atom(c"_NET_WM_STATE_FULLSCREEN"),
                ],
                utf8: atom(c"UTF8_STRING"),
                aware: atom(c"XdndAware"),
                enter: atom(c"XdndEnter"),
                position: atom(c"XdndPosition"),
                status: atom(c"XdndStatus"),
                leave: atom(c"XdndLeave"),
                drop: atom(c"XdndDrop"),
                finished: atom(c"XdndFinished"),
                source_properties: [atom(c"XdndTypeList"), atom(c"XdndActionList")],
            }
        };
        // The focus also arrives in ways that are not announced, for example while the window is
        // still being built.
        glib::timeout_add_local(Duration::from_millis(200), || {
            BRIDGE.with(|bridge| {
                if let Ok(mut bridge) = bridge.try_borrow_mut()
                    && let Some(bridge) = bridge.as_mut()
                {
                    bridge.correct_focus();
                    bridge.round_corners(None);
                }
            });
            glib::ControlFlow::Continue
        });
        Some(Self {
            xlib,
            display,
            atoms,
            windows: HashMap::new(),
            xfixes: Xfixes::open().ok(),
            corners: HashMap::new(),
        })
    }

    /// Returns whether the message was meant for Chromium, so that GTK should not see it.
    fn pass_on(&mut self, mut message: xlib::XClientMessageEvent) -> bool {
        let outer = message.window;
        let Some(mut drag) = self.windows.get(&outer).copied() else {
            return false;
        };
        let (xlib, atoms) = (&self.xlib, &self.atoms);
        let kind = message.message_type;
        let sender = message.data.get_long(0) as c_ulong;

        if kind == atoms.protocols && sender == atoms.take_focus {
            let time = message.data.get_long(1) as xlib::Time;
            return self.focus_inner(outer, time);
        }

        // The source may vanish at any time, which must not end the app.
        self.display.error_trap_push();
        // SAFETY: the display is alive, and errors about windows that are gone are trapped.
        let handled = unsafe {
            let x = self.display.xdisplay().cast::<xlib::Display>();
            if kind == atoms.enter {
                drag = Drag {
                    source: sender,
                    inner: find_aware_child(xlib, x, outer, atoms.aware).unwrap_or(0),
                };
                if drag.inner != 0 {
                    for property in atoms.source_properties {
                        copy_property(xlib, x, sender, outer, property);
                    }
                }
                self.windows.insert(outer, drag);
            }

            let to_target = [atoms.enter, atoms.position, atoms.leave, atoms.drop];
            let to_source = [atoms.status, atoms.finished];
            let receiver = if drag.inner == 0 {
                None
            } else if to_target.contains(&kind) {
                Some(drag.inner)
            } else if to_source.contains(&kind) && sender == drag.inner {
                Some(drag.source)
            } else {
                None
            };
            if let Some(receiver) = receiver {
                message.window = receiver;
                message.data.set_long(0, outer as c_long);
                let mut event = xlib::XEvent {
                    client_message: message,
                };
                (xlib.XSendEvent)(x, receiver, xlib::False, xlib::NoEventMask, &mut event);
                (xlib.XFlush)(x);
            }
            receiver.is_some()
        };
        self.display.error_trap_pop_ignored();
        handled
    }
}

impl Bridge {
    /// KDE's own way to connect a window with its menu entry.
    fn name_window(&self, window: c_ulong) {
        let name = APP_ID.to_bytes();
        self.display.error_trap_push();
        // SAFETY: the display is alive, and errors about windows that are gone are trapped.
        unsafe {
            let x = self.display.xdisplay().cast::<xlib::Display>();
            (self.xlib.XChangeProperty)(
                x,
                window,
                self.atoms.desktop_file,
                self.atoms.utf8,
                8,
                xlib::PropModeReplace,
                name.as_ptr(),
                name.len() as c_int,
            );
            (self.xlib.XFlush)(x);
        }
        self.display.error_trap_pop_ignored();
    }

    /// Gives the keyboard to Chromium. Returns whether there was a window to give it to.
    fn focus_inner(&self, outer: c_ulong, time: xlib::Time) -> bool {
        self.display.error_trap_push();
        // SAFETY: the display is alive, and errors about windows that are gone are trapped.
        let inner = unsafe {
            let x = self.display.xdisplay().cast::<xlib::Display>();
            let inner = find_aware_child(&self.xlib, x, outer, self.atoms.aware);
            if let Some(inner) = inner {
                (self.xlib.XSetInputFocus)(x, inner, xlib::RevertToParent, time);
                (self.xlib.XFlush)(x);
            }
            inner
        };
        self.display.error_trap_pop_ignored();
        inner.is_some()
    }

    /// Hands the focus on if it is on one of the outer windows or on a helper window of GTK in it.
    fn correct_focus(&self) {
        self.display.error_trap_push();
        // SAFETY: as above.
        let outer = unsafe {
            let x = self.display.xdisplay().cast::<xlib::Display>();
            let (mut window, mut revert) = (0, 0);
            (self.xlib.XGetInputFocus)(x, &mut window, &mut revert);
            loop {
                if self.windows.contains_key(&window) {
                    break Some(window);
                }
                // Nothing, the root window, or already at Chromium.
                if window <= xlib::PointerRoot as c_ulong
                    || read_property(&self.xlib, x, window, self.atoms.aware).is_some()
                {
                    break None;
                }
                window = parent_of(&self.xlib, x, window);
            }
        };
        self.display.error_trap_pop_ignored();
        if let Some(outer) = outer {
            self.focus_inner(outer, xlib::CurrentTime);
        }
    }
}

/// Cuts off the corners of a window along a circle of this many pixels, from now on and in every
/// size. Has to run on the main thread.
pub fn round(window: &WebviewWindow, radius: c_int) {
    let Some(outer) = xid(window) else {
        return;
    };
    BRIDGE.with(|bridge| {
        if let Ok(mut bridge) = bridge.try_borrow_mut()
            && let Some(bridge) = bridge.as_mut()
        {
            let corners = Corners { radius, done: None };
            bridge.corners.insert(outer, corners);
            bridge.round_corners(Some(outer));
        }
    });
}

impl Bridge {
    /// Brings the outline of windows up to date, of all of them or just one. Does nothing as long
    /// as size and state are the same.
    fn round_corners(&mut self, only: Option<c_ulong>) {
        let Some(xfixes) = &self.xfixes else {
            return;
        };
        for (&window, corners) in &mut self.corners {
            if only.is_some_and(|only| only != window) {
                continue;
            }
            self.display.error_trap_push();
            // SAFETY: the display is alive, and errors about windows that are gone are trapped.
            unsafe {
                let x = self.display.xdisplay().cast::<xlib::Display>();
                if let Some((width, height)) = size_of(&self.xlib, x, window) {
                    let fills = read_property(&self.xlib, x, window, self.atoms.state).is_some_and(
                        |state| {
                            let filling = &self.atoms.filling;
                            state.values.iter().any(|value| filling.contains(value))
                        },
                    );
                    let radius = if fills { 0 } else { corners.radius };
                    let wanted = Some((width, height, radius));
                    if corners.done != wanted {
                        let mut rows = outline(width, height, radius);
                        // Without a region the window is a plain rectangle again.
                        let region = if rows.is_empty() {
                            0
                        } else {
                            let count = rows.len() as c_int;
                            (xfixes.XFixesCreateRegion)(x, rows.as_mut_ptr(), count)
                        };
                        const BOUNDING: c_int = 0;
                        (xfixes.XFixesSetWindowShapeRegion)(x, window, BOUNDING, 0, 0, region);
                        if region != 0 {
                            (xfixes.XFixesDestroyRegion)(x, region);
                        }
                        (self.xlib.XFlush)(x);
                        corners.done = wanted;
                    }
                }
            }
            self.display.error_trap_pop_ignored();
        }
    }
}

/// A rectangle with round corners, as one piece per row of pixels plus the middle. Empty if there
/// is nothing to cut off.
fn outline(width: c_int, height: c_int, radius: c_int) -> Vec<xlib::XRectangle> {
    let radius = radius.min(width / 2).min(height / 2);
    if radius <= 0 {
        return Vec::new();
    }
    let row = |y: c_int, inset: c_int, height: c_int| xlib::XRectangle {
        x: inset as i16,
        y: y as i16,
        width: (width - 2 * inset) as u16,
        height: height as u16,
    };
    let mut rows = vec![row(radius, 0, height - 2 * radius)];
    for y in 0..radius {
        // Measured at the middle of the row.
        let above = f64::from(radius - y) - 0.5;
        let r = f64::from(radius);
        let inset = (r - (r * r - above * above).sqrt()).round() as c_int;
        rows.push(row(y, inset, 1));
        rows.push(row(height - 1 - y, inset, 1));
    }
    rows
}

/// What the mouse does with a window, numbered like in `_NET_WM_MOVERESIZE`.
const MOVE: c_long = 8;

/// Position and size of a window on the screen, and the mouse.
#[derive(Clone, Copy, PartialEq)]
struct Place {
    x: c_int,
    y: c_int,
    width: c_int,
    height: c_int,
}

#[derive(Clone, Copy)]
struct Pointer {
    x: c_int,
    y: c_int,
    pressed: bool,
}

/// Moves (8) or resizes (0 to 7, clockwise from the top left) a window along with the mouse until
/// the button is released. Has to run on the main thread.
pub fn move_or_resize(window: &WebviewWindow, direction: c_long) {
    let Some(outer) = xid(window) else {
        return;
    };
    let Some((start, from)) = with_bridge(|bridge| unsafe {
        let (start, from) = bridge.look_at(outer)?;
        bridge.ask_window_manager(outer, direction, from);
        Some((start, from))
    }) else {
        return;
    };

    // Window managers that need the mouse for themselves don't get it from Chromium while the
    // button is down. If nothing happens although the mouse moves, this does it by hand.
    let mut by_hand = false;
    let mut waited = 0;
    glib::timeout_add_local(Duration::from_millis(10), move || {
        let going_on = with_bridge(|bridge| unsafe {
            let (place, pointer) = bridge.look_at(outer)?;
            if !pointer.pressed || (!by_hand && place != start) {
                return None;
            }
            let (dx, dy) = (pointer.x - from.x, pointer.y - from.y);
            if dx != 0 || dy != 0 {
                waited += 1;
            }
            by_hand |= waited > 10;
            if by_hand {
                bridge.place(outer, moved(start, direction, dx, dy));
            }
            Some(())
        });
        match going_on {
            Some(()) => glib::ControlFlow::Continue,
            None => glib::ControlFlow::Break,
        }
    });
}

fn moved(mut place: Place, direction: c_long, dx: c_int, dy: c_int) -> Place {
    if direction == MOVE {
        place.x += dx;
        place.y += dy;
        return place;
    }
    let (left, right) = ([0, 6, 7], [2, 3, 4]);
    let (top, bottom) = ([0, 1, 2], [4, 5, 6]);
    if left.contains(&direction) {
        let dx = dx.min(place.width - MIN_SIZE.0);
        place.x += dx;
        place.width -= dx;
    } else if right.contains(&direction) {
        place.width = (place.width + dx).max(MIN_SIZE.0);
    }
    if top.contains(&direction) {
        let dy = dy.min(place.height - MIN_SIZE.1);
        place.y += dy;
        place.height -= dy;
    } else if bottom.contains(&direction) {
        place.height = (place.height + dy).max(MIN_SIZE.1);
    }
    place
}

/// Below this the FLC window is of no use. Its real minimum is enforced by the window manager.
const MIN_SIZE: (c_int, c_int) = (400, 300);

/// Runs `action` with the bridge, trapping errors about windows that are gone.
fn with_bridge<R>(action: impl FnOnce(&Bridge) -> Option<R>) -> Option<R> {
    BRIDGE.with(|bridge| {
        let bridge = bridge.try_borrow().ok()?;
        let bridge = bridge.as_ref()?;
        bridge.display.error_trap_push();
        let result = action(bridge);
        bridge.display.error_trap_pop_ignored();
        result
    })
}

impl Bridge {
    unsafe fn look_at(&self, window: c_ulong) -> Option<(Place, Pointer)> {
        unsafe {
            let x = self.display.xdisplay().cast::<xlib::Display>();
            let (mut root, mut child, mut mask) = (0, 0, 0);
            let (mut root_x, mut root_y, mut own_x, mut own_y) = (0, 0, 0, 0);
            let found = (self.xlib.XQueryPointer)(
                x,
                window,
                &mut root,
                &mut child,
                &mut root_x,
                &mut root_y,
                &mut own_x,
                &mut own_y,
                &mut mask,
            );
            let (width, height) = size_of(&self.xlib, x, window)?;
            (found != 0).then_some((
                Place {
                    x: root_x - own_x,
                    y: root_y - own_y,
                    width,
                    height,
                },
                Pointer {
                    x: root_x,
                    y: root_y,
                    pressed: mask & xlib::Button1Mask != 0,
                },
            ))
        }
    }

    unsafe fn ask_window_manager(&self, window: c_ulong, direction: c_long, from: Pointer) {
        const LEFT_BUTTON: c_long = 1;
        const APPLICATION: c_long = 1;
        unsafe {
            let x = self.display.xdisplay().cast::<xlib::Display>();
            let mut data = xlib::ClientMessageData::new();
            let values = [
                from.x.into(),
                from.y.into(),
                direction,
                LEFT_BUTTON,
                APPLICATION,
            ];
            for (index, value) in values.into_iter().enumerate() {
                data.set_long(index, value);
            }
            let mut event = xlib::XEvent {
                client_message: xlib::XClientMessageEvent {
                    type_: xlib::ClientMessage,
                    serial: 0,
                    send_event: xlib::True,
                    display: x,
                    window,
                    message_type: self.atoms.move_resize,
                    format: 32,
                    data,
                },
            };
            let mask = xlib::SubstructureRedirectMask | xlib::SubstructureNotifyMask;
            let root = (self.xlib.XDefaultRootWindow)(x);
            (self.xlib.XSendEvent)(x, root, xlib::False, mask, &mut event);
            (self.xlib.XFlush)(x);
        }
    }

    unsafe fn place(&self, window: c_ulong, place: Place) {
        unsafe {
            let x = self.display.xdisplay().cast::<xlib::Display>();
            (self.xlib.XMoveResizeWindow)(
                x,
                window,
                place.x,
                place.y,
                place.width as c_uint,
                place.height as c_uint,
            );
            (self.xlib.XFlush)(x);
        }
    }
}

unsafe fn size_of(xlib: &Xlib, x: *mut xlib::Display, window: c_ulong) -> Option<(c_int, c_int)> {
    let (mut root, mut left, mut top) = (0, 0, 0);
    let (mut width, mut height, mut border, mut depth) = (0, 0, 0, 0);
    let known = unsafe {
        (xlib.XGetGeometry)(
            x,
            window,
            &mut root,
            &mut left,
            &mut top,
            &mut width,
            &mut height,
            &mut border,
            &mut depth,
        )
    };
    (known != 0).then_some((width as c_int, height as c_int))
}

/// The window around `window`, or 0.
unsafe fn parent_of(xlib: &Xlib, x: *mut xlib::Display, window: c_ulong) -> c_ulong {
    let (mut root, mut parent, mut children, mut count) = (0, 0, ptr::null_mut(), 0 as c_uint);
    unsafe {
        (xlib.XQueryTree)(x, window, &mut root, &mut parent, &mut children, &mut count);
        if !children.is_null() {
            (xlib.XFree)(children.cast());
        }
    }
    parent
}

/// The first window inside `parent` that accepts drags.
unsafe fn find_aware_child(
    xlib: &Xlib,
    x: *mut xlib::Display,
    parent: c_ulong,
    aware: xlib::Atom,
) -> Option<c_ulong> {
    let (mut root, mut above, mut children, mut count) = (0, 0, ptr::null_mut(), 0 as c_uint);
    unsafe {
        let found = (xlib.XQueryTree)(x, parent, &mut root, &mut above, &mut children, &mut count);
        if found == 0 || children.is_null() {
            return None;
        }
        let windows = std::slice::from_raw_parts(children, count as usize).to_vec();
        (xlib.XFree)(children.cast());
        // The topmost window is the last one.
        windows.into_iter().rev().find_map(|window| {
            if read_property(xlib, x, window, aware).is_some() {
                Some(window)
            } else {
                find_aware_child(xlib, x, window, aware)
            }
        })
    }
}

struct Property {
    kind: xlib::Atom,
    values: Vec<c_ulong>,
}

/// Reads a property made of 32-bit values.
unsafe fn read_property(
    xlib: &Xlib,
    x: *mut xlib::Display,
    window: c_ulong,
    name: xlib::Atom,
) -> Option<Property> {
    let (mut kind, mut format, mut count, mut rest) = (0, 0 as c_int, 0, 0);
    let mut data: *mut c_uchar = ptr::null_mut();
    unsafe {
        let status = (xlib.XGetWindowProperty)(
            x,
            window,
            name,
            0,
            1024,
            xlib::False,
            xlib::AnyPropertyType as c_ulong,
            &mut kind,
            &mut format,
            &mut count,
            &mut rest,
            &mut data,
        );
        if status != xlib::Success as c_int || data.is_null() {
            return None;
        }
        // Xlib stores 32-bit values as `long`, whatever size that has.
        let property = (kind != 0 && format == 32).then(|| Property {
            kind,
            values: std::slice::from_raw_parts(data.cast::<c_ulong>(), count as usize).to_vec(),
        });
        (xlib.XFree)(data.cast());
        property
    }
}

unsafe fn copy_property(
    xlib: &Xlib,
    x: *mut xlib::Display,
    from: c_ulong,
    to: c_ulong,
    name: xlib::Atom,
) {
    unsafe {
        match read_property(xlib, x, from, name) {
            Some(Property { kind, values }) => {
                (xlib.XChangeProperty)(
                    x,
                    to,
                    name,
                    kind,
                    32,
                    xlib::PropModeReplace,
                    values.as_ptr().cast(),
                    values.len() as c_int,
                );
            }
            None => {
                (xlib.XDeleteProperty)(x, to, name);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn outline_covers_all_but_the_corners() {
        let rows = outline(100, 60, 14);
        assert_eq!(
            rows.iter().map(|r| i32::from(r.height as i16)).sum::<i32>(),
            60
        );
        let area: i32 = rows
            .iter()
            .map(|r| i32::from(r.width) * i32::from(r.height))
            .sum();
        // Four corners of r² minus a circle.
        assert!((100 * 60 - area - 168).abs() < 8, "{area}");
        assert!(outline(100, 60, 0).is_empty());
    }
}
