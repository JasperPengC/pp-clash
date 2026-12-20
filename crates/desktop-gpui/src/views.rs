use super::*;
use gpui_kit::component::{
    button::{Button, ButtonVariants},
    Disableable,
};
use gpui_kit::{assets::IconName as Icon, component::button::ButtonCustomVariant};
pub(super) fn tone(cx: &App, light: u32, dark: u32) -> Rgba {
    rgb(if gpui_kit::component::Theme::global(cx).is_dark() {
        dark
    } else {
        light
    })
}
pub(super) fn surface(cx: &App) -> Rgba {
    tone(cx, 0xffffff, 0x222937)
}
pub(super) fn line(cx: &App) -> Rgba {
    tone(cx, 0xe4eaf4, 0x323c4d)
}
pub(super) fn accent(cx: &App) -> Rgba {
    tone(cx, 0x315fe7, 0x8cafff)
}
pub(super) fn wash(cx: &App) -> Rgba {
    tone(cx, 0xeaf0ff, 0x2a3d62)
}
pub(super) const INK: u32 = 0x19243b;
pub(super) const MUTED: u32 = 0x687893;
pub(super) fn success(cx: &App) -> Rgba {
    tone(cx, 0x05835f, 0x56d8ad)
}
pub(super) fn row() -> Div {
    div().flex().flex_row().items_center().gap_3()
}
pub(super) fn column() -> Div {
    div().flex().flex_col().gap_3().min_w_0()
}
pub(super) fn panel(cx: &App) -> Div {
    column()
        .p_4()
        .rounded(px(18.))
        .bg(surface(cx))
        .border_1()
        .border_color(line(cx))
}
pub(super) fn label(cx: &App, value: impl Into<SharedString>) -> Div {
    div()
        .text_size(fonts(cx).label)
        .text_color(tone(cx, MUTED, 0xafbcc7))
        .truncate()
        .child(value.into())
}
pub(super) trait Caption {
    fn caption(self, cx: &App, value: impl Into<SharedString>) -> Self;
}
impl Caption for Button {
    fn caption(self, cx: &App, value: impl Into<SharedString>) -> Self {
        let value = value.into();
        self.accessibility_label(value.clone())
            .child(div().text_size(fonts(cx).control).truncate().child(value))
    }
}
pub(super) fn action(
    cx: &App,
    id: impl Into<ElementId>,
    title: impl Into<SharedString>,
    cmd: Command,
) -> Button {
    pill(id)
        .caption(cx, title)
        .on_click(move |_, _, _| send(&cmd))
}
pub(super) fn link(cx: &App, id: &'static str, title: &'static str, page: &str) -> Button {
    action(cx, id, title, Command::Open { page: page.into() })
}
pub(super) fn bytes(n: f64) -> String {
    let mut value = n.max(0.);
    for unit in ["B", "KB", "MB", "GB", "TB"] {
        if value < 1024. || unit == "TB" {
            return if matches!(unit, "B" | "KB") {
                format!("{value:.0} {unit}")
            } else {
                format!("{value:.1} {unit}")
            };
        }
        value /= 1024.;
    }
    unreachable!()
}
pub(super) fn expiry(p: &ppclash_core::Profile) -> Option<(String, bool)> {
    let info = p.userinfo.as_ref()?;
    if info.expire <= 0. {
        return Some(("不限期".into(), false));
    }
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs_f64();
    let expired = info.expire <= now;
    let text = if expired { "已过期" } else { "到期" };
    Some((
        p.expiry_label.as_ref().map_or_else(
            || {
                format!(
                    "剩余 {} 天",
                    ((info.expire - now) / 86400.).ceil().max(0.) as u64
                )
            },
            |date| format!("{date} {text}"),
        ),
        expired,
    ))
}
pub(super) fn rate(mut n: f64) -> String {
    for unit in ["B/s", "KB/s", "MB/s", "GB/s"] {
        if n < 1024. || unit == "GB/s" {
            return format!("{n:.1} {unit}");
        }
        n /= 1024.;
    }
    String::new()
}
pub(super) fn pill(id: impl Into<ElementId>) -> Button {
    Button::new(id).rounded(px(18.))
}
pub(super) fn soft(cx: &App, id: impl Into<ElementId>, color: Rgba) -> Button {
    pill(id).custom(
        ButtonCustomVariant::new(cx)
            .color(color.opacity(0.09).into())
            .foreground(color.into())
            .hover(color.opacity(0.16).into())
            .active(color.opacity(0.22).into()),
    )
}
pub(super) fn badge(_cx: &App, icon: Icon, color: Rgba) -> Div {
    row()
        .justify_center()
        .size(px(38.))
        .flex_shrink_0()
        .rounded(px(13.))
        .bg(color.opacity(0.11))
        .text_color(color)
        .text_lg()
        .child(icon)
}
pub(super) fn meter(cx: &App, fraction: f32, color: Rgba) -> Div {
    div()
        .h(px(5.))
        .flex_shrink_0()
        .w_full()
        .rounded_full()
        .bg(line(cx))
        .child(
            div()
                .h_full()
                .rounded_full()
                .bg(color)
                .w(relative(fraction.clamp(0., 1.))),
        )
}
pub(super) fn subtitle(cx: &App, value: impl Into<SharedString>) -> Div {
    label(cx, value).text_size(fonts(cx).meta)
}
pub(super) fn heading(cx: &App, value: impl Into<SharedString>) -> Div {
    div()
        .text_size(fonts(cx).section)
        .truncate()
        .font_weight(FontWeight::SEMIBOLD)
        .child(value.into())
}
pub(super) fn dot(color: Rgba) -> Div {
    div().size(px(7.)).flex_shrink_0().rounded_full().bg(color)
}
impl Desktop {
    pub(super) fn profiles(&self, cx: &mut Context<Self>) -> Div {
        let ids: Vec<_> = self
            .model
            .state
            .profiles
            .iter()
            .enumerate()
            .filter(|(_, p)| self.query.is_empty() || p.name.to_lowercase().contains(&self.query))
            .map(|(i, _)| i)
            .collect();
        let len = ids.len();
        column()
            .flex_1()
            .min_h_0()
            .child(
                row()
                    .gap_2()
                    .child(self.search_box())
                    .child(subtitle(cx, format!("{len} 份订阅")))
                    .child(
                        link(cx, "manage", "组合与来源", "profiles")
                            .ghost()
                            .icon(Icon::Boxes),
                    )
                    .child(
                        action(cx, "add-file", "导入文件", Command::ImportFile)
                            .ghost()
                            .icon(Icon::FolderOpen)
                            .disabled(self.model.state.busy),
                    )
                    .child(
                        pill("add-url")
                            .icon(Icon::Plus)
                            .caption(cx, "添加订阅")
                            .primary()
                            .disabled(self.model.state.busy)
                            .on_click(cx.listener(|this, _, w, cx| this.edit_profile(None, w, cx))),
                    ),
            )
            .when(len == 0, |d| {
                d.child(
                    panel(cx)
                        .items_center()
                        .py_8()
                        .child(badge(cx, Icon::Layers, accent(cx)))
                        .child(heading(
                            cx,
                            if self.query.is_empty() {
                                "添加第一份订阅"
                            } else {
                                "未找到匹配的订阅"
                            },
                        ))
                        .child(label(
                            cx,
                            if self.query.is_empty() {
                                "粘贴订阅链接或导入本地配置文件"
                            } else {
                                "试试其他名称"
                            },
                        )),
                )
            })
            .child(
                uniform_list(
                    "profiles",
                    len,
                    cx.processor(move |this, range: std::ops::Range<usize>, window, cx| {
                        let compact = window.viewport_size().width < px(980.);
                        range
                            .map(|index| this.profile_card(ids[index], compact, cx))
                            .collect::<Vec<_>>()
                    }),
                )
                .flex_1(),
            )
    }
    fn profile_card(&self, i: usize, compact: bool, cx: &mut Context<Self>) -> Div {
        let s = &self.model.state;
        let p = &s.profiles[i];
        let id = p.id.clone();
        let active = s.active_id.as_ref() == Some(&id);
        let busy = s.refreshing.contains(&id);
        let (icon, source, color) = match p.source_type.as_deref() {
            Some("file") => (Icon::FileText, "本地", tone(cx, 0xbd7411, 0xf3bf72)),
            Some("collection") => (Icon::Layers, "组合", success(cx)),
            Some("substore") => (Icon::Boxes, "Sub-Store", tone(cx, 0x8454cc, 0xc6a1ff)),
            _ => (Icon::Rss, "远程", accent(cx)),
        };
        let source = if compact {
            String::new()
        } else {
            format!("{source} · ")
        };
        let updated = match p
            .updated_at
            .filter(|v| *v > 0.)
            .map(|t| crate::dashboard::elapsed(t as u64))
        {
            None => "".into(),
            Some(0..=59) => " · 刚刚更新".into(),
            Some(t @ 60..=3599) => format!(" · {} 分钟前", t / 60),
            Some(t @ 3600..=86399) => format!(" · {} 小时前", t / 3600),
            Some(t) => format!(" · {} 天前", t / 86400),
        };
        let quota = p.userinfo.as_ref().filter(|q| q.total > 0.);
        let used = quota.map_or(0., |q| ((q.download + q.upload) / q.total) as f32);
        let danger = tone(cx, 0xc4384c, 0xff8995);
        let hover = tone(cx, 0xc6d8f9, 0x445270);
        div().w_full().h(px(91.)).pb(px(9.)).child(
            panel(cx)
                .id(("profile", i))
                .p_3()
                .w_full()
                .h_full()
                .justify_center()
                .hover(move |d| d.border_color(hover))
                .when(active, |d| d.border_color(accent(cx).opacity(0.6)))
                .child(
                    row()
                        .w_full()
                        .gap_2()
                        .on_children_prepainted(move |bounds, window, _| {
                            #[cfg(debug_assertions)]
                            if i < 3 && std::env::args().any(|arg| arg == "--layout-test") {
                                let safe = bounds.len() == 7
                                    && bounds[3..].iter().all(|b| b.size.width >= px(30.))
                                    && bounds.iter().all(|b| {
                                        b.size.width > px(0.)
                                            && b.size.height <= px(72.)
                                            && b.right() <= window.viewport_size().width
                                    })
                                    && bounds
                                        .windows(2)
                                        .all(|pair| pair[0].right() <= pair[1].origin.x);
                                let last = bounds.last().unwrap();
                                println!(
                                    "layout:{i}:{}:{:.0}:{}",
                                    bounds.len(),
                                    f32::from(last.right()),
                                    safe
                                );
                            }
                            #[cfg(not(debug_assertions))]
                            let _ = (bounds, window);
                        })
                        .child(badge(cx, icon, color))
                        .child(
                            column()
                                .gap_1()
                                .flex_1()
                                .child(heading(cx, p.name.clone()))
                                .child(subtitle(
                                    cx,
                                    format!(
                                        "{source}{} 个节点{updated}",
                                        s.counts.get(&id).unwrap_or(&0)
                                    ),
                                )),
                        )
                        .child(
                            column()
                                .gap_1()
                                .w(relative(0.25))
                                .child(label(
                                    cx,
                                    p.userinfo.as_ref().map_or_else(
                                        || "未提供配额".into(),
                                        |q| {
                                            if q.total > 0. {
                                                format!(
                                                    "剩余 {}",
                                                    bytes(q.total - q.upload - q.download)
                                                )
                                            } else {
                                                format!("已用 {}", bytes(q.upload + q.download))
                                            }
                                        },
                                    ),
                                ))
                                .when(quota.is_some(), |d| {
                                    d.child(meter(
                                        cx,
                                        used,
                                        if used >= 0.9 {
                                            danger
                                        } else if used >= 0.7 {
                                            tone(cx, 0xd48713, 0xfab359)
                                        } else {
                                            accent(cx)
                                        },
                                    ))
                                })
                                .when_some(expiry(p), |d, (text, expired)| {
                                    d.child(
                                        subtitle(cx, text).when(expired, |l| l.text_color(danger)),
                                    )
                                }),
                        )
                        .child(div().w(px(38.)).flex_shrink_0().when_some(
                            s.errors.get(&id).cloned(),
                            |d, msg| {
                                d.child(
                                    soft(cx, ("err", i), danger)
                                        .icon(Icon::CircleAlert)
                                        .tooltip("更新失败，查看详情")
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            this.detail = Some(msg.clone());
                                            cx.notify()
                                        })),
                                )
                            },
                        ))
                        .child(
                            pill(("edit", i))
                                .ghost()
                                .icon(Icon::Pencil)
                                .tooltip("编辑订阅")
                                .disabled(s.busy || busy)
                                .on_click(cx.listener(move |this, _, w, cx| {
                                    this.edit_profile(Some(id.clone()), w, cx)
                                })),
                        )
                        .child(
                            pill(("refresh", i))
                                .ghost()
                                .icon(Icon::RefreshCw)
                                .loading(busy)
                                .tooltip("更新订阅")
                                .disabled(s.busy || busy)
                                .on_click({
                                    let id = p.id.clone();
                                    move |_, _, _| send(&Command::Refresh { id: id.clone() })
                                }),
                        )
                        .child(
                            row()
                                .w(px(77.))
                                .flex_shrink_0()
                                .justify_center()
                                .when(active, |d| {
                                    d.child(
                                        row()
                                            .gap_1()
                                            .text_color(success(cx))
                                            .text_size(fonts(cx).control)
                                            .child(Icon::Check)
                                            .child("使用中"),
                                    )
                                })
                                .when(!active, |d| {
                                    d.child(
                                        soft(cx, ("use", i), accent(cx))
                                            .caption(cx, "切换")
                                            .disabled(s.busy || busy)
                                            .on_click({
                                                let id = p.id.clone();
                                                move |_, _, _| {
                                                    send(&Command::Activate { id: id.clone() })
                                                }
                                            }),
                                    )
                                }),
                        ),
                ),
        )
    }
}
pub(super) fn segments<const N: usize>(
    cx: &App,
    current: &str,
    choices: [(&'static str, &'static str); N],
    enabled: bool,
    handler: impl Fn(&'static str, &mut App) + Clone + 'static,
) -> Div {
    row()
        .p(px(3.))
        .gap_0()
        .rounded_full()
        .bg(tone(cx, 0xd2dff2, 0x101827))
        .children(choices.map(|(mode, name)| {
            let active = current == mode;
            let click = handler.clone();
            let hover = surface(cx).opacity(0.58);
            row()
                .id(mode)
                .role(Role::Button)
                .aria_label(name)
                .h(px(27.))
                .w(px(56.))
                .justify_center()
                .text_size(fonts(cx).control)
                .text_color(tone(cx, 0x546582, 0xb0bfd4))
                .rounded_full()
                .when(active, |d| {
                    d.bg(surface(cx))
                        .text_color(accent(cx))
                        .font_weight(FontWeight::SEMIBOLD)
                        .shadow_sm()
                })
                .when(!active && enabled, |d| {
                    d.cursor_pointer()
                        .hover(move |s| s.bg(hover))
                        .on_click(move |_, _, cx| click(mode, cx))
                })
                .child(name)
        }))
}
