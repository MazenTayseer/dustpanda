//! The folder panel of the welcome screens: the disks and the home folder as a tree,
//! opened as the person browses (each folder is read only when it is opened), with Scan
//! for the chosen folder and Choose a Folder… under it.

use egui::{self, Align2, Rect, Sense, Ui, Vec2, pos2, vec2};
use kit::theme;
use kit::widgets::icons::{self, Icon};
use kit::widgets::{self, Kind};
use std::path::{Path, PathBuf};

const ROW_HEIGHT: f32 = 28.0;

/// A place at the top of the tree.
pub struct Root {
    pub icon: Icon,
    pub name: String,
    pub path: PathBuf,
}

/// What the person asked for in the folder panel.
#[derive(Clone, Debug, PartialEq)]
pub enum Pick {
    Scan(PathBuf),
    ChooseFolder,
}

/// One folder in the tree: its children are read the first time it is opened.
struct Node {
    path: PathBuf,
    open: bool,
    children: Option<Vec<Node>>,
}

impl Node {
    fn new(path: PathBuf) -> Self {
        Node {
            path,
            open: false,
            children: None,
        }
    }

    fn open(&mut self) {
        self.open = true;
        if self.children.is_none() {
            self.children = Some(subfolders(&self.path).into_iter().map(Node::new).collect());
        }
    }
}

/// The folders inside `path`, by name, leaving out hidden ones, packages (apps and
/// libraries show as files in Finder) and anything that can't be read.
fn subfolders(path: &Path) -> Vec<PathBuf> {
    let Ok(entries) = std::fs::read_dir(path) else {
        return Vec::new();
    };
    let mut folders: Vec<PathBuf> = entries
        .filter_map(Result::ok)
        .filter(|e| e.file_type().is_ok_and(|t| t.is_dir()))
        .map(|e| e.path())
        .filter(|p| {
            let name = p
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default();
            !name.starts_with('.') && !name.ends_with(".app") && !name.ends_with(".bundle")
        })
        .collect();
    folders.sort_by_key(|p| p.file_name().map(|n| n.to_string_lossy().to_lowercase()));
    folders
}

/// The tree's state between frames.
#[derive(Default)]
pub struct Browser {
    roots: Vec<(Root, Node)>,
    selected: Option<PathBuf>,
}

impl Browser {
    /// Sets the places at the top of the tree, keeping what is open when they stay the
    /// same. The first time, `open` is opened and chosen (the home folder).
    pub fn set_roots(&mut self, roots: Vec<Root>, open: Option<&Path>) {
        let same = roots.len() == self.roots.len()
            && roots
                .iter()
                .zip(&self.roots)
                .all(|(a, (b, _))| a.path == b.path);
        if same {
            return;
        }
        let first = self.roots.is_empty();
        self.roots = roots
            .into_iter()
            .map(|root| {
                let mut node = Node::new(root.path.clone());
                if first && Some(root.path.as_path()) == open {
                    node.open();
                }
                (root, node)
            })
            .collect();
        if first {
            self.selected = open.map(Path::to_path_buf);
        }
    }

    pub fn selected(&self) -> Option<&Path> {
        self.selected.as_deref()
    }
}

/// The folder panel: "Folders", the tree, and the two buttons at the bottom.
pub fn folders(ui: &mut Ui, browser: &mut Browser) -> Option<Pick> {
    let p = theme::palette(ui.ctx());
    let mut pick = None;
    egui::Panel::bottom("browser-buttons")
        .frame(egui::Frame::new().inner_margin(egui::Margin {
            left: 12,
            right: 12,
            top: 10,
            bottom: 10,
        }))
        .show_separator_line(false)
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 8.0;
                let chosen = browser.selected.clone();
                let scan = widgets::button_sized(ui, "Scan", Kind::Normal, chosen.is_some(), 34.0);
                if let Some(path) = chosen.filter(|_| scan.clicked()) {
                    pick = Some(Pick::Scan(path));
                }
                if let Some(path) = &browser.selected {
                    scan.on_hover_text(format!("Scan {}", path.display()));
                }
                if widgets::button_sized(ui, "Choose a Folder…", Kind::Normal, true, 34.0).clicked()
                {
                    pick = Some(Pick::ChooseFolder);
                }
            });
        });

    let (title, _) = ui.allocate_exact_size(vec2(ui.available_width(), 34.0), Sense::hover());
    ui.painter().text(
        pos2(title.left() + 14.0, title.center().y + 2.0),
        Align2::LEFT_CENTER,
        "Folders",
        theme::text::label(),
        p.text_muted,
    );
    egui::ScrollArea::vertical()
        .id_salt("browser")
        .auto_shrink(false)
        .show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            let Browser { roots, selected } = browser;
            for (root, node) in roots.iter_mut() {
                if let Some(p) = row(ui, node, 0, Some(root), selected) {
                    pick = Some(p);
                }
            }
        });
    pick
}

/// One folder's row, then its children when it is open. Returns a pick when the row
/// was double-clicked (scan it).
fn row(
    ui: &mut Ui,
    node: &mut Node,
    depth: usize,
    root: Option<&Root>,
    selected: &mut Option<PathBuf>,
) -> Option<Pick> {
    let p = theme::palette(ui.ctx());
    let (outer, response) =
        ui.allocate_exact_size(vec2(ui.available_width(), ROW_HEIGHT), Sense::click());
    let rect = outer.shrink2(vec2(8.0, 0.0));
    let is_selected = selected.as_deref() == Some(node.path.as_path());
    let painter = ui.painter_at(outer);
    if is_selected {
        painter.rect_filled(rect, p.r_control.min(6), p.selection);
    } else if response.hovered() {
        painter.rect_filled(rect, p.r_control.min(6), p.hover);
    }
    let mid = rect.center().y;
    let x = rect.left() + 2.0 + depth as f32 * 15.0;
    let chevron = Rect::from_center_size(pos2(x + 8.0, mid), Vec2::splat(16.0));
    let toggle = ui.interact(
        chevron,
        ui.scope_id().with(("open", &node.path)),
        Sense::click(),
    );
    let has_children = node.children.as_ref().is_none_or(|c| !c.is_empty());
    if has_children {
        icons::paint(
            &painter,
            chevron.shrink(3.0),
            if node.open {
                Icon::ChevronOpen
            } else {
                Icon::Chevron
            },
            if toggle.hovered() {
                p.text
            } else {
                p.text_muted
            },
        );
    }
    let icon = root.map_or(Icon::Folder, |r| r.icon);
    icons::paint(
        &painter,
        Rect::from_center_size(pos2(x + 28.0, mid), Vec2::splat(14.0)),
        icon,
        p.text,
    );
    let name = root.map_or_else(
        || {
            node.path
                .file_name()
                .map_or_else(String::new, |n| n.to_string_lossy().into_owned())
        },
        |r| r.name.clone(),
    );
    let font = if is_selected {
        theme::semibold(13.5)
    } else {
        theme::medium(13.5)
    };
    let galley = widgets::text_line(&painter, name, font, p.text, rect.right() - x - 48.0);
    painter.galley(pos2(x + 44.0, mid - galley.size().y / 2.0), galley, p.text);

    let mut pick = None;
    if toggle.clicked() && has_children {
        if node.open {
            node.open = false;
        } else {
            node.open();
        }
    } else if response.double_clicked() {
        pick = Some(Pick::Scan(node.path.clone()));
    } else if response.clicked() {
        *selected = Some(node.path.clone());
        if !node.open {
            node.open();
        }
    }
    if node.open
        && let Some(children) = &mut node.children
    {
        for child in children {
            if let Some(p) = row(ui, child, depth + 1, None, selected) {
                pick = Some(p);
            }
        }
    }
    pick
}
