use super::{views::*, *};
use gpui_kit::component::{button::ButtonVariants, switch::Switch, Disableable};
use std::time::{Duration, Instant};

pub enum Form {
    Strategy,
    Profile {
        id: Option<String>,
        field: Entity<InputState>,
        proxy: bool,
        hours: Option<u32>,
        revision: Option<String>,
        replacement: Option<Entity<InputState>>,
        relink: bool,
        pending: Option<(u64, Instant)>,
        error: Option<String>,
    },
    Confirm {
        title: String,
        note: String,
        action: Command,
    },
    Tool {
        title: String,
        key: String,
        field: Entity<TextareaState>,
    },
}
impl Desktop {
    pub fn profile_response(&mut self, request: u64, message: Option<String>) {
        if let Some(Form::Profile { pending, error, .. }) = self.form.as_mut() {
            if pending.is_some_and(|(id, _)| id == request) {
                *pending = None;
                if message.is_none() {
                    self.form = None;
                } else {
                    *error = message;
                }
            }
        }
    }
    pub fn expire_profile_request(&mut self) {
        if let Some(Form::Profile {
            pending: Some((id, at)),
            ..
        }) = self.form.as_ref()
        {
            if at.elapsed() > Duration::from_secs(90) {
                self.profile_response(*id, Some("响应超时，请确认订阅列表再重试".into()));
            }
        }
    }
    pub fn search_box(&self) -> Div {
        div().flex_1().min_w_0().child(
            Input::new(&self.search)
                .prefix(gpui_kit::assets::IconName::Search)
                .cleanable(true),
        )
    }
    pub fn edit_profile(
        &mut self,
        id: Option<String>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let profile = self
            .model
            .state
            .profiles
            .iter()
            .find(|p| Some(&p.id) == id.as_ref());
        let name = profile.map(|p| p.name.clone()).unwrap_or_default();
        let field = cx.new(|cx| {
            InputState::new(window, cx)
                .default_value(name)
                .placeholder(if id.is_some() {
                    "订阅名称"
                } else {
                    "粘贴订阅链接"
                })
                .masked(id.is_none())
        });
        field.update(cx, |input, cx| input.focus(window, cx));
        let replacement = profile
            .filter(|p| matches!(p.source_type.as_deref(), None | Some("url")))
            .map(|_| {
                cx.new(|cx| {
                    InputState::new(window, cx)
                        .masked(true)
                        .placeholder("粘贴新链接，留空保留原地址")
                })
            });
        self.form = Some(Form::Profile {
            revision: profile.and_then(|p| p.revision.clone()),
            replacement,
            relink: false,
            pending: None,
            error: None,
            id,
            field,
            proxy: profile.is_some_and(|p| p.use_proxy),
            hours: profile.and_then(|p| p.auto_update_hours),
        });
        cx.notify();
    }
    pub fn submit(&mut self, cx: &mut Context<Self>) {
        let Some(mut form) = self.form.take() else {
            return;
        };
        match &mut form {
            Form::Strategy => (),
            Form::Confirm { action, .. } => match action {
                Command::Tool { key, .. } => self.model.tools.fetch(key.clone()),
                cmd => send(cmd),
            },
            Form::Profile {
                id,
                field,
                proxy,
                hours,
                revision,
                replacement,
                relink,
                pending,
                error,
            } => {
                if pending.is_some() {
                    self.form = Some(form);
                    return;
                }
                let value = field.read(cx).value().to_string();
                if value.trim().is_empty() {
                    self.form = Some(form);
                    self.model.error = Some("请先填写内容".into());
                    cx.notify();
                    return;
                }
                self.profile_request += 1;
                let request = self.profile_request;
                *pending = Some((request, Instant::now()));
                *error = None;
                match id {
                    Some(id) => send(&Command::EditProfile {
                        request,
                        revision: revision.clone(),
                        relink: *relink,
                        replacement: replacement
                            .as_ref()
                            .map(|v| v.read(cx).value().trim().to_string())
                            .filter(|s| !s.is_empty()),
                        id: id.clone(),
                        name: value.trim().into(),
                        proxy: *proxy,
                        hours: *hours,
                    }),
                    None => send(&Command::Import {
                        request,
                        url: value.trim().into(),
                        proxy: *proxy,
                    }),
                }
                self.form = Some(form);
            }
            Form::Tool { key, field, .. } => {
                let value = field.read(cx).value().to_string();
                if value.trim().is_empty() {
                    self.form = Some(form);
                    self.model.error = Some("请先填写内容".into());
                    cx.notify();
                    return;
                }
                self.model.tools.saving = true;
                self.model.tools.fetch(Some(format!("{key}{value}")));
                self.form = Some(form);
            }
        }
        self.model.error = None;
        cx.notify();
    }
    pub fn form_view(&self, form: &Form, cx: &mut Context<Self>) -> Div {
        let mut body = panel(cx).gap_4();
        let mut disabled = self.model.state.busy || self.model.tools.pending.is_some();
        let mut submit = "保存";
        match form {
            Form::Strategy => return self.strategy(cx),
            Form::Confirm { title, note, .. } => {
                submit = "确认";
                body = body
                    .child(heading(cx, title.clone()).text_size(fonts(cx).subtitle))
                    .child(div().child(note.clone()));
            }
            Form::Tool { title, field, .. } => {
                body = body
                    .child(div().truncate().child(title.clone()))
                    .when(self.page == "override", |d| {
                        d.child(label(cx, "首行为名称，从第二行开始输入内容"))
                    })
                    .child(Textarea::new(field).disabled(self.model.tools.saving))
                    .when_some(self.model.tools.error.as_ref(), |d, msg| {
                        d.child(label(cx, msg.clone()).text_color(tone(cx, 0xa03629, 0xf6ad95)))
                    });
            }
            Form::Profile {
                id,
                field,
                proxy,
                hours,
                revision,
                replacement,
                relink,
                pending,
                error,
            } => {
                let s = &self.model.state;
                let profile = s.profiles.iter().position(|p| Some(&p.id) == id.as_ref());
                if id.is_none() {
                    submit = "导入订阅";
                }
                disabled |= pending.is_some();
                if pending.is_some() {
                    submit = if id.is_none() {
                        "正在导入…"
                    } else {
                        "正在保存…"
                    };
                }
                let source = profile.map(|i| &s.profiles[i]);
                let stale = id.is_some() && source.is_none_or(|p| p.revision != *revision);
                disabled |= stale || source.is_some_and(|p| s.refreshing.contains(&p.id));
                body = body
                    .gap_3()
                    .child(
                        heading(
                            cx,
                            if id.is_none() {
                                "添加远程订阅"
                            } else {
                                "编辑订阅"
                            },
                        )
                        .text_size(fonts(cx).subtitle),
                    )
                    .child(label(
                        cx,
                        if id.is_none() {
                            "订阅链接"
                        } else {
                            "订阅名称"
                        },
                    ))
                    .child(Input::new(field).disabled(disabled).cleanable(true));
                if let Some(p) = source {
                    let kind = match p.source_type.as_deref() {
                        Some("file") => "本地文件",
                        Some("collection") => "订阅组合",
                        Some("substore") => "Sub-Store",
                        _ => "订阅来源",
                    };
                    body = body.child(
                        row()
                            .child(label(cx, kind))
                            .child(
                                div()
                                    .flex_1()
                                    .truncate()
                                    .child(p.source_label.clone().unwrap_or_default()),
                            )
                            .when(p.source_type.as_deref() == Some("file"), |d| {
                                d.child(
                                    Switch::new("relink")
                                        .checked(*relink)
                                        .accessibility_label("保存时选择新文件")
                                        .color(rgb(0x3866ed))
                                        .disabled(disabled)
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            if let Some(Form::Profile { relink, .. }) =
                                                &mut this.form
                                            {
                                                *relink = !*relink;
                                            }
                                            cx.notify();
                                        })),
                                )
                                .child(subtitle(cx, "保存时更换文件"))
                            }),
                    );
                }
                if let Some(input) = replacement {
                    body = body.child(Input::new(input).disabled(disabled).cleanable(true));
                }
                if id.is_none() || replacement.is_some() {
                    body = body.child(
                        row().child(div().flex_1().child("通过本机代理更新")).child(
                            Switch::new("use-proxy")
                                .accessibility_label("通过本机代理更新")
                                .color(rgb(0x3866ed))
                                .checked(*proxy)
                                .disabled(disabled)
                                .on_click(cx.listener(|this, _, _, cx| {
                                    if let Some(Form::Profile { proxy, .. }) = &mut this.form {
                                        *proxy = !*proxy;
                                    }
                                    cx.notify();
                                })),
                        ),
                    );
                }
                if stale && pending.is_none() {
                    body = body.child(label(cx, "订阅已变化，请重新打开编辑"));
                }
                if let Some(message) = error {
                    body = body.child(
                        div()
                            .text_size(fonts(cx).label)
                            .text_color(tone(cx, 0xb52b42, 0xff8995))
                            .child(message.clone()),
                    );
                }
                if let Some(i) = profile {
                    let p = &s.profiles[i];
                    disabled |= s.refreshing.contains(&p.id);
                    let id = p.id.clone();
                    let active = s.active_id.as_ref() == Some(&id);
                    let name = p.name.clone();
                    let interval = hours
                        .map(|h| h.to_string())
                        .unwrap_or_else(|| "auto".into());
                    let owner = cx.entity().downgrade();
                    let follow = p.update_interval_hours.unwrap_or(24.);
                    let title = match hours {
                        None => format!("跟随订阅 · {follow} 小时"),
                        Some(0) => "自动更新已关闭".into(),
                        Some(v) => format!("每 {v} 小时更新"),
                    };
                    body = body
                        .child(row().child(label(cx, title).flex_1()).child(segments(
                            cx,
                            &interval,
                            [
                                ("auto", "跟随"),
                                ("6", "6h"),
                                ("12", "12h"),
                                ("24", "24h"),
                                ("48", "48h"),
                                ("0", "关闭"),
                            ],
                            !disabled,
                            move |choice, cx| {
                                let _ = owner.update(cx, |this, cx| {
                                    if let Some(Form::Profile { hours, .. }) = &mut this.form {
                                        *hours = choice.parse().ok();
                                    }
                                    cx.notify();
                                });
                            },
                        )))
                        .child(
                            row()
                                .child(
                                    action(
                                        cx,
                                        "up",
                                        "上移",
                                        Command::MoveProfile {
                                            id: id.clone(),
                                            direction: -1,
                                        },
                                    )
                                    .disabled(disabled || i == 0),
                                )
                                .child(
                                    action(
                                        cx,
                                        "down",
                                        "下移",
                                        Command::MoveProfile {
                                            id: id.clone(),
                                            direction: 1,
                                        },
                                    )
                                    .disabled(disabled || i + 1 == s.profiles.len()),
                                )
                                .child(div().flex_1())
                                .child(
                                    pill("delete")
                                        .caption(cx, "删除订阅")
                                        .disabled(disabled)
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            this.form = Some(Form::Confirm {
                                                title: format!("删除订阅「{name}」？"),
                                                note: if active {
                                                    "该订阅正在使用，删除后将断开连接。"
                                                } else {
                                                    "将从本机移除此订阅和关联节点选择。"
                                                }
                                                .into(),
                                                action: Command::RemoveProfile { id: id.clone() },
                                            });
                                            cx.notify();
                                        })),
                                ),
                        );
                } else if id.is_some() {
                    disabled = true;
                }
            }
        }
        body.child(
            row()
                .justify_end()
                .child(
                    pill("back")
                        .caption(cx, "取消")
                        .disabled(self.model.tools.saving)
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.form = None;
                            this.model.error = None;
                            cx.notify();
                        })),
                )
                .child(
                    pill("save")
                        .primary()
                        .caption(cx, submit)
                        .disabled(disabled)
                        .on_click(cx.listener(|this, _, _, cx| this.submit(cx))),
                ),
        )
    }
}
