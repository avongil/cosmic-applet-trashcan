// SPDX-License-Identifier: GPL-3.0-only
//! COSMIC panel applet: a trash can that shows whether it's empty or full. Click to open the trash.
//! It never deletes anything; emptying is done in the file manager.

mod mounts;

use cosmic::app::{Core, Task};
use cosmic::iced;
use cosmic::widget::icon;
use cosmic::{Element, surface};
use std::{path::PathBuf, process::Command, time::Duration};

struct Trash {
    core: Core,
    count: usize,
}

#[derive(Debug, Clone)]
enum Msg {
    Tick,
    Counted(usize),
    Open,
    Surface(surface::Action<Msg>),
}

/// The home trash, plus the one each local drive keeps for files deleted from it.
fn folders() -> Vec<PathBuf> {
    let data = std::env::var_os("XDG_DATA_HOME").map(PathBuf::from).filter(|p| p.is_absolute())
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".local/share")));
    let uid = rustix::process::getuid().as_raw();
    let mut all: Vec<PathBuf> = data.map(|d| d.join("Trash/files")).into_iter().collect();
    for m in mounts::local() {
        let top = PathBuf::from(m.path);
        all.push(top.join(format!(".Trash-{uid}/files")));
        all.push(top.join(format!(".Trash/{uid}/files")));
    }
    all
}

fn count() -> usize {
    folders().iter().filter_map(|p| std::fs::read_dir(p).ok()).map(|d| d.flatten().count()).sum()
}

fn check() -> Task<Msg> {
    Task::perform(
        async { tokio::task::spawn_blocking(count).await.unwrap_or_default() },
        |n| cosmic::Action::App(Msg::Counted(n)),
    )
}

fn label(n: usize) -> String {
    match n { 0 => "Trash is empty".into(), 1 => "Trash: 1 item".into(), n => format!("Trash: {n} items") }
}

impl cosmic::Application for Trash {
    type Message = Msg;
    type Executor = cosmic::SingleThreadExecutor;
    type Flags = ();
    const APP_ID: &'static str = "com.alvarogil.CosmicAppletTrashcan";

    fn init(core: Core, (): ()) -> (Self, Task<Msg>) {
        (Self { core, count: 0 }, check())
    }

    fn core(&self) -> &Core { &self.core }
    fn core_mut(&mut self) -> &mut Core { &mut self.core }
    fn style(&self) -> Option<iced::theme::Style> { Some(cosmic::applet::style()) }

    fn subscription(&self) -> iced::Subscription<Msg> {
        iced::time::every(Duration::from_secs(3)).map(|_| Msg::Tick)
    }

    fn update(&mut self, msg: Msg) -> Task<Msg> {
        match msg {
            Msg::Tick => return check(),
            Msg::Counted(n) => self.count = n,
            Msg::Open => match Command::new("cosmic-files").arg("--trash").spawn() {
                Ok(mut child) => { std::thread::spawn(move || child.wait()); }
                Err(e) => eprintln!("can't open the trash: {e}"),
            },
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
        let tip = self.core.applet.applet_tooltip::<Msg>(button, label(self.count), false, Msg::Surface, None);
        self.core.applet.autosize_window(tip).into()
    }
}

fn main() -> iced::Result {
    // `--list` prints what the applet sees, without opening anything
    if std::env::args().nth(1).as_deref() == Some("--list") {
        println!("{}", label(count()));
        return Ok(());
    }
    cosmic::applet::run::<Trash>(())
}
