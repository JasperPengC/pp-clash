use super::{views::*, *};
use gpui_kit::component::{button::ButtonVariants, Disableable};
use ppclash_core::ToolRow;
use std::time::{Duration, Instant};
#[derive(Default)]
pub struct Tools {
    page: &'static str,
    request: u64,
    rows: Vec<ToolRow>,
    pub error: Option<String>,
    pub pending: Option<Instant>,
    pub saving: bool,
    last: Option<Instant>,
}
impl Tools {
    pub fn clear(&mut self) {
        let request = self.request + 1;
        *self = Self {
            request,
            ..Self::default()
        };
    }
    pub fn open(&mut self, page: &'static str) {
        self.clear();
        self.page = page;
        self.fetch(None);
    }
    pub fn fetch(&mut self, key: Option<String>) {
        if self.pending.is_some() {
            return;
        }
        self.request += 1;
        self.pending = Some(Instant::now());
        self.error = None;
        send(&Command::Tool {
            page: self.page.into(),
            request: self.request,
            key,
        });
    }
    pub fn tick(&mut self) {
        if self
            .pending
            .is_some_and(|at| at.elapsed() > Duration::from_secs(45))
        {
            self.request += 1;
            self.pending = None;
            self.error = Some("响应超时，请刷新确认操作结果".into());
        }
        if matches!(self.page, "connections" | "traffic" | "logs")
            && self
                .last
                .is_some_and(|at| at.elapsed() >= Duration::from_secs(2))
        {
            self.fetch(None);
        }
    }
    pub fn accept(
        &mut self,
        page: String,
        request: u64,
        rows: Vec<ToolRow>,
        error: Option<String>,
    ) {
        if request == self.request && page == self.page {
            if error.is_none() {
                self.rows = rows;
            }
            self.error = error;
            self.pending = None;
            self.last = Some(Instant::now());
        }
    }
}
impl Desktop {
    fn appearance_controls(&self, key: &str, cx: &mut Context<Self>) -> Div {
        let s = &self.model.state;
        let (value, choices) = if key == "size" {
            (
                &s.text_size,
                [("standard", "标准"), ("larger", "较大"), ("large", "大")],
            )
        } else {
            (
                &s.theme,
                [("system", "系统"), ("light", "浅色"), ("dark", "深色")],
            )
        };
        let owner = cx.entity().downgrade();
        let key = key.to_string();
        segments(
            cx,
            value,
            choices,
            !s.busy && self.model.tools.pending.is_none(),
            move |choice, cx| {
                let _ = owner.update(cx, |this, cx| {
                    this.model.tools.fetch(Some(format!("{key}:{choice}")));
                    cx.notify();
                });
            },
        )
    }
    pub fn tool_view(&self, cx: &mut Context<Self>) -> Div {
        let tools = &self.model.tools;
        let indices: Vec<_> = tools
            .rows
            .iter()
            .enumerate()
            .filter(|(_, r)| {
                self.query.is_empty()
                    || r.title.to_lowercase().contains(&self.query)
                    || r.detail.to_lowercase().contains(&self.query)
            })
            .map(|(i, _)| i)
            .collect();
        let loading = tools.pending.is_some();
        let status = tools.error.clone().unwrap_or_else(|| {
            if loading {
                "正在读取…".into()
            } else if tools.rows.is_empty() {
                "暂无数据".into()
            } else {
                format!("共 {} 项", indices.len())
            }
        });
        column()
            .flex_1()
            .min_h_0()
            .child(
                row()
                    .child(label(cx, status).min_w_0())
                    .child(self.search_box())
                    .child(
                        pill("reload")
                            .ghost()
                            .icon(gpui_kit::assets::IconName::RefreshCw)
                            .caption(cx, "刷新")
                            .disabled(loading)
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.model.tools.fetch(None);
                                cx.notify()
                            })),
                    )
                    .child(link(cx, "more", "完整管理", tools.page)),
            )
            .child({
                let entries = entries(tools.page, &tools.rows, indices);
                uniform_list(
                    tools.page,
                    entries.len(),
                    cx.processor(move |this, range: std::ops::Range<usize>, _, cx| {
                        range
                            .map(|i| match entries[i] {
                                Entry::Heading(section) => section.header(cx),
                                Entry::Row(index) => {
                                    let first =
                                        i == 0 || matches!(entries[i - 1], Entry::Heading(_));
                                    let last = i + 1 == entries.len()
                                        || matches!(entries[i + 1], Entry::Heading(_));
                                    this.tool_row(index, first, last, cx)
                                }
                            })
                            .collect::<Vec<_>>()
                    }),
                )
                .flex_1()
            })
    }
    fn tool_row(&self, i: usize, first: bool, last: bool, cx: &mut Context<Self>) -> Div {
        let t = &self.model.tools;
        let item = &t.rows[i];
        let content = format!("{}\n{}", item.title, item.detail);
        let appearance =
            t.page == "settings" && matches!(item.key.as_deref(), Some("size" | "theme"));
        let toggle = item.checked.is_some();
        let loading = t.pending.is_some();
        row()
            .w_full()
            .h(px(match t.page {
                "logs" => 36.,
                "settings" => 48.,
                _ => 58.,
            }))
            .when(first, |d| d.rounded_t(px(16.)))
            .when(last, |d| d.rounded_b(px(16.)))
            .px_4()
            .bg(surface(cx))
            .when(!last, |d| d.border_b_1())
            .border_color(tone(cx, 0xe4eaf0, 0x354251))
            .child(
                column()
                    .id(("read", i))
                    .when(!appearance && !(toggle && t.page == "settings"), |d| {
                        d.cursor_pointer()
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.detail = Some(content.clone());
                                cx.notify();
                            }))
                    })
                    .gap_1()
                    .flex_1()
                    .child(
                        div()
                            .truncate()
                            .when(t.page == "settings", |d| d.font_weight(FontWeight::MEDIUM))
                            .child(item.title.clone()),
                    )
                    .when(
                        !item.detail.is_empty() && !(toggle && t.page == "settings") && !appearance,
                        |d| d.child(subtitle(cx, item.detail.clone())),
                    ),
            )
            .when(appearance, |d| {
                d.child(self.appearance_controls(item.key.as_deref().unwrap(), cx))
            })
            .when(toggle, |d| {
                let key = item.key.clone();
                d.child(
                    gpui_kit::component::switch::Switch::new(("preference", i))
                        .color(rgb(0x3866ed))
                        .accessibility_label(item.title.clone())
                        .checked(item.checked.unwrap_or_default())
                        .disabled(loading || self.model.state.busy)
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.model.tools.fetch(key.clone());
                            cx.notify();
                        })),
                )
            })
            .when_some(item.editor.as_ref(), |d, editor| {
                let title = item.title.clone();
                let text = editor.value.clone();
                let key = editor.save.clone();
                let hint = editor.input.clone();
                let multiline = editor.multiline;
                let busy = t.pending.is_some() || self.model.state.busy;
                d.when_some(editor.up.clone(), |d, k| {
                    d.child(
                        pill(("move", i))
                            .caption(cx, "上移")
                            .disabled(busy)
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.model.tools.fetch(Some(k.clone()));
                                cx.notify();
                            })),
                    )
                })
                .when_some(editor.remove.clone(), |d, k| {
                    let name = title.clone();
                    d.child(
                        pill(("remove", i))
                            .caption(cx, "删除")
                            .disabled(busy)
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.form = Some(forms::Form::Confirm {
                                    title: format!("删除「{}」？", name),
                                    note: "将从当前配置中移除，保存后生效。".into(),
                                    action: Command::Tool {
                                        page: this.page.into(),
                                        request: 0,
                                        key: Some(k.clone()),
                                    },
                                });
                                cx.notify();
                            })),
                    )
                })
                .child(
                    pill(("edit", i))
                        .caption(
                            cx,
                            if editor.remove.is_none() {
                                "新建"
                            } else {
                                "编辑"
                            },
                        )
                        .disabled(busy)
                        .on_click(cx.listener(move |this, _, window, cx| {
                            let field = cx.new(|cx| {
                                let input = TextareaState::new(window, cx);
                                let input = if multiline {
                                    input.auto_grow(8, 10)
                                } else {
                                    input
                                };
                                input.placeholder(hint.clone()).default_value(text.clone())
                            });
                            field.update(cx, |input, cx| input.focus(window, cx));
                            this.model.tools.error = None;
                            this.form = Some(forms::Form::Tool {
                                title: title.clone(),
                                key: key.clone(),
                                field,
                            });
                            cx.notify();
                        })),
                )
            })
            .when_some(
                item.button
                    .as_ref()
                    .zip(item.key.as_ref())
                    .filter(|_| !appearance && !toggle),
                |d, (button, key)| {
                    let key = key.clone();
                    let title = item.title.clone();
                    let input = item.input.clone();
                    let confirm = item.confirm.clone();
                    d.child(
                        pill(("operate", i))
                            .caption(cx, button.clone())
                            .disabled(t.pending.is_some() || self.model.state.busy)
                            .on_click(cx.listener(move |this, _, window, cx| {
                                if let Some(note) = &confirm {
                                    this.form = Some(forms::Form::Confirm {
                                        title: title.clone(),
                                        note: note.clone(),
                                        action: Command::Tool {
                                            page: this.model.tools.page.into(),
                                            request: 0,
                                            key: Some(key.clone()),
                                        },
                                    });
                                } else if let Some(hint) = &input {
                                    let field = cx.new(|cx| {
                                        TextareaState::new(window, cx)
                                            .rows(1)
                                            .placeholder(hint.clone())
                                    });
                                    field.update(cx, |input, cx| input.focus(window, cx));
                                    this.form = Some(forms::Form::Tool {
                                        title: title.clone(),
                                        key: key.clone(),
                                        field,
                                    });
                                } else {
                                    this.model.tools.fetch(Some(key.clone()));
                                }
                                cx.notify();
                            })),
                    )
                },
            )
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Section {
    Appearance,
    Network,
    Desktop,
    Data,
    Other,
}
impl Section {
    fn for_key(key: Option<&str>) -> Self {
        match key.unwrap_or_default() {
            "theme" | "size" => Self::Appearance,
            "autoUpdate" | "autoFailover" | "stableRouting" => Self::Network,
            "traySpeed"
            | "closeToTray"
            | "launchAtLogin"
            | "updateCheckOnLaunch"
            | "advancedMode" => Self::Desktop,
            "folder" | "backup" => Self::Data,
            k if k.starts_with("restore:") => Self::Data,
            _ => Self::Other,
        }
    }
    fn header(self, cx: &App) -> Div {
        use gpui_kit::assets::IconName as Icon;
        let (title, icon, color) = match self {
            Self::Appearance => ("界面显示", Icon::Palette, accent(cx)),
            Self::Network => ("订阅与连接", Icon::Network, success(cx)),
            Self::Desktop => ("桌面与启动", Icon::Monitor, tone(cx, 0x8058cb, 0xc6a1ff)),
            Self::Data => ("数据与备份", Icon::Database, tone(cx, 0xc47711, 0xffba68)),
            Self::Other => ("其他", Icon::Settings, accent(cx)),
        };
        row()
            .h(px(48.))
            .gap_2()
            .pl_1()
            .child(
                badge(cx, icon, color)
                    .size(px(27.))
                    .rounded(px(9.))
                    .text_size(px(15.)),
            )
            .child(heading(cx, title))
    }
}
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Entry {
    Heading(Section),
    Row(usize),
}
fn entries(page: &str, rows: &[ToolRow], indices: Vec<usize>) -> Vec<Entry> {
    if page != "settings" {
        return indices.into_iter().map(Entry::Row).collect();
    }
    let mut result = Vec::with_capacity(indices.len() + 5);
    for section in [
        Section::Appearance,
        Section::Network,
        Section::Desktop,
        Section::Data,
        Section::Other,
    ] {
        let mut group = indices
            .iter()
            .copied()
            .filter(|&i| Section::for_key(rows[i].key.as_deref()) == section)
            .peekable();
        if group.peek().is_some() {
            result.push(Entry::Heading(section));
            result.extend(group.map(Entry::Row));
        }
    }
    result
}
#[cfg(test)]
mod tests {
    use super::{entries, Entry, Section, ToolRow, Tools};
    #[test]
    fn search_keeps_restore_indices_and_skips_empty_sections() {
        let rows = ["backup", "future", "size", "restore:old", "restore:new"].map(|key| ToolRow {
            key: Some(key.into()),
            ..Default::default()
        });
        assert_eq!(
            entries("settings", &rows, vec![1, 2, 4]),
            vec![
                Entry::Heading(Section::Appearance),
                Entry::Row(2),
                Entry::Heading(Section::Data),
                Entry::Row(4),
                Entry::Heading(Section::Other),
                Entry::Row(1)
            ]
        );
    }
    #[test]
    fn navigation_ignores_late_reply() {
        let mut t = Tools {
            page: "logs",
            request: 2,
            ..Default::default()
        };
        t.accept("logs".into(), 1, vec![], Some("old".into()));
        assert!(t.error.is_none());
        t.accept("logs".into(), 2, vec![], Some("new".into()));
        assert_eq!(t.error.as_deref(), Some("new"));
        t.clear();
        assert!(t.error.is_none());
    }
}
