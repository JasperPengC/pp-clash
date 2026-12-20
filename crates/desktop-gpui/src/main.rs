#![cfg_attr(target_os = "windows", windows_subsystem = "windows")]
mod charts;
mod chrome;
mod dashboard;
mod forms;
mod navigation;
mod shell;
use gpui_kit::component::input::{Input, InputEvent, InputState, Textarea, TextareaState};
mod tools;
mod typography;
mod views;
use typography::fonts;
mod workspace;
use gpui_kit::{prelude::*, *};
use ppclash_core::{AppCommand as Command, AppEvent};
use std::io::{BufRead, Write};
use workspace::Workspace;

struct Desktop {
    brand_drag: chrome::DragRegion,
    toolbar_drag: chrome::DragRegion,
    model: Workspace,
    focus: bool,
    page: &'static str,
    detail: Option<String>,
    form: Option<forms::Form>,
    profile_request: u64,
    search: Entity<InputState>,
    query: String,
    sorted: bool,
    collapsed: bool,
    palette: bool,
    highlight: usize,
    quick: Entity<InputState>,
    _quick_changes: Subscription,
    root_focus: FocusHandle,
    _changes: Subscription,
}
fn send(command: &Command) {
    let mut pipe = std::io::stdout().lock();
    if let Ok(raw) = serde_json::to_string(command) {
        let _ = writeln!(pipe, "ppclash:{raw}");
        let _ = pipe.flush();
    }
}
impl Desktop {
    fn new(
        rx: async_channel::Receiver<AppEvent>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        #[cfg(debug_assertions)]
        let mut smoke = std::env::args().any(|arg| arg == "--smoke-1");
        cx.spawn(async move |this, cx| {
            while let Ok(event) = rx.recv().await {
                if matches!(event, AppEvent::Shutdown) {
                    break;
                }
                #[cfg(debug_assertions)]
                if matches!(&event, AppEvent::Focus {page: Some(page)} if page == "smoke-close") {
                    send(&Command::Close);
                    break;
                }
                if this
                    .update(cx, |app, cx| {
                        if let AppEvent::Focus { page } = &event {
                            app.focus = true;
                            if let Some(page) = page {
                                app.navigate(page);
                            }
                        }
                        if let AppEvent::ProfileResult { request, error } = &event {
                            app.profile_response(*request, error.clone());
                        }
                        if matches!(event, AppEvent::Rates { .. }) {
                            app.expire_profile_request();
                            app.model.tools.tick();
                        }
                        let reloaded = matches!(&event, AppEvent::State {data} if app.model.ready && data.generation != app.model.state.generation);
                        let measurement = matches!(event, AppEvent::Measured { .. });
                        let commands = app.model.handle(event);
                        if reloaded {
                            // Reloading the state owner invalidates all old editor revisions,
                            // confirmation dialogs, and pending tool requests.
                            app.form = None;
                            app.navigate(app.page);
                        }
                        if app.model.tools.saving && app.model.tools.pending.is_none() {
                            app.model.tools.saving = false;
                            if app.model.tools.error.is_none() {
                                app.form = None;
                            }
                        }
                        let render = !measurement
                            || commands
                                .iter()
                                .any(|c| matches!(c, Command::Publish { .. }))
                            || !app.model.testing();
                        for command in commands {
                            send(&command);
                        }
                        #[cfg(debug_assertions)]
                        if smoke && app.model.ready && app.page == "overview" {
                            app.navigate("settings");
                        }
                        #[cfg(debug_assertions)]
                        if smoke && reloaded && app.page == "settings" && app.model.state.text_size == "large" {
                            smoke = false;
                            app.navigate("proxies");
                            for command in app.model.start(None) {
                                send(&command);
                            }
                        }
                        if render {
                            cx.notify();
                        }
                    })
                    .is_err()
                {
                    return;
                }
            }
            cx.update(|cx| cx.quit());
        })
        .detach();
        let search = cx.new(|cx| InputState::new(window, cx).placeholder("搜索"));
        let changes = cx.subscribe(&search, |this, field, e: &InputEvent, cx| {
            if matches!(e, InputEvent::Change) {
                this.query = field.read(cx).value().trim().to_lowercase();
                cx.notify();
            }
        });
        let quick = cx.new(|cx| InputState::new(window, cx).placeholder("查找页面或操作…"));
        let quick_changes = cx.subscribe(&quick, |this, _, e: &InputEvent, cx| {
            if matches!(e, InputEvent::Change) {
                this.highlight = 0;
                cx.notify();
            }
        });
        let root_focus = cx.focus_handle();
        root_focus.focus(window, cx);
        Self {
            brand_drag: Default::default(),
            toolbar_drag: Default::default(),
            root_focus,
            quick,
            _quick_changes: quick_changes,
            collapsed: false,
            palette: false,
            highlight: 0,
            search,
            query: String::new(),
            sorted: false,
            form: None,
            profile_request: 0,
            _changes: changes,
            model: Workspace::default(),
            focus: false,
            page: "overview",
            detail: None,
        }
    }
}
fn main() {
    if !std::env::args_os().any(|a| a == "--stdio") {
        return;
    }
    let (tx, rx) = async_channel::bounded(128);
    std::thread::spawn(move || {
        for line in std::io::stdin().lock().lines().map_while(Result::ok) {
            let Ok(event) = serde_json::from_str::<AppEvent>(&line) else {
                break;
            };
            if tx.send_blocking(event).is_err() {
                break;
            }
        }
    });
    gpui_kit::application()
        .with_assets(gpui_kit::assets::AllAssets)
        .run(move |cx| {
            gpui_kit::init(cx);
            cx.on_window_closed(|cx, _| {
                send(&Command::Close);
                cx.quit();
            })
            .detach();
            let compact =
                cfg!(debug_assertions) && std::env::args().any(|arg| arg == "--layout-test");
            let bounds = Bounds::centered(
                None,
                if compact {
                    size(px(840.), px(580.))
                } else {
                    size(px(1100.), px(748.))
                },
                cx,
            );
            let window = gpui_kit::open_window(chrome::options(bounds), cx, move |window, cx| {
                window.set_window_title("PP Clash");
                cx.new(|cx| Desktop::new(rx, window, cx))
            });
            cx.spawn(async move |cx| match window.await {
                Ok(_) => send(&Command::Ready),
                Err(e) => {
                    eprintln!("{e}");
                    cx.update(|cx| cx.quit());
                }
            })
            .detach();
        });
}
