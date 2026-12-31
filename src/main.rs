// SPDX-License-Identifier: GPL-3.0-only
//! COSMIC panel applet: a trash can that shows whether it's empty or full.
//! Click to open the trash. Right-click to empty it or shred the files; both ask first.

mod mounts;
mod trash;

use cosmic::app::{Core, Task};
use cosmic::applet::{menu_button, padded_control};
use cosmic::iced::{self, Alignment, Length, widget::{column, row}, window};
use cosmic::surface::{self, action::{app_popup, destroy_popup}, surface_task};
use cosmic::widget::{button, icon, mouse_area, space, text};
use cosmic::{Element, theme};
use std::{process::Command, time::Duration};
use trash::Item;

struct Trash {
    core: Core,
    count: usize,
    popup: Option<window::Id>,
    page: Page,
}

enum Page {
    Menu,
    /// Exactly these items get removed, even if more arrive while the question is open
    Confirm { items: Vec<Item>, shred: bool, weak: bool },
    Working { shred: bool },
    Failed(Vec<String>),
}

#[derive(Debug, Clone)]
enum Msg {
    Tick,
    Counted(usize),
    Open,
    Menu,
    Ask { shred: bool },
    Listed { items: Vec<Item>, shred: bool, weak: bool },
    Confirmed,
    Removed(Vec<String>),
    Close,
    Closed(window::Id),
    Surface(surface::Action<Msg>),
}

/// Runs slow disk work off the drawing thread
fn background<T: Send + 'static>(work: impl FnOnce() -> T + Send + 'static, done: impl Fn(T) -> Msg + Send + 'static) -> Task<Msg> {
    Task::perform(
        async { tokio::task::spawn_blocking(work).await.expect("disk task") },
        move |t| cosmic::Action::App(done(t)),
    )
}

fn check() -> Task<Msg> {
    background(|| trash::items().len(), Msg::Counted)
}

fn things(n: usize) -> String {
    if n == 1 { "1 item".into() } else { format!("{n} items") }
}

fn label(n: usize) -> String {
    if n == 0 { "Trash is empty".into() } else { format!("Trash: {}", things(n)) }
}

impl Trash {
    fn close(&mut self) -> Task<Msg> {
        self.popup.take().map_or_else(Task::none, |id| surface_task(destroy_popup(id)))
    }

    fn open_menu(&mut self) -> Task<Msg> {
        if !matches!(self.page, Page::Working { .. }) { self.page = Page::Menu }
        surface_task(app_popup::<Self>(
            |_| Default::default(),
            |app: &mut Self| {
                let id = window::Id::unique();
                app.popup = Some(id);
                app.core.applet.get_popup_settings(app.core.main_window_id().unwrap(), id, None, None, None)
            },
            None,
        ))
    }

    fn page(&self) -> Element<'_, Msg> {
        let gap = theme::active().cosmic().spacing.space_xs;
        let entry = |name: &'static str, title: &'static str, shred| {
            menu_button(row![icon::from_name(name).size(16).symbolic(true).icon(), text::body(title)].spacing(gap).align_y(Alignment::Center))
                .on_press_maybe((self.count > 0).then_some(Msg::Ask { shred }))
        };
        match &self.page {
            Page::Menu => column![
                padded_control(text::caption(label(self.count))),
                entry("user-trash-full-symbolic", "Empty trash…", false),
                entry("edit-delete-symbolic", "Shred files…", true),
            ].padding([8, 0]).into(),
            Page::Confirm { items, shred, weak } => {
                let n = things(items.len());
                let (title, mut words, yes) = if *shred {
                    (format!("Shred {n}?"), "The files are overwritten, then deleted. This can't be undone.".to_string(), "Shred")
                } else {
                    (format!("Permanently delete {n}?"), "This can't be undone.".to_string(), "Empty trash")
                };
                if *shred && *weak {
                    words.push_str("\n\nThis drive's format (such as ZFS) saves changes to a new place, so the old data may still be recoverable. Snapshots and synced copies aren't touched either.");
                }
                padded_control(column![
                    text::heading(title),
                    text::body(words),
                    row![
                        space::horizontal().width(Length::Fill),
                        button::standard("Cancel").on_press(Msg::Close),
                        button::destructive(yes).on_press(Msg::Confirmed),
                    ].spacing(gap),
                ].spacing(gap)).padding(16).into()
            }
            Page::Working { shred } => padded_control(text::body(if *shred { "Shredding…" } else { "Emptying the trash…" })).padding(16).into(),
            Page::Failed(errors) => {
                let mut list = errors.iter().take(5).cloned().collect::<Vec<_>>().join("\n");
                if errors.len() > 5 { list.push_str(&format!("\nand {} more", errors.len() - 5)) }
                padded_control(column![
                    text::heading(format!("Couldn't remove {}", things(errors.len()))),
                    text::body(list),
                    row![space::horizontal().width(Length::Fill), button::standard("Close").on_press(Msg::Close)],
                ].spacing(gap)).padding(16).into()
            }
        }
    }
}

impl cosmic::Application for Trash {
    type Message = Msg;
    type Executor = cosmic::SingleThreadExecutor;
    type Flags = ();
    const APP_ID: &'static str = "com.alvarogil.CosmicAppletTrashcan";

    fn init(core: Core, (): ()) -> (Self, Task<Msg>) {
        (Self { core, count: 0, popup: None, page: Page::Menu }, check())
    }

    fn core(&self) -> &Core { &self.core }
    fn core_mut(&mut self) -> &mut Core { &mut self.core }
    fn style(&self) -> Option<iced::theme::Style> { Some(cosmic::applet::style()) }
    fn on_close_requested(&self, id: window::Id) -> Option<Msg> { Some(Msg::Closed(id)) }

    fn subscription(&self) -> iced::Subscription<Msg> {
        iced::time::every(Duration::from_secs(3)).map(|_| Msg::Tick)
    }

    fn update(&mut self, msg: Msg) -> Task<Msg> {
        match msg {
            Msg::Tick => return check(),
            Msg::Counted(n) => self.count = n,
            Msg::Open => {
                match Command::new("cosmic-files").arg("--trash").spawn() {
                    Ok(mut child) => { std::thread::spawn(move || child.wait()); }
                    Err(e) => eprintln!("can't open the trash: {e}"),
                }
                return self.close();
            }
            Msg::Menu => return if self.popup.is_some() { self.close() } else { self.open_menu() },
            Msg::Ask { shred } => return background(
                || { let items = trash::items(); let weak = trash::shred_is_weak(&items); (items, weak) },
                move |(items, weak)| Msg::Listed { items, shred, weak },
            ),
            Msg::Listed { items, shred, weak } => if self.popup.is_some() && matches!(self.page, Page::Menu) {
                self.page = Page::Confirm { items, shred, weak };
            },
            Msg::Confirmed => if let Page::Confirm { items, shred, .. } = std::mem::replace(&mut self.page, Page::Menu) {
                self.page = Page::Working { shred };
                return background(move || trash::remove(&items, shred), Msg::Removed);
            },
            Msg::Removed(errors) => {
                errors.iter().for_each(|e| eprintln!("not removed: {e}"));
                if errors.is_empty() {
                    self.page = Page::Menu;
                    return Task::batch([self.close(), check()]);
                }
                self.page = Page::Failed(errors);
                return check();
            }
            Msg::Close => return self.close(),
            Msg::Closed(id) => if self.popup == Some(id) { self.popup = None },
            Msg::Surface(a) => return cosmic::task::message(cosmic::Action::Surface(a)),
        }
        Task::none()
    }

    fn view(&self) -> Element<'_, Msg> {
        let name = if self.count == 0 { "user-trash" } else { "user-trash-full" };
        let size = self.core.applet.suggested_size(false).0;
        let button = self.core.applet
            .icon_button_from_handle(icon::from_name(name).size(size).handle())
            .on_press_down(Msg::Open);
        let area = mouse_area(button).on_right_release(Msg::Menu);
        let tip = self.core.applet.applet_tooltip::<Msg>(area, label(self.count), self.popup.is_some(), Msg::Surface, None);
        self.core.applet.autosize_window(tip).into()
    }

    fn view_window(&self, id: window::Id) -> Element<'_, Msg> {
        if self.popup == Some(id) { self.core.applet.popup_container(self.page()).into() } else { text::body("").into() }
    }
}

fn main() -> iced::Result {
    // `--list` prints what the applet sees, without changing anything
    if std::env::args().nth(1).as_deref() == Some("--list") {
        let items = trash::items();
        println!("{}", label(items.len()));
        items.iter().for_each(|i| println!("  {}", i.file.display()));
        return Ok(());
    }
    cosmic::applet::run::<Trash>(())
}
