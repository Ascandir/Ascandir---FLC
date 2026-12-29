//! Linux: passes everything dragged onto a window on to the Chromium window inside it.
//!
//! Chromium is an X11 child of a GTK window. File managers and browsers only look at the outer
//! window, and GTK turns everything down there, so nothing could be dropped on Foundry: no
//! picture for a token, no map, no module file. This hands the messages of the XDND protocol to
//! the inner window under the name of the outer one, and its answers back. The data itself takes
//! the usual way from the source to Chromium.
//!
//! See <https://www.freedesktop.org/wiki/Specifications/XDND/>.

use std::cell::RefCell;
use std::collections::HashMap;
use std::ffi::{CStr, c_int, c_long, c_uchar, c_uint, c_ulong};
use std::ptr;

use gdk4_x11::gdk::prelude::*;
use gdk4_x11::{X11Display, gdk};
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use tauri::WebviewWindow;
use x11_dl::xlib::{self, Xlib};

struct Relay {
    xlib: Xlib,
    display: X11Display,
    atoms: Atoms,
    /// By outer window: the drag that is over it.
    windows: HashMap<c_ulong, Drag>,
}

#[derive(Clone, Copy, Default)]
struct Drag {
    source: c_ulong,
    /// Chromium's window, or 0 if there is none.
    inner: c_ulong,
}

struct Atoms {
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
    static RELAY: RefCell<Option<Relay>> = const { RefCell::new(None) };
}

/// Has to run on the main thread, like everything of GTK.
pub fn connect(window: &WebviewWindow) {
    let Ok(handle) = window.window_handle() else {
        return;
    };
    let outer = match handle.as_raw() {
        RawWindowHandle::Xlib(handle) => handle.window,
        RawWindowHandle::Xcb(handle) => handle.window.get().into(),
        _ => return,
    };
    RELAY.with_borrow_mut(|relay| {
        if relay.is_none() {
            *relay = Relay::start();
        }
        match relay {
            Some(relay) => {
                relay.windows.insert(outer, Drag::default());
            }
            None => eprintln!("Files can't be dropped on this window: no X11 display"),
        }
    });
}

impl Relay {
    fn start() -> Option<Self> {
        let xlib = Xlib::open().ok()?;
        let display = gdk::Display::default()?.downcast::<X11Display>().ok()?;
        // SAFETY: the display outlives this struct, and GDK hands out valid events.
        let atoms = unsafe {
            let x = display.xdisplay().cast::<xlib::Display>();
            let atom = |name: &CStr| (xlib.XInternAtom)(x, name.as_ptr(), xlib::False);
            display.connect_xevent(|_, event| {
                let event = &*event.cast::<xlib::XEvent>();
                let handled = event.get_type() == xlib::ClientMessage
                    && RELAY.with(|relay| {
                        relay.try_borrow_mut().is_ok_and(|mut relay| {
                            relay
                                .as_mut()
                                .is_some_and(|relay| relay.pass_on(event.client_message))
                        })
                    });
                handled.into()
            });
            Atoms {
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
        Some(Self {
            xlib,
            display,
            atoms,
            windows: HashMap::new(),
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
