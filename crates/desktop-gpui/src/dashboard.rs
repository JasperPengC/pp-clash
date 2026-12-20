use super::{charts, views::*, *};
use gpui_kit::{
    assets::IconName as Icon,
    component::{button::ButtonVariants, switch::Switch, Disableable},
};
use ppclash_core::{group_latency_target, AppStatus, Group, LatencyTask, Node};

pub fn elapsed(ms: u64) -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
        .saturating_sub(ms / 1000)
}
fn speed(cx: &App, m: &Workspace, i: usize) -> Div {
    let color = charts::colors(cx)[i];
    let (icon, title, v) = if i == 0 {
        (Icon::ArrowDownLeft, "下载", m.down)
    } else {
        (Icon::ArrowUpRight, "上传", m.up)
    };
    let speed = rate(v);
    let (num, unit) = speed.split_once(' ').unwrap_or(("—", ""));
    panel(cx)
        .flex_1()
        .h_full()
        .p_0()
        .gap_0()
        .overflow_hidden()
        .child(
            row()
                .gap_2()
                .pt_4()
                .px_4()
                .text_color(color)
                .child(icon)
                .child(label(cx, title)),
        )
        .child(
            row()
                .px_4()
                .gap_1()
                .items_baseline()
                .child(heading(cx, num.to_owned()).text_size(fonts(cx).metric))
                .child(subtitle(cx, unit.to_owned())),
        )
        .child(
            div()
                .flex_1()
                .min_h_0()
                .child(charts::traffic(cx, m, Some(i))),
        )
}
impl Workspace {
    pub fn delay(&self, g: &Group, n: &Node) -> Option<u64> {
        self.delays
            .get(&LatencyTask {
                node_id: n.name.clone(),
                target: group_latency_target(&g.name).into(),
            })
            .copied()
            .unwrap_or_else(|| n.delay.map(u64::from))
    }
}
impl Desktop {
    pub fn modes(&self, cx: &App) -> Div {
        let s = &self.model.state;
        let enabled = self.model.ready
            && !s.elevation_prompt
            && !s.busy
            && self.form.is_none()
            && !matches!(s.phase, AppStatus::Starting | AppStatus::Stopping);
        segments(
            cx,
            &s.mode,
            [("rule", "规则"), ("global", "全局"), ("direct", "直连")],
            enabled,
            |mode, _| send(&Command::Mode { mode: mode.into() }),
        )
    }
    pub fn overview(&self, window: &Window, cx: &mut Context<Self>) -> Div {
        let m = &self.model;
        let s = &m.state;
        let running = s.phase == AppStatus::Running;
        let locked = s.busy || matches!(s.phase, AppStatus::Starting | AppStatus::Stopping);
        let profile = s
            .profiles
            .iter()
            .find(|p| Some(&p.id) == s.active_id.as_ref());
        let g = m.route_group();
        let current = g.and_then(|g| g.nodes.iter().find(|n| n.selected).map(|n| (g, n)));
        let phase = match s.phase {
            AppStatus::Stopped => "未连接",
            AppStatus::Running => "已连接",
            AppStatus::Starting => "正在连接",
            AppStatus::Stopping => "正在断开",
            AppStatus::Failed => "连接失败",
        };
        let status = if running {
            success(cx)
        } else {
            tone(cx, MUTED, 0xb0bfd4)
        };
        let controls = row()
            .gap_2()
            .child(
                row()
                    .gap_2()
                    .child(
                        div()
                            .size(px(14.))
                            .rounded_full()
                            .bg(status.opacity(0.13))
                            .flex()
                            .items_center()
                            .justify_center()
                            .child(dot(status)),
                    )
                    .child(heading(cx, phase).text_color(status)),
            )
            .when_some(s.connected_at.filter(|_| running), |d, ms| {
                let t = elapsed(ms);
                d.child(label(
                    cx,
                    format!("{:02}:{:02}:{:02}", t / 3600, t / 60 % 60, t % 60),
                ))
            })
            .child(div().flex_1())
            .children(
                [
                    (
                        "proxy",
                        "系统代理",
                        s.sys_proxy,
                        Command::Proxy {
                            enabled: !s.sys_proxy,
                        },
                    ),
                    ("tun", "TUN 模式", s.tun, Command::Tun { enabled: !s.tun }),
                ]
                .map(|(id, title, on, cmd)| {
                    row()
                        .rounded_full()
                        .bg(surface(cx))
                        .h(px(35.))
                        .gap_2()
                        .px_3()
                        .text_size(fonts(cx).label)
                        .child(title)
                        .child(
                            Switch::new(id)
                                .color(rgb(0x3866ed))
                                .checked(on)
                                .disabled(locked)
                                .on_click(move |_, _, _| send(&cmd)),
                        )
                }),
            )
            .child(if profile.is_none() {
                pill("import")
                    .caption(cx, "添加订阅")
                    .icon(Icon::Plus)
                    .primary()
                    .on_click(cx.listener(|this, _, w, cx| this.go("import", w, cx)))
            } else {
                let cmd = if running {
                    Command::Stop
                } else {
                    Command::Start
                };
                let b = if running {
                    soft(cx, "connect", success(cx))
                } else {
                    pill("connect").primary()
                };
                b.icon(Icon::Power)
                    .caption(cx, if running { "断开" } else { "连接" })
                    .disabled(locked)
                    .on_click(move |_, _, _| send(&cmd))
            });
        let node = panel(cx).w(relative(0.43)).h_full().justify_center().child(
            row()
                .gap_2()
                .child(
                    column()
                        .flex_1()
                        .gap_2()
                        .child(subtitle(
                            cx,
                            if running {
                                "当前节点"
                            } else {
                                "出站策略"
                            },
                        ))
                        .child(
                            heading(
                                cx,
                                current
                                    .map(|(_, n)| n.name.clone())
                                    .or_else(|| g.and_then(|g| g.now.clone()))
                                    .unwrap_or_else(|| {
                                        if s.mode == "direct" {
                                            "DIRECT".into()
                                        } else if profile.is_some() {
                                            "选择节点".into()
                                        } else {
                                            "尚未配置".into()
                                        }
                                    }),
                            )
                            .text_size(fonts(cx).gauge),
                        )
                        .child(
                            row()
                                .id("active-group")
                                .max_w_full()
                                .self_start()
                                .cursor_pointer()
                                .gap_1()
                                .h(px(25.))
                                .px_2()
                                .rounded_full()
                                .bg(wash(cx))
                                .text_color(accent(cx))
                                .text_size(fonts(cx).meta)
                                .child(Icon::Globe)
                                .child(div().min_w_0().truncate().child(g.map_or_else(
                                    || {
                                        if s.mode == "direct" {
                                            "直连模式".into()
                                        } else {
                                            "代理节点".into()
                                        }
                                    },
                                    |g| g.name.clone(),
                                )))
                                .child(Icon::ChevronRight)
                                .on_click(cx.listener(|this, _, w, cx| {
                                    this.model.group = this
                                        .model
                                        .route_group()
                                        .map(|g| g.name.clone())
                                        .unwrap_or_default();
                                    this.go("proxies", w, cx)
                                })),
                        ),
                )
                .child(charts::latency(
                    cx,
                    current.and_then(|(g, n)| m.delay(g, n)),
                )),
        );
        let graph = panel(cx)
            .flex_1()
            .h_full()
            .child(
                row()
                    .child(heading(cx, "实时流量"))
                    .child(div().flex_1())
                    .children(charts::colors(cx).into_iter().zip(["下载", "上传"]).map(
                        |(ink, title)| row().gap_1().child(dot(ink)).child(subtitle(cx, title)),
                    )),
            )
            .child(
                row()
                    .justify_between()
                    .child(subtitle(
                        cx,
                        format!(
                            "峰值  {}",
                            rate(m.rates(0).chain(m.rates(1)).fold(0., f64::max))
                        ),
                    ))
                    .child(subtitle(cx, format!("最近 {} 次采样", m.rates(0).count()))),
            )
            .child(div().flex_1().min_h_0().child(charts::traffic(cx, m, None)))
            .child(
                row()
                    .justify_between()
                    .child(subtitle(cx, "较早"))
                    .child(subtitle(cx, "现在")),
            );
        let group = panel(cx)
            .gap_1()
            .w(relative(0.39))
            .h_full()
            .child(
                row()
                    .gap_1()
                    .child(
                        heading(
                            cx,
                            g.map_or_else(|| "策略组".to_string(), |g| g.name.clone()),
                        )
                        .flex_1(),
                    )
                    .child(
                        soft(cx, "quick-test", accent(cx))
                            .icon(Icon::Zap)
                            .caption(cx, if m.testing() { "测速中" } else { "测速" })
                            .disabled(!running || g.is_none() || locked || m.testing())
                            .on_click(cx.listener(|this, _, _, cx| {
                                if let Some(g) = this.model.route_group() {
                                    this.model.group = g.name.clone();
                                    this.test(None, cx);
                                }
                            })),
                    ),
            )
            .when(g.is_none_or(|g| g.nodes.is_empty()), |d| {
                d.child(label(
                    cx,
                    if s.mode == "direct" {
                        "直连模式下不经过代理节点"
                    } else {
                        "暂无节点"
                    },
                ))
            })
            .when_some(g, |d, g| {
                d.children(
                    g.nodes
                        .iter()
                        .enumerate()
                        .filter(|(_, n)| n.selected)
                        .take(1)
                        .chain(g.nodes.iter().enumerate().filter(|(_, n)| !n.selected))
                        .take(
                            ((f32::from(window.viewport_size().height) - 571.) / 35.).clamp(5., 12.)
                                as usize,
                        )
                        .map(|(i, n)| {
                            let delay = m.delay(g, n);
                            let hover = wash(cx);
                            row()
                                .id(("quick-node", i))
                                .rounded(px(10.))
                                .gap_2()
                                .h(px(31.))
                                .px_2()
                                .cursor_pointer()
                                .text_size(fonts(cx).label)
                                .hover(move |s| s.bg(hover))
                                .when(n.selected, |d| d.bg(wash(cx)).text_color(accent(cx)))
                                .child(div().flex_1().truncate().child(n.name.clone()))
                                .when(n.selected, |d| d.child(Icon::Check))
                                .child(
                                    subtitle(
                                        cx,
                                        delay.map_or_else(|| "—".into(), |t| format!("{t} ms")),
                                    )
                                    .text_color(charts::quality(cx, delay)),
                                )
                                .map(|row| {
                                    if g.manual && running && !locked && !n.selected {
                                        let cmd = Command::Select {
                                            group: g.name.clone(),
                                            node: n.name.clone(),
                                        };
                                        row.aria_label(format!("切换到 {}", n.name))
                                            .on_click(move |_, _, _| send(&cmd))
                                    } else {
                                        row.on_click(
                                            cx.listener(|this, _, w, cx| this.go("proxies", w, cx)),
                                        )
                                    }
                                })
                        }),
                )
            });
        let plan =
            panel(cx)
                .flex_1()
                .py_3()
                .gap(px(6.))
                .h_full()
                .justify_between()
                .on_children_prepainted(|bounds, _, _| {
                    #[cfg(debug_assertions)]
                    if bounds.len() == 4 && std::env::args().any(|arg| arg == "--layout-test") {
                        let visible = bounds[2].size.height >= px(5.)
                            && bounds
                                .windows(2)
                                .all(|pair| pair[0].bottom() <= pair[1].origin.y)
                            && bounds[3].bottom() - bounds[0].origin.y <= px(127.);
                        println!("quota:{visible}");
                    }
                    #[cfg(not(debug_assertions))]
                    let _ = bounds;
                })
                .child(
                    row()
                        .child(heading(cx, "当前订阅"))
                        .child(div().flex_1())
                        .when_some(profile, |d, p| {
                            let id = p.id.clone();
                            let busy = s.refreshing.contains(&id);
                            d.child(
                                pill("plan-refresh")
                                    .ghost()
                                    .icon(Icon::RefreshCw)
                                    .loading(busy)
                                    .tooltip("更新当前订阅")
                                    .disabled(locked || busy)
                                    .on_click(move |_, _, _| {
                                        send(&Command::Refresh { id: id.clone() })
                                    }),
                            )
                        })
                        .child(
                            pill("plans")
                                .ghost()
                                .icon(Icon::ChevronRight)
                                .tooltip("管理订阅")
                                .on_click(cx.listener(|this, _, w, cx| this.go("profiles", w, cx))),
                        ),
                )
                .when(profile.is_none(), |d| {
                    d.child(label(cx, "导入订阅后可在这里查看流量配额"))
                })
                .when_some(profile, |d, p| {
                    let quota = p.userinfo.as_ref().filter(|q| q.total > 0.);
                    d.child(
                        row()
                            .gap_2()
                            .child(badge(cx, Icon::Layers, accent(cx)))
                            .child(
                                column()
                                    .flex_1()
                                    .gap_0()
                                    .child(heading(cx, p.name.clone()))
                                    .child(subtitle(
                                        cx,
                                        format!("{} 个节点", s.counts.get(&p.id).unwrap_or(&0)),
                                    )),
                            )
                            .when_some(quota, |d, q| {
                                d.child(
                                    heading(
                                        cx,
                                        format!("剩余 {}", bytes(q.total - q.upload - q.download)),
                                    )
                                    .text_size(fonts(cx).section),
                                )
                            }),
                    )
                    .when_some(quota, |d, q| {
                        d.child(meter(
                            cx,
                            ((q.upload + q.download) / q.total) as f32,
                            accent(cx),
                        ))
                        .child(
                            row()
                                .justify_between()
                                .child(subtitle(
                                    cx,
                                    format!(
                                        "已用 {}  /  {}",
                                        bytes(q.upload + q.download),
                                        bytes(q.total)
                                    ),
                                ))
                                .when_some(expiry(p), |d, (text, expired)| {
                                    d.child(subtitle(cx, text).when(expired, |l| {
                                        l.text_color(tone(cx, 0xc4384c, 0xff8995))
                                    }))
                                }),
                        )
                    })
                    .when(quota.is_none(), |d| {
                        d.child(subtitle(cx, "订阅未提供流量配额"))
                    })
                });
        let tools = panel(cx)
            .w(relative(0.39))
            .h_full()
            .gap_2()
            .child(heading(cx, "快捷操作"))
            .child(
                row().gap_2().children(
                    [
                        ("connections", Icon::Activity, "活动连接"),
                        ("logs", Icon::ScrollText, "运行日志"),
                        ("report", Icon::Gauge, "测速报告"),
                    ]
                    .map(|(id, icon, title)| {
                        let hover = wash(cx);
                        column()
                            .id(SharedString::from(format!("quick-{id}")))
                            .flex_1()
                            .gap_2()
                            .rounded(px(12.))
                            .h(px(74.))
                            .bg(tone(cx, 0xf4f7fc, 0x192232))
                            .items_center()
                            .justify_center()
                            .cursor_pointer()
                            .hover(move |s| s.bg(hover))
                            .text_color(accent(cx))
                            .text_lg()
                            .child(icon)
                            .child(subtitle(cx, title))
                            .on_click(cx.listener(move |this, _, w, cx| this.go(id, w, cx)))
                    }),
                ),
            );
        column()
            .child(controls)
            .child(
                row()
                    .h(px(134.))
                    .child(node)
                    .child(speed(cx, m, 0))
                    .child(speed(cx, m, 1)),
            )
            .child(
                row()
                    .h((window.viewport_size().height - px(491.)).clamp(px(237.), px(510.)))
                    .child(graph)
                    .child(group),
            )
            .child(row().h(px(151.)).child(plan).child(tools))
    }
}
