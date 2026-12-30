//! The apps' shortcuts, and on macOS the menus that list them.
//!
//! A menu item and its keys are the same thing to the app: a screen asks `pressed` for the
//! shortcuts it knows, and that is true whichever way it came.

use egui::{Context, Key, KeyboardShortcut, Modifiers};
use std::sync::Mutex;

/// Something every app does with the same keys.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Shortcut {
    /// ⌘,
    Settings,
    /// ⌘O: choose a folder to scan, or an app.
    Open,
    /// ⌘R: scan the same place again.
    Rescan,
    /// ⌘F: type in the search field.
    Find,
    /// ⌘[ and ⌘]
    Back,
    Forward,
    /// ⌘1, ⌘2, ⌘3: the hub's sections, counted from 0.
    Section(u8),
}

impl Shortcut {
    fn keys(self) -> KeyboardShortcut {
        let key = match self {
            Shortcut::Settings => Key::Comma,
            Shortcut::Open => Key::O,
            Shortcut::Rescan => Key::R,
            Shortcut::Find => Key::F,
            Shortcut::Back => Key::OpenBracket,
            Shortcut::Forward => Key::CloseBracket,
            Shortcut::Section(0) => Key::Num1,
            Shortcut::Section(1) => Key::Num2,
            Shortcut::Section(_) => Key::Num3,
        };
        KeyboardShortcut::new(Modifiers::COMMAND, key)
    }

    /// The menu it is listed in on macOS.
    #[cfg(target_os = "macos")]
    fn menu(self) -> Menu {
        match self {
            Shortcut::Settings => Menu::App,
            Shortcut::Open | Shortcut::Rescan => Menu::File,
            Shortcut::Find => Menu::Edit,
            Shortcut::Back | Shortcut::Forward | Shortcut::Section(_) => Menu::Go,
        }
    }
}

/// The menus that hold shortcuts, in the menu bar's order.
#[cfg(target_os = "macos")]
#[derive(Clone, Copy, PartialEq, Eq)]
enum Menu {
    /// The app's own menu, next to Quit.
    App,
    File,
    Edit,
    Go,
}

/// What was picked in the menu bar since the last frame.
static PICKED: Mutex<Vec<Shortcut>> = Mutex::new(Vec::new());

fn picked_key() -> egui::Id {
    egui::Id::unique("cleaning-kits-picked-in-menu")
}

/// Hands this frame what was picked in the menu bar; what no screen took last frame is
/// forgotten. Runs at the start of every pass (see `theme::install`).
pub(crate) fn begin_pass(ctx: &Context) {
    let picked = std::mem::take(&mut *PICKED.lock().unwrap_or_else(|e| e.into_inner()));
    ctx.data_mut(|d| d.insert_temp(picked_key(), picked));
}

/// Whether `shortcut` was pressed or picked in the menu bar this frame; it is then taken,
/// so it is done once. Never while a dialog is open: the dialog comes first.
pub fn pressed(ctx: &Context, shortcut: Shortcut) -> bool {
    if ctx.memory(|m| m.top_modal_layer()).is_some() {
        return false;
    }
    let picked = ctx.data_mut(|d| {
        let picked = d.get_temp_mut_or_default::<Vec<Shortcut>>(picked_key());
        let before = picked.len();
        picked.retain(|&other| other != shortcut);
        picked.len() < before
    });
    picked || ctx.input_mut(|i| i.consume_shortcut(&shortcut.keys()))
}

/// Presses `shortcut` for whoever asks later in this frame, as when the hub first has to
/// switch to the section that answers it.
pub fn press(ctx: &Context, shortcut: Shortcut) {
    ctx.data_mut(|d| {
        d.get_temp_mut_or_default::<Vec<Shortcut>>(picked_key())
            .push(shortcut);
    });
}

/// Lists `items` in the menu bar, each with what it is called there ("Scan Folder…").
/// Only macOS has one; elsewhere the keys work on their own.
pub fn install_menus(ctx: &Context, items: &[(Shortcut, &str)]) {
    #[cfg(target_os = "macos")]
    mac::install(ctx, items);
    #[cfg(not(target_os = "macos"))]
    let _ = (ctx, items);
}

#[cfg(target_os = "macos")]
mod mac {
    use super::{Menu, PICKED, Shortcut};
    use objc2::rc::Retained;
    use objc2::runtime::{NSObject, Sel};
    use objc2::{DefinedClass, MainThreadMarker, MainThreadOnly, define_class, msg_send, sel};
    use objc2_app_kit::{NSApplication, NSMenu, NSMenuItem};
    use objc2_foundation::NSString;
    use std::cell::OnceCell;

    struct Picker {
        ctx: egui::Context,
        items: Vec<Shortcut>,
    }

    define_class!(
        // SAFETY: NSObject has no rules for subclasses, and the class has no Drop.
        #[unsafe(super(NSObject))]
        #[thread_kind = MainThreadOnly]
        #[name = "DustpandaMenuTarget"]
        #[ivars = Picker]
        struct MenuTarget;

        impl MenuTarget {
            /// An item was picked, with the mouse or its keys: its tag says which.
            #[unsafe(method(pick:))]
            fn pick(&self, item: &NSMenuItem) {
                let picker = self.ivars();
                let picked = usize::try_from(item.tag())
                    .ok()
                    .and_then(|i| picker.items.get(i));
                if let Some(&shortcut) = picked {
                    PICKED
                        .lock()
                        .unwrap_or_else(|e| e.into_inner())
                        .push(shortcut);
                    picker.ctx.request_repaint();
                }
            }
        }
    );

    impl MenuTarget {
        fn new(mtm: MainThreadMarker, picker: Picker) -> Retained<Self> {
            let this = Self::alloc(mtm).set_ivars(picker);
            // SAFETY: NSObject's init takes nothing and returns the object.
            unsafe { msg_send![super(this), init] }
        }
    }

    thread_local! {
        /// Menu items don't keep their target alive, so it is kept here.
        static TARGET: OnceCell<Retained<MenuTarget>> = const { OnceCell::new() };
    }

    pub fn install(ctx: &egui::Context, items: &[(Shortcut, &str)]) {
        // Tests build the apps on other threads, where there is no menu bar.
        let Some(mtm) = MainThreadMarker::new() else {
            return;
        };
        let app = NSApplication::sharedApplication(mtm);
        let Some(bar) = app.mainMenu() else {
            return;
        };
        let picker = Picker {
            ctx: ctx.clone(),
            items: items.iter().map(|&(shortcut, _)| shortcut).collect(),
        };
        TARGET.with(|cell| {
            // Once per run: an app has one window.
            if cell.get().is_some() {
                return;
            }
            let target = cell.get_or_init(|| MenuTarget::new(mtm, picker));
            let listed = |menu: Menu| {
                items
                    .iter()
                    .enumerate()
                    .filter(move |(_, (shortcut, _))| shortcut.menu() == menu)
            };
            // The app's own menu is there already (About, Hide, Quit): Settings goes
            // under About.
            if let Some(own) = bar.itemAtIndex(0).and_then(|item| item.submenu()) {
                for (tag, &(shortcut, title)) in listed(Menu::App) {
                    let item = shortcut_item(mtm, target, tag, shortcut, title);
                    own.insertItem_atIndex(&NSMenuItem::separatorItem(mtm), 1);
                    own.insertItem_atIndex(&item, 2);
                }
            }
            for (menu, name) in [(Menu::File, "File"), (Menu::Edit, "Edit"), (Menu::Go, "Go")] {
                if listed(menu).next().is_none() {
                    continue;
                }
                let submenu = submenu(mtm, &bar, name);
                let mut last: Option<Shortcut> = None;
                for (tag, &(shortcut, title)) in listed(menu) {
                    // The hub's sections, then Back and Forward, set apart.
                    if matches!(last, Some(Shortcut::Section(_)))
                        && !matches!(shortcut, Shortcut::Section(_))
                    {
                        submenu.addItem(&NSMenuItem::separatorItem(mtm));
                    }
                    submenu.addItem(&shortcut_item(mtm, target, tag, shortcut, title));
                    last = Some(shortcut);
                }
            }
            // What every Mac window has; macOS lists the open windows under it.
            let window = submenu(mtm, &bar, "Window");
            for (title, action, key) in [
                ("Minimize", sel!(performMiniaturize:), "m"),
                ("Zoom", sel!(performZoom:), ""),
            ] {
                window.addItem(&item(mtm, title, action, key));
            }
            app.setWindowsMenu(Some(&window));
        });
    }

    fn submenu(mtm: MainThreadMarker, bar: &NSMenu, name: &str) -> Retained<NSMenu> {
        let name = NSString::from_str(name);
        let menu = NSMenu::initWithTitle(NSMenu::alloc(mtm), &name);
        let holder = NSMenuItem::new(mtm);
        holder.setSubmenu(Some(&menu));
        bar.addItem(&holder);
        menu
    }

    fn item(mtm: MainThreadMarker, title: &str, action: Sel, key: &str) -> Retained<NSMenuItem> {
        // SAFETY: each action takes the item that sent it, as menu actions do.
        unsafe {
            NSMenuItem::initWithTitle_action_keyEquivalent(
                NSMenuItem::alloc(mtm),
                &NSString::from_str(title),
                Some(action),
                &NSString::from_str(key),
            )
        }
    }

    /// An item that says it was picked to `target`, by its place in the list (`tag`).
    fn shortcut_item(
        mtm: MainThreadMarker,
        target: &MenuTarget,
        tag: usize,
        shortcut: Shortcut,
        title: &str,
    ) -> Retained<NSMenuItem> {
        // Every shortcut is ⌘ and one key, which is what a menu item assumes.
        let key = shortcut.keys().logical_key.symbol_or_name().to_lowercase();
        let item = item(mtm, title, sel!(pick:), &key);
        item.setTag(tag as isize);
        // SAFETY: the target has `pick:` and is kept for as long as the app runs.
        unsafe { item.setTarget(Some(target)) };
        item
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_shortcut_picked_in_the_menu_is_done_once_and_forgotten_if_no_one_takes_it() {
        let ctx = Context::default();
        let pick = || PICKED.lock().unwrap().push(Shortcut::Rescan);
        pick();
        begin_pass(&ctx);
        assert!(!pressed(&ctx, Shortcut::Open));
        assert!(pressed(&ctx, Shortcut::Rescan));
        assert!(!pressed(&ctx, Shortcut::Rescan), "it was done twice");
        pick();
        begin_pass(&ctx);
        begin_pass(&ctx);
        assert!(!pressed(&ctx, Shortcut::Rescan), "it waited for later");
    }
}
