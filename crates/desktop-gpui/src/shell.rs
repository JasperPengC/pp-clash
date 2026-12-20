use super::{views::*, *};
use gpui_kit::{
    assets::IconName as Icon,
    component::{button::ButtonVariants, Disableable},
};
use ppclash_core::AppStatus;

#[derive(Clone, Copy)]
struct Entry {
    id: &'static str,
    label: &'static str,
    icon: Icon,
    section: &'static str,
    description: &'static str,
}
const fn entry(
    id: &'static str,
    label: &'static str,
    icon: Icon,
    section: &'static str,
    description: &'static str,
) -> Entry {
    Entry {
        id,
        label,
        icon,
        section,
        description,
    }
}
const PAGES: &[Entry] = &[
    entry("overview", "概览", Icon::House, "工作区", "连接与出站模式"),
    entry(
        "profiles",
        "订阅管理",
        Icon::Layers,
        "工作区",
        "导入、更新与切换配置",
    ),
    entry(
        "proxies",
        "代理节点",
        Icon::Network,
        "工作区",
        "策略组、延迟与测速",
    ),
    entry(
        "connections",
        "活动连接",
        Icon::Activity,
        "监控",
        "按进程或目标查找连接",
    ),
    entry(
        "traffic",
        "流量统计",
        Icon::ChartColumn,
        "监控",
        "查看进程流量",
    ),
    entry("logs", "运行日志", Icon::ScrollText, "监控", "搜索内核日志"),
    entry(
        "rules",
        "分流规则",
        Icon::Route,
        "网络",
        "自定义与运行中的规则",
    ),
    entry(
        "security",
        "安全防护",
        Icon::ShieldCheck,
        "网络",
        "保护与隐私策略",
    ),
    entry("dns", "DNS 配置", Icon::Globe, "网络", "解析器与 DNS 防护"),
    entry("kernel", "内核管理", Icon::Cpu, "网络", "版本、下载与重启"),
    entry(
        "resources",
        "资源管理",
        Icon::Database,
        "网络",
        "更新 Geo 数据文件",
    ),
    entry(
        "substore",
        "Sub-Store",
        Icon::Boxes,
        "扩展",
        "独立服务 · 管理订阅、组合与文件",
    ),
    entry(
        "override",
        "配置覆写",
        Icon::Layers,
        "扩展",
        "本地配置 · 管理 YAML 和 JavaScript 覆写",
    ),
    entry(
        "report",
        "测速报告",
        Icon::Gauge,
        "扩展",
        "本机分析 · 汇总当前会话的延迟和失败节点",
    ),
    entry(
        "extensions",
        "扩展中心",
        Icon::Puzzle,
        "应用",
        "浏览扩展并管理侧栏快捷入口",
    ),
    entry(
        "settings",
        "设置与备份",
        Icon::Settings,
        "应用",
        "外观、启动与备份恢复",
    ),
];
const ADD: Entry = entry("import", "添加订阅", Icon::Rss, "操作", "粘贴远程订阅链接");
fn page(id: &str) -> Entry {
    PAGES
        .iter()
        .copied()
        .find(|e| e.id == id)
        .unwrap_or(PAGES[0])
}
fn results(query: &str) -> Vec<Entry> {
    let q = query.trim().to_lowercase();
    PAGES
        .iter()
        .copied()
        .chain([ADD])
        .filter(|e| {
            q.split_whitespace().all(|part| {
                e.label.to_lowercase().contains(part)
                    || e.id.contains(part)
                    || e.description.to_lowercase().contains(part)
            })
        })
        .collect()
}
impl Desktop {
    pub fn navigate(&mut self, id: &str) {
        if matches!(self.form, Some(forms::Form::Tool { .. })) {
            self.model.error = Some("请先保存或取消编辑".into());
            return;
        }
        self.palette = false;
        self.detail = None;
        self.form = None;
        self.model.tools.clear();
        self.page = page(id).id;
        if !matches!(
            self.page,
            "overview" | "proxies" | "profiles" | "extensions" | "report"
        ) {
            self.model.tools.open(self.page);
        }
    }
    pub fn go(&mut self, id: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.search.update(cx, |s, cx| s.set_value("", window, cx));
        self.query.clear();
        self.root_focus.focus(window, cx);
        if id == ADD.id {
            self.navigate("profiles");
            self.edit_profile(None, window, cx);
        } else {
            self.navigate(id);
        }
        cx.notify();
    }
    fn open_palette(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.form.is_some() {
            return;
        }
        self.highlight = 0;
        self.palette = true;
        self.quick.update(cx, |s, cx| {
            s.set_value("", window, cx);
            s.focus(window, cx)
        });
        cx.notify();
    }
    pub fn key(&mut self, e: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let k = &e.keystroke;
        if self.model.state.elevation_prompt {
            if k.key == "escape" {
                send(&Command::Elevation { confirm: false });
            }
            cx.stop_propagation();
            return;
        }
        let cmd = k.modifiers.control || k.modifiers.platform;
        match k.key.as_str() {
            "k" if cmd => self.open_palette(window, cx),
            "f1" => self.open_palette(window, cx),
            "escape" if !self.model.tools.saving => {
                if self.palette {
                    self.palette = false;
                } else if self.form.take().is_none() && self.detail.take().is_none() {
                    self.search.update(cx, |s, cx| s.set_value("", window, cx));
                }
                self.model.error = None;
                self.root_focus.focus(window, cx);
            }
            "down" | "up" | "enter" if self.palette => {
                let matches = results(&self.quick.read(cx).value().to_string());
                if !matches.is_empty() {
                    self.highlight = match k.key.as_str() {
                        "down" => (self.highlight + 1) % matches.len(),
                        "up" => (self.highlight + matches.len() - 1) % matches.len(),
                        _ => {
                            if let Some(r) = matches.get(self.highlight) {
                                self.go(r.id, window, cx);
                            }
                            0
                        }
                    };
                }
            }
            "f" if cmd
                && self.form.is_none()
                && self.detail.is_none()
                && !self.palette
                && !matches!(self.page, "overview" | "extensions" | "report") =>
            {
                self.search.update(cx, |s, cx| s.focus(window, cx))
            }
            "b" if cmd && self.form.is_none() => self.collapsed = !self.collapsed,
            _ => return,
        }
        cx.stop_propagation();
        cx.notify();
    }
    pub fn palette_view(&self, cx: &mut Context<Self>) -> Div {
        let matches = results(&self.quick.read(cx).value().to_string());
        let start = self.highlight.saturating_sub(5);
        column()
            .gap_2()
            .child(Input::new(&self.quick).cleanable(true))
            .child(label(
                cx,
                format!(
                    "{} 个结果     ↑ ↓ 选择     Enter 打开     Esc 返回",
                    matches.len()
                ),
            ))
            .children(
                matches
                    .into_iter()
                    .enumerate()
                    .skip(start)
                    .take(6)
                    .map(|(i, e)| {
                        let hover = tone(cx, 0xe9eef2, 0x343b46);
                        row()
                            .id(("result", i))
                            .h(px(46.))
                            .px_3()
                            .rounded_lg()
                            .cursor_pointer()
                            .hover(move |s| s.bg(hover))
                            .when(i == self.highlight, |d| {
                                d.bg(wash(cx)).text_color(accent(cx))
                            })
                            .child(e.icon)
                            .child(e.label)
                            .child(label(cx, e.description).flex_1())
                            .child(Icon::ChevronRight)
                            .on_click(cx.listener(move |this, _, w, cx| this.go(e.id, w, cx)))
                    }),
            )
    }
    fn nav_item(&self, e: Entry, cx: &mut Context<Self>) -> impl IntoElement {
        let active = self.page == e.id;
        let hover = tone(cx, 0xdbe6f8, 0x2a303a);
        row()
            .id(e.id)
            .h(px(31.))
            .flex_shrink_0()
            .px_3()
            .rounded_full()
            .text_color(tone(cx, 0x475673, 0xb3c1d6))
            .text_size(fonts(cx).control)
            .cursor_pointer()
            .when(active, |d| {
                d.bg(surface(cx))
                    .shadow_sm()
                    .text_color(accent(cx))
                    .font_weight(FontWeight::SEMIBOLD)
            })
            .when(!active, |d| d.hover(move |s| s.bg(hover)))
            .child(div().text_base().child(e.icon))
            .when(!self.collapsed, |d| {
                d.child(div().flex_1().truncate().child(e.label))
                    .when(e.id == "profiles", |d| {
                        d.child(subtitle(cx, self.model.state.profiles.len().to_string()))
                    })
            })
            .on_click(cx.listener(move |this, _, w, cx| this.go(e.id, w, cx)))
    }
    pub fn sidebar(&self, window: &Window, cx: &mut Context<Self>) -> Div {
        let mut items = column()
            .gap(px(1.))
            .id("rail")
            .flex_1()
            .min_h_0()
            .overflow_y_scroll();
        let mut last = "";
        for e in PAGES.iter().copied().filter(|e| e.section != "应用") {
            if self.model.state.advanced_mode == Some(false)
                && matches!(
                    e.id,
                    "logs" | "traffic" | "dns" | "rules" | "resources" | "kernel" | "override"
                )
                && self.page != e.id
            {
                continue;
            }
            if e.section == "扩展" && !self.pinned(e.id) {
                continue;
            }
            if last != e.section && !self.collapsed {
                items = items.child(
                    label(cx, e.section)
                        .text_size(fonts(cx).meta)
                        .pl_3()
                        .pt_1()
                        .h(px(25.))
                        .flex_shrink_0(),
                );
                last = e.section;
            }
            items = items.child(self.nav_item(e, cx));
        }
        column()
            .w(px(if self.collapsed { 62. } else { 171. }))
            .flex_shrink_0()
            .h_full()
            .pl_3()
            .gap_2()
            .pb_2()
            .when(cfg!(target_os = "macos") && !window.is_fullscreen(), |d| {
                d.child(div().h(px(40.)).flex_shrink_0())
            })
            .child(
                row()
                    .h(px(56.))
                    .gap_2()
                    .pl_1()
                    .flex_shrink_0()
                    .child(
                        div().w(px(40.)).h_full().child(
                            self.brand_drag.render(
                                "brand-drag",
                                row().size_full().child(
                                    svg()
                                        .data(include_bytes!("brand.svg"))
                                        .size(px(40.))
                                        .text_color(tone(cx, 0x1b2842, 0xe7efff)),
                                ),
                            ),
                        ),
                    )
                    .when(!self.collapsed, |d| {
                        d.child(
                            column()
                                .gap_0()
                                .flex_1()
                                .child(
                                    heading(cx, "PP Clash")
                                        .text_size(fonts(cx).subtitle)
                                        .font_weight(FontWeight::BOLD),
                                )
                                .when_some(self.model.state.app_version.clone(), |d, version| {
                                    let hover = wash(cx);
                                    d.child(
                                        row()
                                            .id("app-version")
                                            .role(Role::Button)
                                            .aria_label("检查更新")
                                            .cursor_pointer()
                                            .rounded_full()
                                            .gap_1()
                                            .h(px(20.))
                                            .px_1()
                                            .self_start()
                                            .hover(move |s| s.bg(hover))
                                            .child(subtitle(cx, version))
                                            .when(self.model.state.update_available, |d| {
                                                d.child(dot(accent(cx)))
                                            })
                                            .on_click(|_, _, _| {
                                                send(&Command::Open {
                                                    page: "update".into(),
                                                })
                                            }),
                                    )
                                }),
                        )
                    }),
            )
            .child(items)
            .child(
                column()
                    .gap_1()
                    .pt_2()
                    .border_t_1()
                    .border_color(line(cx))
                    .child(self.nav_item(page("extensions"), cx))
                    .child(
                        row()
                            .gap_0()
                            .child(div().flex_1().child(self.nav_item(page("settings"), cx)))
                            .when(!self.collapsed, |d| {
                                d.child(
                                    pill("quit")
                                        .ghost()
                                        .icon(Icon::LogOut)
                                        .tooltip("退出 PP Clash")
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            if this.form.is_some() {
                                                return;
                                            }
                                            this.form = Some(forms::Form::Confirm {
                                                title: "退出 PP Clash？".into(),
                                                note: "退出将停止当前连接。".into(),
                                                action: Command::Quit,
                                            });
                                            this.palette = false;
                                            cx.notify()
                                        })),
                                )
                            }),
                    ),
            )
    }
    pub fn header(&self, window: &Window, cx: &mut Context<Self>) -> Div {
        let e = page(self.page);
        let hover = tone(cx, 0xe4e9ef, 0x2a303a);
        let compact = window.viewport_size().width < px(990.);
        let bar = row()
            .gap_2()
            .h(px(60.))
            .pr_3()
            .pl_3()
            .when(
                cfg!(target_os = "macos") && self.collapsed && !window.is_fullscreen(),
                |d| d.pl(px(38.)),
            )
            .flex_shrink_0()
            .child(
                row()
                    .id("collapse")
                    .p_2()
                    .rounded_md()
                    .cursor_pointer()
                    .hover(move |s| s.bg(hover))
                    .child(Icon::PanelLeft)
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.collapsed = !this.collapsed;
                        cx.notify()
                    })),
            )
            .child(
                div().flex_1().min_w_0().h_full().child(
                    self.toolbar_drag.render(
                        "toolbar-drag",
                        row()
                            .size_full()
                            .child(heading(cx, e.label).text_size(fonts(cx).page)),
                    ),
                ),
            )
            .child(
                row()
                    .id("palette")
                    .px_3()
                    .h(px(32.))
                    .rounded_full()
                    .text_color(tone(cx, MUTED, 0xa5b1c6))
                    .bg(surface(cx))
                    .border_1()
                    .border_color(line(cx))
                    .cursor_pointer()
                    .hover(move |s| s.bg(hover))
                    .child(Icon::Search)
                    .when(!compact, |d| {
                        d.child(subtitle(cx, "快速查找")).child(
                            label(
                                cx,
                                if cfg!(target_os = "macos") {
                                    "⌘ K"
                                } else {
                                    "Ctrl K"
                                },
                            )
                            .text_size(fonts(cx).meta),
                        )
                    })
                    .on_click(cx.listener(|this, _, w, cx| this.open_palette(w, cx))),
            )
            .child(self.modes(cx));
        #[cfg(target_os = "windows")]
        let bar = bar.when(!window.is_fullscreen(), |d| {
            d.child(chrome::controls(window, cx))
        });
        bar
    }
    pub fn footer(&self, message: Option<&String>, cx: &mut Context<Self>) -> Div {
        let m = &self.model;
        let live = m.state.phase == AppStatus::Running;
        row()
            .px_5()
            .h(px(34.))
            .flex_shrink_0()
            .text_size(fonts(cx).control)
            .gap_2()
            .child(div().size(px(7.)).rounded_full().bg(if live {
                success(cx)
            } else {
                rgb(MUTED)
            }))
            .child(subtitle(
                cx,
                if live {
                    format!("已连接   ·   端口 {}", m.state.mixed_port)
                } else {
                    "未连接".into()
                },
            ))
            .child(
                label(cx, message.cloned().unwrap_or_default())
                    .min_w_0()
                    .flex_1(),
            )
            .when_some(m.job.as_ref().filter(|_| m.testing()), |d, j| {
                d.child(label(cx, format!("测速 {}/{}", j.completed(), j.total())))
            })
            .when(self.page == "overview", |d| {
                d.child(
                    action(cx, "restart", "重启内核", Command::Restart)
                        .icon(Icon::RotateCw)
                        .ghost()
                        .disabled(!live || m.state.busy),
                )
                .child(
                    link(cx, "diagnostics", "连接诊断", "overview")
                        .icon(Icon::Stethoscope)
                        .ghost(),
                )
            })
            .when(self.page != "overview", |d| {
                d.child(Icon::ArrowDown)
                    .child(subtitle(cx, rate(m.down)))
                    .child(Icon::ArrowUp)
                    .child(subtitle(cx, rate(m.up)))
            })
    }
    fn pinned(&self, id: &str) -> bool {
        !self.model.state.hidden_extensions.iter().any(|v| v == id)
    }
    pub fn extensions(&self, cx: &mut Context<Self>) -> Div {
        column()
            .flex_1()
            .min_h_0()
            .child(
                row()
                    .child(Icon::Blocks)
                    .child(heading(cx, "内置扩展"))
                    .child(label(cx, "取消固定只隐藏侧栏入口")),
            )
            .child(
                column()
                    .id("catalog")
                    .min_h_0()
                    .overflow_y_scroll()
                    .children(
                        PAGES
                            .iter()
                            .copied()
                            .filter(|e| e.section == "扩展")
                            .enumerate()
                            .map(|(i, e)| {
                                let pinned = self.pinned(e.id);
                                let color = match e.id {
                                    "override" => tone(cx, 0x8454cc, 0xc6a1ff),
                                    "report" => success(cx),
                                    _ => accent(cx),
                                };
                                panel(cx).flex_shrink_0().p_4().child(
                                    row()
                                        .child(
                                            row()
                                                .size(px(42.))
                                                .rounded_lg()
                                                .justify_center()
                                                .bg(color.opacity(0.12))
                                                .text_color(color)
                                                .text_xl()
                                                .child(e.icon),
                                        )
                                        .child(
                                            column()
                                                .gap_1()
                                                .flex_1()
                                                .child(heading(cx, e.label))
                                                .child(label(cx, e.description)),
                                        )
                                        .child(
                                            action(
                                                cx,
                                                ("pin-addon", i),
                                                if pinned {
                                                    "取消固定"
                                                } else {
                                                    "固定到侧栏"
                                                },
                                                Command::PinExtension {
                                                    id: e.id.into(),
                                                    pinned: !pinned,
                                                },
                                            )
                                            .ghost()
                                            .icon(if pinned { Icon::PinOff } else { Icon::Pin }),
                                        )
                                        .child(
                                            soft(cx, ("launch", i), accent(cx))
                                                .caption(cx, "打开")
                                                .icon(Icon::ArrowUpRight)
                                                .on_click(cx.listener(move |this, _, w, cx| {
                                                    this.go(e.id, w, cx)
                                                })),
                                        ),
                                )
                            }),
                    ),
            )
    }
    pub fn report(&self, cx: &mut Context<Self>) -> Div {
        let m = &self.model;
        let Some(summary) = m.summary() else {
            return panel(cx).child("暂无测速结果").child(
                pill("go-nodes")
                    .caption(cx, "前往代理节点")
                    .on_click(cx.listener(|this, _, w, cx| this.go("proxies", w, cx))),
            );
        };
        let retry = summary.failed.len();
        let failed = summary.failed;
        column()
            .flex_1()
            .min_h_0()
            .child(
                panel(cx)
                    .child(
                        row()
                            .child(Icon::Gauge)
                            .child(div().flex_1().truncate().child(m.job_group.clone()))
                            .child(
                                pill("retry")
                                    .caption(cx, "重测未响应节点")
                                    .disabled(
                                        retry == 0
                                            || m.testing()
                                            || m.state.busy
                                            || m.state.phase != AppStatus::Running,
                                    )
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        for cmd in this.model.retry() {
                                            send(&cmd);
                                        }
                                        cx.notify();
                                    })),
                            ),
                    )
                    .child(
                        row()
                            .justify_between()
                            .child(format!("已响应  {}", summary.ok))
                            .child(format!("未响应  {retry}"))
                            .child(format!(
                                "延迟中位数  {}",
                                summary
                                    .median
                                    .map(|v| format!("{v} ms"))
                                    .unwrap_or("—".into())
                            )),
                    ),
            )
            .child(label(cx, "未响应节点"))
            .child(
                uniform_list(
                    "failed",
                    retry,
                    cx.processor(move |_: &mut Self, range: std::ops::Range<usize>, _, cx| {
                        range
                            .map(|i| {
                                row()
                                    .w_full()
                                    .h(px(38.))
                                    .px_3()
                                    .bg(surface(cx))
                                    .child(Icon::CircleAlert)
                                    .child(div().truncate().child(failed[i].clone()))
                            })
                            .collect::<Vec<_>>()
                    }),
                )
                .flex_1(),
            )
    }
}
#[cfg(test)]
mod tests {
    use super::{page, results, PAGES};
    #[test]
    fn catalog_keys_and_search() {
        for e in PAGES {
            assert_eq!(page(e.id).label, e.label);
            assert_eq!(PAGES.iter().filter(|v| v.id == e.id).count(), 1);
        }
        assert_eq!(results("dNs")[0].id, "dns");
        assert_eq!(results("订阅 添加")[0].id, "import");
        assert!(results("不存在的操作").is_empty());
    }
}
