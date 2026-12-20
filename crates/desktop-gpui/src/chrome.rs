//! Window chrome is part of the toolbar. Only the empty space and brand are draggable.
#[cfg(target_os = "windows")]
use super::views::*;
use super::*;

pub fn options(bounds: Bounds<Pixels>) -> WindowOptions {
    let overlay = cfg!(any(target_os = "windows", target_os = "macos"));
    WindowOptions {
        titlebar: Some(TitlebarOptions {
            title: Some("PP Clash".into()),
            appears_transparent: overlay,
            traffic_light_position: cfg!(target_os = "macos").then(|| point(px(18.), px(20.))),
        }),
        app_owns_titlebar_drag: cfg!(target_os = "macos"),
        window_min_size: Some(size(px(840.), px(580.))),
        window_bounds: Some(WindowBounds::Windowed(bounds)),
        ..Default::default()
    }
}

#[derive(Default)]
pub struct DragRegion {
    #[cfg(any(target_os = "macos", test))]
    pressed: std::rc::Rc<std::cell::Cell<bool>>,
}
impl DragRegion {
    pub fn render(&self, id: &'static str, content: Div) -> Div {
        // Restrict the caption hit test to this region. The search, mode and
        // navigation controls next to it must receive normal client clicks.
        let region = div().id(id).size_full();
        #[cfg(target_os = "windows")]
        let region = region.window_control_area(WindowControlArea::Drag);
        #[cfg(any(target_os = "macos", test))]
        let region = {
            use gpui_kit::component::InteractiveElementExt as _;
            let pressed = self.pressed.clone();
            let down = pressed.clone();
            let up = pressed.clone();
            let outside = pressed.clone();
            region
                .on_double_click(|_, w, _| w.titlebar_double_click())
                .on_mouse_down(MouseButton::Left, move |_, _, _| down.set(true))
                .on_mouse_up(MouseButton::Left, move |_, _, _| up.set(false))
                .on_mouse_up_out(MouseButton::Left, move |_, _, _| outside.set(false))
                .on_mouse_move(move |e, w, _| {
                    if pressed.replace(false) && e.pressed_button == Some(MouseButton::Left) {
                        w.start_window_move()
                    }
                })
        };
        div().size_full().child(region.child(content))
    }
}

#[cfg(target_os = "windows")]
pub fn controls(window: &Window, cx: &App) -> Div {
    use gpui_kit::assets::IconName as Icon;
    let maximized = window.is_maximized();
    let buttons = [
        ("minimize", "最小化", Icon::Minus, WindowControlArea::Min),
        (
            "maximize",
            if maximized { "还原" } else { "最大化" },
            if maximized { Icon::Copy } else { Icon::Square },
            WindowControlArea::Max,
        ),
        ("close", "关闭窗口", Icon::X, WindowControlArea::Close),
    ];
    row()
        .gap_0()
        .h(px(33.))
        .flex_shrink_0()
        .rounded_full()
        .bg(surface(cx))
        .border_1()
        .border_color(line(cx))
        .text_color(tone(cx, 0x42516b, 0xc1cee3))
        .children(buttons.map(|(id, title, icon, area)| {
            let close = id == "close";
            let hover = if close { rgb(0xe81123) } else { wash(cx) };
            // GPUI maps these to HTMINBUTTON / HTMAXBUTTON / HTCLOSE. The
            // native handler owns the action, including snap and WM_CLOSE.
            row()
                .id(id)
                .role(Role::Button)
                .aria_label(title)
                .window_control_area(area)
                .h_full()
                .w(px(35.))
                .justify_center()
                .text_size(px(12.))
                .when(id == "minimize", |d| d.rounded_l_full())
                .when(close, |d| d.rounded_r_full())
                .hover(move |d| {
                    if close {
                        d.bg(hover).text_color(rgb(0xffffff))
                    } else {
                        d.bg(hover)
                    }
                })
                .child(icon)
        }))
}

#[cfg(test)]
mod tests {
    use super::{options, Bounds};
    #[test]
    fn toolbar_matches_platform() {
        let opts = options(Bounds::default());
        let bar = opts.titlebar.unwrap();
        assert_eq!(
            bar.appears_transparent,
            cfg!(any(target_os = "windows", target_os = "macos"))
        );
        assert_eq!(
            bar.traffic_light_position.is_some(),
            cfg!(target_os = "macos")
        );
        assert_eq!(opts.app_owns_titlebar_drag, cfg!(target_os = "macos"));
        assert!(opts.is_resizable && opts.is_movable);
    }
}
