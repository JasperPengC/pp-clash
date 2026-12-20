use super::views::*;
use super::*;
use gpui_kit::assets::IconName as Icon;
use gpui_kit::component::{button::ButtonVariants, Disableable};
use ppclash_core::{group_latency_target, AppStatus, LatencyTask};
fn strategy_kind(kind: &str) -> &str {
    match kind {
        "Selector" => "手动选择",
        "URLTest" => "自动测速",
        "Fallback" => "故障转移",
        "LoadBalance" => "负载均衡",
        "Relay" => "按序转发",
        "Browse" => "节点浏览",
        other => other,
    }
}
impl Desktop {
    pub(super) fn strategy(&self, cx: &mut Context<Self>) -> Div {
        let m = &self.model;
        let title = row()
            .gap_2()
            .child(
                pill("strategy-back")
                    .ghost()
                    .icon(Icon::ChevronLeft)
                    .tooltip("返回节点")
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.form = None;
                        cx.notify()
                    })),
            )
            .child(
                heading(cx, "策略详情")
                    .text_size(fonts(cx).subtitle)
                    .flex_1(),
            )
            .child(link(cx, "all-strategies", "完整管理", "proxies").icon(Icon::SlidersHorizontal));
        let mut body = column().child(title);
        let Some(g) = m.active_group() else {
            return body.child(label(cx, "当前分组不可用"));
        };
        let current = g.nodes.iter().find(|n| n.selected);
        let latency = current.and_then(|n| m.delay(g, n));
        let fixed = m.state.fixed.get(&g.name);
        let item = |icon: Icon, title: &'static str, value: String| {
            row()
                .h(px(42.))
                .border_b_1()
                .border_color(line(cx))
                .child(div().text_color(accent(cx)).child(icon))
                .child(label(cx, title).w(px(96.)))
                .child(div().flex_1().truncate().child(value))
        };
        let choice = if m.state.phase != AppStatus::Running {
            "订阅预览"
        } else if matches!(g.kind.as_str(), "LoadBalance" | "Relay") {
            "无单一出口"
        } else {
            g.now.as_deref().unwrap_or("等待内核确认")
        };
        body = body.child(
            panel(cx)
                .gap_1()
                .child(
                    row().child(badge(cx, Icon::Network, accent(cx))).child(
                        column()
                            .flex_1()
                            .gap_0()
                            .child(heading(cx, g.name.clone()))
                            .child(subtitle(
                                cx,
                                format!("{} · {} 个成员", strategy_kind(&g.kind), g.nodes.len()),
                            )),
                    ),
                )
                .child(item(Icon::Globe, "当前选择", choice.to_owned()))
                .child(item(
                    Icon::Pin,
                    "固定节点",
                    fixed.cloned().unwrap_or_else(|| "未固定".into()),
                ))
                .child(item(
                    Icon::Gauge,
                    "当前延迟",
                    latency.map_or_else(|| "暂无结果".into(), |v| format!("{v} ms")),
                ))
                .child(item(
                    Icon::Zap,
                    "测速目标",
                    group_latency_target(&g.name).into(),
                )),
        );
        body.when_some(
            current.filter(|n| m.state.groups.iter().any(|sub| sub.name == n.name)),
            |d, n| {
                let name = n.name.clone();
                d.child(
                    row().justify_end().child(
                        pill("inspect-subgroup")
                            .icon(Icon::ChevronRight)
                            .caption(cx, "查看子组")
                            .on_click(cx.listener(move |this, _, w, cx| {
                                this.model.group = name.clone();
                                this.go("proxies", w, cx);
                            })),
                    ),
                )
            },
        )
    }
    pub(super) fn test(&mut self, node: Option<String>, cx: &mut Context<Self>) {
        for c in self.model.start(node) {
            send(&c);
        }
        cx.notify();
    }
    fn nodes(&self, cx: &mut Context<Self>) -> Div {
        let m = &self.model;
        let Some(g) = m.active_group() else {
            return panel(cx).child("暂无运行中的策略组").child(link(
                cx,
                "preview",
                "查看订阅中的节点",
                "proxies",
            ));
        };
        let live = m.state.phase == AppStatus::Running && !m.state.busy;
        let indices = m.node_indices(g, &self.query, self.sorted);
        let progress = m
            .job
            .as_ref()
            .map(|job| {
                format!(
                    "{}  {}  {}/{}",
                    m.job_group,
                    if job.is_cancelled() {
                        "已取消"
                    } else if job.is_finished() {
                        "已完成"
                    } else {
                        "测速中"
                    },
                    job.completed(),
                    job.total()
                )
            })
            .unwrap_or_default();
        column()
            .flex_1()
            .min_h_0()
            .child(
                row()
                    .child(heading(cx, format!("{} · {}", g.name, g.nodes.len())).flex_1())
                    .child(subtitle(
                        cx,
                        if m.state.phase == AppStatus::Running {
                            progress
                        } else {
                            "订阅预览".into()
                        },
                    ))
                    .child(
                        pill("test")
                            .primary()
                            .icon(if m.testing() { Icon::Square } else { Icon::Zap })
                            .caption(
                                cx,
                                if m.testing() {
                                    "取消测速"
                                } else {
                                    "分组测速"
                                },
                            )
                            .disabled(!live && !m.testing())
                            .on_click(cx.listener(|this, _, _, cx| {
                                if this.model.testing() {
                                    this.model.cancel();
                                    cx.notify()
                                } else {
                                    this.test(None, cx)
                                }
                            })),
                    )
                    .child(
                        pill("report-view")
                            .ghost()
                            .icon(Icon::Gauge)
                            .caption(cx, "测速报告")
                            .on_click(cx.listener(|this, _, w, cx| this.go("report", w, cx))),
                    ),
            )
            .child(
                row()
                    .child(self.search_box())
                    .child(
                        pill("advanced-nodes")
                            .caption(cx, "策略详情")
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.form = Some(forms::Form::Strategy);
                                cx.notify();
                            }))
                            .ghost()
                            .icon(Icon::SlidersHorizontal),
                    )
                    .child(label(cx, format!("{} 个节点", indices.len())))
                    .child(
                        soft(cx, "sort", accent(cx))
                            .icon(Icon::ArrowDownUp)
                            .caption(
                                cx,
                                if self.sorted {
                                    "按延迟排序"
                                } else {
                                    "订阅顺序"
                                },
                            )
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.sorted = !this.sorted;
                                cx.notify();
                            })),
                    ),
            )
            .when_some(m.job.as_ref().filter(|_| m.testing()), |d, j| {
                d.child(meter(
                    cx,
                    j.completed() as f32 / j.total().max(1) as f32,
                    accent(cx),
                ))
            })
            .when(indices.is_empty(), |d| d.child(label(cx, "没有匹配的节点")))
            .child(
                row()
                    .items_start()
                    .min_h_0()
                    .flex_1()
                    .child(
                        uniform_list(
                            "groups",
                            m.state.groups.len(),
                            cx.processor(|this, range: std::ops::Range<usize>, _, cx| {
                                range
                                    .map(|i| {
                                        let name = this.model.state.groups[i].name.clone();
                                        let hover = surface(cx);
                                        let selected = this
                                            .model
                                            .active_group()
                                            .is_some_and(|g| g.name == name);
                                        div()
                                            .id(("group", i))
                                            .cursor_pointer()
                                            .w_full()
                                            .h(px(39.))
                                            .gap_1()
                                            .hover(move |d| d.bg(hover))
                                            .px_3()
                                            .flex()
                                            .items_center()
                                            .rounded_full()
                                            .when(selected, |e| {
                                                e.bg(surface(cx))
                                                    .text_color(accent(cx))
                                                    .font_weight(FontWeight::SEMIBOLD)
                                            })
                                            .child(div().flex_1().truncate().child(name.clone()))
                                            .child(subtitle(
                                                cx,
                                                this.model.state.groups[i].nodes.len().to_string(),
                                            ))
                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                this.model.group = name.clone();
                                                cx.notify()
                                            }))
                                    })
                                    .collect::<Vec<_>>()
                            }),
                        )
                        .w(px(146.))
                        .h_full(),
                    )
                    .child(
                        uniform_list(
                            (
                                "nodes",
                                m.state
                                    .groups
                                    .iter()
                                    .position(|x| x.name == g.name)
                                    .unwrap_or_default(),
                            ),
                            indices.len(),
                            cx.processor(move |this, range: std::ops::Range<usize>, _, cx| {
                                let Some(group) = this.model.active_group() else {
                                    return vec![];
                                };
                                range
                                    .map(|i| {
                                        let i = indices[i];
                                        let n = &group.nodes[i];
                                        let key = LatencyTask {
                                            node_id: n.name.clone(),
                                            target: group_latency_target(&group.name).into(),
                                        };
                                        let delay = match this.model.delays.get(&key) {
                                            Some(Some(d)) => format!("{d} ms"),
                                            Some(None) => "未响应".into(),
                                            None => n
                                                .delay
                                                .map(|d| format!("{d} ms"))
                                                .unwrap_or_else(|| "测速".into()),
                                        };
                                        let fixed = this.model.state.fixed.get(&group.name)
                                            == Some(&n.name);
                                        let ms = this
                                            .model
                                            .delays
                                            .get(&key)
                                            .copied()
                                            .unwrap_or_else(|| n.delay.map(u64::from));
                                        let color = crate::charts::quality(cx, ms);
                                        let hover = tone(cx, 0xf1f6ff, 0x303d52);
                                        let select = Command::Select {
                                            group: group.name.clone(),
                                            node: n.name.clone(),
                                        };
                                        let pin = Command::Fixed {
                                            group: group.name.clone(),
                                            node: n.name.clone(),
                                        };
                                        let selected = n.selected;
                                        let nested = this
                                            .model
                                            .state
                                            .groups
                                            .iter()
                                            .any(|g| g.name == n.name);
                                        row()
                                            .id(("node-row", i))
                                            .w_full()
                                            .h(px(48.))
                                            .px_3()
                                            .gap_2()
                                            .rounded(px(13.))
                                            .bg(if selected { wash(cx) } else { surface(cx) })
                                            .when(!selected, |d| d.hover(move |s| s.bg(hover)))
                                            .child(
                                                row()
                                                    .id(("pick", i))
                                                    .flex_1()
                                                    .min_w_0()
                                                    .h_full()
                                                    .gap_2()
                                                    .when(group.manual && live && !selected, |d| {
                                                        d.cursor_pointer()
                                                            .on_click(move |_, _, _| send(&select))
                                                    })
                                                    .child(
                                                        div()
                                                            .text_color(if selected {
                                                                accent(cx)
                                                            } else {
                                                                tone(cx, 0x99a9bf, 0x6e8099)
                                                            })
                                                            .child(if selected {
                                                                Icon::CircleCheck
                                                            } else if group.manual {
                                                                Icon::Circle
                                                            } else {
                                                                Icon::Network
                                                            }),
                                                    )
                                                    .child(
                                                        column()
                                                            .gap_0()
                                                            .flex_1()
                                                            .child(
                                                                div()
                                                                    .truncate()
                                                                    .when(selected, |d| {
                                                                        d.text_color(accent(cx))
                                                                            .font_weight(
                                                                            FontWeight::SEMIBOLD,
                                                                        )
                                                                    })
                                                                    .child(n.name.clone()),
                                                            )
                                                            .when(!n.kind.is_empty(), |d| {
                                                                d.child(subtitle(
                                                                    cx,
                                                                    strategy_kind(&n.kind)
                                                                        .to_owned(),
                                                                ))
                                                            }),
                                                    )
                                                    .when(selected, |d| {
                                                        d.child(
                                                            subtitle(cx, "使用中")
                                                                .text_color(accent(cx)),
                                                        )
                                                    }),
                                            )
                                            .child(
                                                row()
                                                    .w(px(100.))
                                                    .flex_shrink_0()
                                                    .justify_end()
                                                    .child(
                                                        soft(cx, ("delay", i), color)
                                                            .caption(cx, delay)
                                                            .tooltip("测试此节点")
                                                            .disabled(!live || this.model.testing())
                                                            .on_click(cx.listener(
                                                                move |this, _, _, cx| {
                                                                    this.test(
                                                                        Some(key.node_id.clone()),
                                                                        cx,
                                                                    )
                                                                },
                                                            )),
                                                    ),
                                            )
                                            .when(nested && !fixed, |d| {
                                                let name = n.name.clone();
                                                d.child(
                                                    pill(("nested", i))
                                                        .ghost()
                                                        .icon(Icon::ChevronRight)
                                                        .tooltip("查看策略成员")
                                                        .on_click(cx.listener(
                                                            move |this, _, w, cx| {
                                                                this.model.group = name.clone();
                                                                this.go("proxies", w, cx);
                                                            },
                                                        )),
                                                )
                                            })
                                            .when(
                                                fixed
                                                    || !nested
                                                        && group.manual
                                                        && group.name != "GLOBAL",
                                                |d| {
                                                    d.child(
                                                        (if fixed {
                                                            soft(cx, ("pin", i), accent(cx))
                                                        } else {
                                                            pill(("pin", i)).ghost()
                                                        })
                                                        .icon(Icon::Pin)
                                                        .tooltip(if fixed {
                                                            "取消固定"
                                                        } else {
                                                            "固定节点"
                                                        })
                                                        .disabled(!live)
                                                        .on_click(move |_, _, _| send(&pin)),
                                                    )
                                                },
                                            )
                                    })
                                    .collect::<Vec<_>>()
                            }),
                        )
                        .flex_1()
                        .min_w_0()
                        .bg(surface(cx))
                        .rounded(px(14.))
                        .h_full(),
                    ),
            )
    }
}
impl Render for Desktop {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if std::mem::take(&mut self.focus) {
            window.activate_window();
        }
        use gpui_kit::component::{Theme, ThemeMode};
        let mode = match self.model.state.theme.as_str() {
            "dark" => ThemeMode::Dark,
            "light" => ThemeMode::Light,
            _ => window.appearance().into(),
        };
        if Theme::global(cx).mode != mode {
            Theme::change(mode, Some(window), cx);
        }
        if Theme::global(cx).radius != px(11.)
            || Theme::global(cx).button_primary != Hsla::from(rgb(0x3866ed))
        {
            Theme::update(cx, |t| {
                t.radius = px(11.);
                t.radius_lg = px(16.);
                t.switch_thumb = rgb(0xffffff).into();
                t.switch = rgb(if t.is_dark() { 0x52607a } else { 0xc6cfde }).into();
                t.button_primary = rgb(0x3866ed).into();
                t.button_primary_hover = rgb(0x2958df).into();
                t.button_primary_active = rgb(0x204ccb).into();
                t.button_primary_foreground = rgb(0xffffff).into();
                #[cfg(target_os = "windows")]
                {
                    t.font_family = "Microsoft YaHei UI".into();
                }
            });
        }
        typography::TypeScale::install(&self.model.state.text_size, cx);
        window.set_rem_size(px(16.));
        #[cfg(all(debug_assertions, feature = "visual-test"))]
        if self.model.ready
            && std::env::args().any(|s| {
                s == "--visual-test"
                    || (s == "--capture-editor"
                        && matches!(self.form, Some(forms::Form::Profile { .. })))
            })
        {
            let page = self.page;
            window.on_next_frame(move |w, _| match w.render_to_image() {
                Ok(image) => {
                    image.save(format!(".cache/{page}.png")).unwrap();
                    println!("captured:{page}");
                }
                Err(e) => eprintln!("{e}"),
            });
        }
        let rail = self.sidebar(window, cx);
        let body = if self.model.state.elevation_prompt {
            panel(cx).gap_4()
                .child(heading(cx,"开启 TUN 需要管理员权限").text_size(fonts(cx).subtitle))
                .child("Windows 创建虚拟网卡需要管理员权限。确认后 PP Clash 将重新启动，随后开启 TUN。")
                .child(row().justify_end()
                    .child(action(cx,"cancel-elevation","取消",Command::Elevation {confirm:false}))
                    .child(action(cx,"confirm-elevation","以管理员身份重启",Command::Elevation {confirm:true}).primary()))
        } else if self.palette {
            self.palette_view(cx)
        } else if let Some(form) = &self.form {
            div().flex_1().min_h_0().child(
                div()
                    .id("form-scroll")
                    .h_full()
                    .overflow_y_scroll()
                    .child(self.form_view(form, cx)),
            )
        } else if let Some(detail) = &self.detail {
            panel(cx)
                .min_h_0()
                .flex_1()
                .child("详细信息")
                .child(
                    div()
                        .id("detail")
                        .min_h_0()
                        .flex_1()
                        .overflow_y_scroll()
                        .child(detail.clone()),
                )
                .child(
                    pill("close-detail")
                        .caption(cx, "返回")
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.detail = None;
                            cx.notify();
                        })),
                )
        } else if !self.model.ready {
            panel(cx).child("正在读取配置…")
        } else {
            match self.page {
                "proxies" => self.nodes(cx),
                "extensions" => self.extensions(cx),
                "report" => self.report(cx),
                "profiles" => self.profiles(cx),
                "overview" => div().min_h_0().flex_1().child(
                    div()
                        .id("overview-scroll")
                        .h_full()
                        .overflow_y_scroll()
                        .child(self.overview(window, cx)),
                ),
                _ => self.tool_view(cx),
            }
        };
        let message = self
            .model
            .error
            .as_ref()
            .or(self.model.state.notice.as_ref());
        row()
            .size_full()
            .track_focus(&self.root_focus)
            .capture_key_down(cx.listener(Self::key))
            .gap_0()
            .text_size(fonts(cx).body)
            .when(cfg!(target_os = "windows"), |d| {
                d.font_family("Microsoft YaHei UI")
            })
            .bg(linear_gradient(
                140.,
                linear_color_stop(tone(cx, 0xe1ecfa, 0x172236), 0.),
                linear_color_stop(tone(cx, 0xe9eafa, 0x1c1c2a), 1.),
            ))
            .text_color(tone(cx, INK, 0xe7edf3))
            .child(rail)
            .child(
                column()
                    .flex_1()
                    .h_full()
                    .gap_0()
                    .child(self.header(window, cx))
                    .child(
                        column()
                            .flex_1()
                            .min_h_0()
                            .mx_3()
                            .p_4()
                            .bg(tone(cx, 0xf3f6fc, 0x171e2b))
                            .rounded(px(23.))
                            .child(body),
                    )
                    .child(self.footer(message, cx)),
            )
    }
}
