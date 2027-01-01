//! The X11 desktop: the dictation panel's window, the talk key watched everywhere, and pasting
//! into whatever has the keyboard. All in Rust, so the program stays one static file.
use std::collections::VecDeque;
use std::fmt::Display;
use std::time::{Duration, Instant};

use x11rb::connection::Connection;
use x11rb::protocol::Event;
use x11rb::protocol::shape::{self, ConnectionExt as _};
use x11rb::protocol::xinput::{self, ConnectionExt as _};
use x11rb::protocol::xproto::{self, AtomEnum, ConnectionExt as _, EventMask, PropMode};
use x11rb::protocol::xtest::ConnectionExt as _;
use x11rb::rust_connection::RustConnection;
use x11rb::wrapper::ConnectionExt as _;
use x11rb::{CURRENT_TIME, NONE};

pub const RIGHT_CTRL: u32 = 0xffe4;
pub const ESCAPE: u32 = 0xff1b;
const LEFT_CTRL: u32 = 0xffe3;
const LEFT_SHIFT: u32 = 0xffe1;
const V: u32 = 0x76;
/// Shift, Ctrl, Alt, Meta, Super and AltGr: pressing one is not typing.
const MODIFIERS: [u32; 13] = [0xffe1, 0xffe2, 0xffe3, 0xffe4, 0xffe7, 0xffe8, 0xffe9, 0xffea, 0xffeb, 0xffec, 0xffed, 0xffee, 0xfe03];

/// Pasting waits until nobody has asked about the clipboard for this long, and never longer than
/// the second figure.
const QUIET: Duration = Duration::from_millis(60);
const LONGEST: Duration = Duration::from_millis(300);

/// Programs where Ctrl+V is not paste.
const TERMINALS: [&str; 11] = ["terminal", "konsole", "xterm", "tilix", "alacritty", "kitty", "terminator", "wezterm", "urxvt", "ptyxis", "ghostty"];

fn say<E: Display>(e: E) -> String {
    format!("the display: {e}")
}

pub struct Desktop {
    conn: RustConnection,
    root: u32,
    window: u32,
    gc: u32,
    clipboard: u32,
    targets: u32,
    texts: [u32; 3],
    active: u32,
    workarea: u32,
    /// What the clipboard gives out while this program owns it.
    copied: String,
    /// Keys that arrived while a paste was waiting, for `key` to hand out next.
    missed: VecDeque<(u8, bool)>,
    /// The window the last paste went into, and whether anything was typed or clicked since.
    pasted: u32,
    touched: bool,
    modifiers: Vec<u8>,
    /// The key that pastes, and how many of its own presses are still to be heard back.
    v: Option<u8>,
    own: u32,
}

impl Desktop {
    pub fn open() -> Result<Desktop, String> {
        let (conn, screen) = x11rb::connect(None).map_err(|_| "No X11 display. Wayland sessions are not supported yet.".to_string())?;
        let screen = conn.setup().roots[screen].clone();
        let root = screen.root;
        let visual = screen
            .allowed_depths
            .iter()
            .filter(|d| d.depth == 32)
            .flat_map(|d| &d.visuals)
            .find(|v| v.class == xproto::VisualClass::TRUE_COLOR)
            .ok_or("The display has no transparent windows")?
            .visual_id;
        let colors = conn.generate_id().map_err(say)?;
        conn.create_colormap(xproto::ColormapAlloc::NONE, colors, root, visual).map_err(say)?;
        let window = conn.generate_id().map_err(say)?;
        // override_redirect: the window manager leaves it alone, so it never takes the keyboard
        let look = xproto::CreateWindowAux::new().background_pixel(0).border_pixel(0).colormap(colors).override_redirect(1);
        conn.create_window(32, window, root, 0, 0, 1, 1, 0, xproto::WindowClass::INPUT_OUTPUT, visual, &look).map_err(say)?;
        conn.change_property8(PropMode::REPLACE, window, AtomEnum::WM_CLASS, AtomEnum::STRING, b"dictagram\0Dictagram\0").map_err(say)?;
        // nothing on the panel takes a click yet: they pass through to what is below
        conn.shape_rectangles(shape::SO::SET, shape::SK::INPUT, xproto::ClipOrdering::UNSORTED, window, 0, 0, &[]).map_err(say)?;
        let gc = conn.generate_id().map_err(say)?;
        conn.create_gc(gc, window, &xproto::CreateGCAux::new()).map_err(say)?;
        // raw key events reach us whichever program has the keyboard
        conn.xinput_xi_query_version(2, 2).map_err(say)?.reply().map_err(say)?;
        let mask = xinput::EventMask { deviceid: xinput::Device::ALL_MASTER.into(), mask: vec![xinput::XIEventMask::RAW_KEY_PRESS | xinput::XIEventMask::RAW_KEY_RELEASE | xinput::XIEventMask::RAW_BUTTON_PRESS] };
        conn.xinput_xi_select_events(root, &[mask]).map_err(say)?.check().map_err(say)?;
        let atom = |name: &str| -> Result<u32, String> { Ok(conn.intern_atom(false, name.as_bytes()).map_err(say)?.reply().map_err(say)?.atom) };
        let (clipboard, targets) = (atom("CLIPBOARD")?, atom("TARGETS")?);
        let texts = [atom("UTF8_STRING")?, atom("text/plain;charset=utf-8")?, atom("TEXT")?];
        let (active, workarea) = (atom("_NET_ACTIVE_WINDOW")?, atom("_NET_WORKAREA")?);
        conn.flush().map_err(say)?;
        let mut desk = Desktop { conn, root, window, gc, clipboard, targets, texts, active, workarea, copied: String::new(), missed: VecDeque::new(), pasted: 0, touched: true, modifiers: Vec::new(), v: None, own: 0 };
        desk.modifiers = MODIFIERS.iter().filter_map(|&k| desk.keycode(k)).collect();
        desk.v = desk.keycode(V);
        Ok(desk)
    }

    /// The key that types `keysym` on this keyboard.
    pub fn keycode(&self, keysym: u32) -> Option<u8> {
        let setup = self.conn.setup();
        let (first, last) = (setup.min_keycode, setup.max_keycode);
        let map = self.conn.get_keyboard_mapping(first, last - first + 1).ok()?.reply().ok()?;
        let at = map.keysyms.chunks(map.keysyms_per_keycode.into()).position(|of| of.contains(&keysym))?;
        Some(first + at as u8)
    }

    fn property(&self, window: u32, name: u32) -> Option<xproto::GetPropertyReply> {
        self.conn.get_property(false, window, name, AtomEnum::ANY, 0, 1 << 16).ok()?.reply().ok()
    }

    /// The desktop's text size, as a factor of the normal one.
    pub fn scale(&self) -> f32 {
        let set = self.property(self.root, AtomEnum::RESOURCE_MANAGER.into()).map(|p| String::from_utf8_lossy(&p.value).into_owned());
        let dpi = set.as_deref().and_then(|all| all.lines().find_map(|l| l.strip_prefix("Xft.dpi:"))).and_then(|v| v.trim().parse::<f32>().ok());
        dpi.map_or(1.0, |d| (d / 96.0).clamp(1.0, 4.0))
    }

    /// The screen without its bars: left, top, width, height.
    pub fn work_area(&self) -> (i32, i32, i32, i32) {
        let given = self.property(self.root, self.workarea).and_then(|p| {
            let mut v = p.value32()?.map(|n| n as i32);
            Some((v.next()?, v.next()?, v.next()?, v.next()?))
        });
        given.unwrap_or_else(|| {
            let screen = &self.conn.setup().roots[0];
            (0, 0, screen.width_in_pixels.into(), screen.height_in_pixels.into())
        })
    }

    /// Shows premultiplied RGBA pixels with their top left corner at (x, y), above everything.
    pub fn show(&mut self, rgba: &[u8], width: u32, height: u32, x: i32, y: i32) -> Result<(), String> {
        let place = xproto::ConfigureWindowAux::new().x(x).y(y).width(width).height(height).stack_mode(xproto::StackMode::ABOVE);
        self.conn.configure_window(self.window, &place).map_err(say)?;
        self.conn.map_window(self.window).map_err(say)?;
        let mut bgra = rgba.to_vec();
        bgra.as_chunks_mut::<4>().0.iter_mut().for_each(|p| p.swap(0, 2));
        // in strips, each well within what one request may carry
        const ROWS: u32 = 64;
        for (i, strip) in bgra.chunks((width * 4 * ROWS) as usize).enumerate() {
            let (rows, top) = ((strip.len() / (width as usize * 4)) as u16, (i as u32 * ROWS) as i16);
            self.conn.put_image(xproto::ImageFormat::Z_PIXMAP, self.window, self.gc, width as u16, rows, 0, top, 0, 32, strip).map_err(say)?;
        }
        self.conn.flush().map_err(say)
    }

    pub fn hide(&mut self) {
        let _ = self.conn.unmap_window(self.window);
        let _ = self.conn.flush();
    }

    /// The window that has the keyboard.
    fn front_window(&self) -> Option<u32> {
        self.property(self.root, self.active).and_then(|p| p.value32()?.next())
    }

    /// True when the last paste went into the window in front and nothing was typed or clicked
    /// since.
    pub fn follows_on(&self) -> bool {
        !self.touched && self.front_window() == Some(self.pasted)
    }

    /// The class of the window that has the keyboard, in lower case.
    fn front(&self) -> String {
        let class = self.front_window().and_then(|w| self.property(w, AtomEnum::WM_CLASS.into()));
        class.map_or_else(String::new, |p| String::from_utf8_lossy(&p.value).to_lowercase())
    }

    /// Puts `text` on the clipboard and presses the paste keys of the program in front.
    pub fn paste(&mut self, text: &str) -> Result<(), String> {
        self.copied = text.into();
        self.conn.set_selection_owner(self.window, self.clipboard, CURRENT_TIME).map_err(say)?;
        self.settle()?;
        let front = self.front();
        let shift = TERMINALS.iter().any(|t| front.contains(t));
        let mut keys = vec![LEFT_CTRL];
        keys.extend(shift.then_some(LEFT_SHIFT));
        keys.push(V);
        let codes: Vec<u8> = keys.iter().filter_map(|&k| self.keycode(k)).collect();
        if codes.len() != keys.len() {
            return Err("This keyboard lacks the paste keys".into());
        }
        let presses = codes.iter().map(|&c| (xproto::KEY_PRESS_EVENT, c));
        let releases = codes.iter().rev().map(|&c| (xproto::KEY_RELEASE_EVENT, c));
        for (kind, code) in presses.chain(releases) {
            self.conn.xtest_fake_input(kind, code, CURRENT_TIME, NONE, 0, 0, 0).map_err(say)?;
        }
        self.conn.flush().map_err(say)?;
        self.own += 1;
        self.pasted = self.front_window().unwrap_or(0);
        self.touched = false;
        Ok(())
    }

    /// Takes in one event: answers a clipboard request, notes typing and clicking, which end a
    /// run of pastes, and gives back a key.
    fn heard(&mut self, event: Event) -> Option<(u8, bool)> {
        match event {
            Event::XinputRawKeyPress(k) => {
                let code = k.detail as u8;
                if Some(code) == self.v && self.own > 0 {
                    self.own -= 1;
                } else if !self.modifiers.contains(&code) {
                    self.touched = true;
                }
                return Some((code, true));
            }
            Event::XinputRawKeyRelease(k) => return Some((k.detail as u8, false)),
            // buttons 4 to 7 are the wheel, which only scrolls
            Event::XinputRawButtonPress(b) if !(4..=7).contains(&b.detail) => self.touched = true,
            Event::SelectionRequest(asked) => {
                let _ = self.give(&asked);
            }
            _ => {}
        }
        None
    }

    /// Answers whoever asks about new clipboard text until they go quiet. A terminal takes a
    /// paste only once it has heard that the clipboard holds text, so the keys must wait for that.
    fn settle(&mut self) -> Result<(), String> {
        self.conn.flush().map_err(say)?;
        let began = Instant::now();
        let mut asked_at = began;
        while began.elapsed() < LONGEST && asked_at.elapsed() < QUIET {
            let Some(event) = self.conn.poll_for_event().map_err(say)? else {
                std::thread::sleep(Duration::from_millis(2));
                continue;
            };
            if matches!(event, Event::SelectionRequest(_)) {
                asked_at = Instant::now();
            }
            if let Some(key) = self.heard(event) {
                self.missed.push_back(key);
            }
        }
        Ok(())
    }

    /// Answers a program asking for the clipboard.
    fn give(&self, asked: &xproto::SelectionRequestEvent) -> Result<(), String> {
        let mut property = if asked.property == NONE { asked.target } else { asked.property };
        if asked.target == self.targets {
            let mut offered = vec![self.targets, AtomEnum::STRING.into()];
            offered.extend(self.texts);
            self.conn.change_property32(PropMode::REPLACE, asked.requestor, property, AtomEnum::ATOM, &offered).map_err(say)?;
        } else if self.texts.contains(&asked.target) || asked.target == u32::from(AtomEnum::STRING) {
            self.conn.change_property8(PropMode::REPLACE, asked.requestor, property, asked.target, self.copied.as_bytes()).map_err(say)?;
        } else {
            property = NONE;
        }
        let answer = xproto::SelectionNotifyEvent { response_type: xproto::SELECTION_NOTIFY_EVENT, sequence: 0, time: asked.time, requestor: asked.requestor, selection: asked.selection, target: asked.target, property };
        self.conn.send_event(false, asked.requestor, EventMask::NO_EVENT, answer).map_err(say)?;
        self.conn.flush().map_err(say)
    }

    /// Handles what has arrived, clipboard requests included, up to the next key: its code and
    /// whether it went down. None when nothing is waiting; an error once the display is gone.
    pub fn key(&mut self) -> Result<Option<(u8, bool)>, String> {
        if let Some(key) = self.missed.pop_front() {
            return Ok(Some(key));
        }
        while let Some(event) = self.conn.poll_for_event().map_err(say)? {
            if let Some(key) = self.heard(event) {
                return Ok(Some(key));
            }
        }
        Ok(None)
    }
}
