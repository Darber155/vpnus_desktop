use super::*;
use iced::widget::column;
use iced::{Padding, color};
use std::collections::{BTreeMap, HashSet};
fn pair(t: &str, sub: &str) -> E<'static> {
    let mut col = column![strong(t, 14., WHITE)].width(Fill).spacing(5);
    if !sub.is_empty() {
        col = col.push(note(sub))
    }
    col.into()
}
fn item<'a>(title: &str, sub: &str, extra: impl Into<E<'a>>) -> E<'a> {
    container(
        row![pair(title, sub), extra.into()]
            .spacing(14)
            .align_y(Center),
    )
    .width(Fill)
    .padding([15, 20])
    .into()
}
fn group(items: Vec<E<'_>>) -> E<'_> {
    let mut content = Column::new();
    for (i, item) in items.into_iter().enumerate() {
        if i > 0 {
            content = content.push(line())
        }
        content = content.push(item)
    }
    card(content, 1)
}
fn dropdown(key: Key, choices: &'static [(Key, Key)], selected: &Value) -> E<'static> {
    let names = choices.iter().map(|p| p.1).collect::<Vec<_>>();
    let sel = lookup(choices, selected);
    pick_list(names, Some(sel), move |s| {
        let k = choices.iter().find(|p| p.1 == s).unwrap_or(&choices[0]).0;
        M::Set(key, json!(k))
    })
    .text_size(14)
    .padding([11, 13])
    .width(Fill)
    .style(|theme, s| pick_list::Style {
        background: color!(0x1d222a).into(),
        border: edge(BORDER, 10.),
        handle_color: MUTED,
        text_color: WHITE,
        ..pick_list::default(theme, s)
    })
    .into()
}
fn millis(d: &Value) -> String {
    ms(d.as_u64())
}
fn stamp(value: &Value, day: bool) -> String {
    use windows_sys::Win32::{
        Foundation::{FILETIME, SYSTEMTIME},
        System::Time::{FileTimeToSystemTime, SystemTimeToTzSpecificLocalTime},
    };
    let Some(seconds) = value.as_u64().filter(|n| *n > 0) else {
        return "—".into();
    };
    let ticks = seconds.saturating_add(11644473600).saturating_mul(10000000);
    let time = FILETIME {
        dwLowDateTime: ticks as u32,
        dwHighDateTime: (ticks >> 32) as u32,
    };
    unsafe {
        let mut utc: SYSTEMTIME = std::mem::zeroed();
        let mut t: SYSTEMTIME = std::mem::zeroed();
        if FileTimeToSystemTime(&time, &mut utc) == 0
            || SystemTimeToTzSpecificLocalTime(std::ptr::null(), &utc, &mut t) == 0
        {
            return "—".into();
        }
        if day {
            format!(
                "{:02}.{:02} в {:02}:{:02}",
                t.wDay, t.wMonth, t.wHour, t.wMinute
            )
        } else {
            format!("{:02}:{:02}:{:02}", t.wHour, t.wMinute, t.wSecond)
        }
    }
}
impl Ui {
    pub fn view(&self, _: window::Id) -> E<'_> {
        let extra: E = match self.page {
            0 if !self.next_version.is_empty() => action(
                &format!("Обновить до {}", self.next_version),
                "save",
                M::Act("updates"),
                true,
            ),
            0 if !val(&self.profile["settings"], "subscriptionUrl").is_empty() => {
                ghost("Обновить подписку", "sync", M::Act("refresh"))
            }
            1 if !list(&self.profile["nodes"]).is_empty() => row![
                act("Подписка", "link", "subscribe"),
                action(
                    if self.inflight > 0 {
                        "Остановить"
                    } else {
                        "Проверить все"
                    },
                    "ping",
                    M::Act("allPing"),
                    true
                )
            ]
            .spacing(9)
            .into(),
            2 if self.draft["mode"] == "perApp" && !yes(&self.st, "proxyOnly") => {
                act("Добавить .exe", "add", "pick")
            }
            4 => row![act("Экспорт", "save", "export"), act("", "trash", "clear")]
                .spacing(8)
                .into(),
            _ => space().into(),
        };
        let body = if self.profile.is_null() {
            card(
                column![
                    strong("Подключение к службе", 18., WHITE),
                    note("Ожидание профиля VpnUs…"),
                    act("Повторить", "sync", "state")
                ]
                .spacing(15),
                25,
            )
        } else {
            match self.page {
                1 => self.servers(),
                2 => self.applications(),
                3 => self.settings(),
                4 => self.journal(),
                _ => self.home(),
            }
        };
        self.shell(body, extra)
    }
    fn home(&self) -> E<'_> {
        let inset = if self.narrow() { 133. } else { 182. };
        let running = self.running();
        let proxy = yes(&self.st, "proxyOnly");
        let retry = yes(&self.st, "retry");
        let state = if !self.connected {
            "Нет связи"
        } else if self.busy == Some("connect") {
            "Подключение…"
        } else if self.busy == Some("disconnect") {
            "Отключение…"
        } else if self.busy == Some("restart") {
            "Перезапуск…"
        } else if retry {
            "Повтор запуска"
        } else if running {
            if proxy {
                "Прокси включён"
            } else {
                "Подключено"
            }
        } else {
            "Отключено"
        };
        let pending = matches!(self.busy, Some("connect" | "disconnect" | "restart"));
        let warning = if !self.connected {
            "Связь со службой потеряна. Состояние неизвестно.".into()
        } else if !val(&self.st, "error").is_empty() {
            val(&self.st, "error")
        } else if proxy {
            "Режим локального прокси. Настройте HTTP/SOCKS5 в приложении.".into()
        } else if !yes(&self.st, "canTun") {
            "Для системного VPN установите службу VpnUs или запустите клиент от администратора."
                .into()
        } else if !list(&self.st["missing"]).is_empty() && running {
            "Загружены не все списки правил. Проверьте раздел «Сеть».".into()
        } else {
            String::new()
        };
        let banner = !warning.is_empty();
        let small = self.compact() || (banner && self.size.height < 760.);
        let h = if small && banner {
            (self.size.height - 490.).clamp(155., 196.)
        } else if small {
            170.
        } else {
            (self.size.height * 0.314).clamp(202., 264.)
        };
        let wave = plots::Hero {
            power: self.power(),
            hover: self.hovered(),
            inset,
            phase: if pending {
                self.clock
                    .duration_since(self.page_time)
                    .as_secs_f32()
                    .fract()
            } else {
                self.ease(self.conn_time, 0.65)
            },
            busy: pending,
        };
        let back = canvas(wave).width(Fill).height(h);
        let dot = mix(SOFT, MINT, self.power());
        let light = container(
            container(space())
                .width(9)
                .height(9)
                .style(move |_| surface(dot, CLEAR, 6.)),
        )
        .center(19)
        .style(move |_| surface(a(dot, 0.12), CLEAR, 10.));
        let mut left = column![
            row![light, strong(state, if small { 27. } else { 31. }, WHITE)]
                .align_y(Center)
                .spacing(10)
        ]
        .spacing(if small { 9 } else { 15 });
        let empty = list(&self.profile["nodes"]).is_empty();
        let caption = if self.busy == Some("connect") {
            if proxy {
                "Запускаем локальный прокси".into()
            } else {
                "Устанавливаем соединение".into()
            }
        } else if running {
            duration(self.st["stats"]["seconds"].as_u64().unwrap_or(0))
        } else if empty {
            "Добавьте сервер для подключения".into()
        } else if retry {
            "Ожидание запуска ядра".into()
        } else if proxy {
            "Режим локального прокси".into()
        } else {
            "VPN не подключён".into()
        };
        left = left.push(
            row![icon("clock", 15., MUTED), label(caption, 14., MUTED)]
                .align_y(Center)
                .spacing(7),
        );
        let node = self.current();
        let name = node.map(|n| val(n, "name")).unwrap_or_default();
        let title = if empty {
            "Добавить подписку".to_string()
        } else if node.is_none() {
            "Автовыбор".into()
        } else {
            crop(&clean(&name), 22)
        };
        let desc = node
            .map(|n| val(n, "type").to_uppercase())
            .unwrap_or("Быстрейший сервер".into());
        let mut server = column![strong(title, 14., WHITE)].spacing(2).width(Fill);
        if !empty {
            server = server.push(label(desc, 10.5, MUTED))
        }
        let flag = if empty {
            icon("add", 21., MINT)
        } else {
            flag(&name)
        };
        let selector = button(
            row![flag, server, icon("chevron", 14., MUTED)]
                .align_y(Center)
                .spacing(11),
        )
        .width(262)
        .padding([10, 13])
        .on_press(if empty {
            M::Act("subscribe")
        } else {
            M::Page(1)
        })
        .style(|_, s| style(s, color!(0x21292d), color!(0x2a373a), color!(0x374245), 12.));
        let left = left.push(gap(if small { 0. } else { 2. })).push(selector);
        let d = h * 0.61;
        let hit = mouse_area(space().width(d).height(d))
            .interaction(mouse::Interaction::Pointer)
            .on_press(M::Toggle)
            .on_enter(M::Hover(true))
            .on_exit(M::Hover(false));
        let front = container(row![left, wide(), hit].height(Fill).align_y(Center))
            .width(Fill)
            .height(h)
            .padding(Padding {
                left: if self.narrow() { 22. } else { 32. },
                right: inset - d / 2.,
                ..Default::default()
            });
        let top = stack![back, front].height(h).width(Fill);
        let settings = &self.profile["settings"];
        let mut route = lookup(&MODES, &settings["mode"]).to_owned();
        if settings["mode"] == "perApp" {
            route = lookup(&SPLITS, &settings["appSplit"]).into();
            if settings["appSplit"] != "allThroughVpn" {
                route += &format!(" · {}", list(&settings["selectedApps"]).len());
            }
        }
        if proxy {
            route = format!("127.0.0.1:{}", settings["localProxyPort"])
        }
        let routing = button(
            container(
                row![
                    icon_tile("route"),
                    strong("Маршрутизация", 14., WHITE),
                    wide(),
                    label(route, 13., MUTED),
                    icon("chevron", 16., MUTED)
                ]
                .spacing(14)
                .align_y(Center),
            )
            .center_y(if small { 56 } else { 72 }),
        )
        .padding([0, 20])
        .width(Fill)
        .style(|_, s| style(s, CARD, PANEL, LINE, 16.))
        .on_press(M::Act("route"));
        let mut result = Column::new().spacing(if small { 11 } else { 18 });
        if banner {
            result = result.push(card(
                row![
                    icon("warn", 17., MINT),
                    label(warning, 13., MUTED).width(Fill),
                    ghost("Подробнее", "chevron", M::Act("help"))
                ]
                .spacing(10)
                .align_y(Center),
                [5, 14],
            ))
        }
        result
            .push(top)
            .push(routing)
            .push(self.stats(small, banner))
            .into()
    }
    fn stats(&self, small: bool, banner: bool) -> E<'_> {
        let d = &self.st["stats"];
        let count = |k: &str| d[k].as_u64().unwrap_or(0);
        let metric = |g: &str, title: &str, v: String, c: Color| {
            let mut line = Row::new().align_y(iced::Alignment::End).spacing(5);
            let mut tokens = v.splitn(2, ' ');
            line = line.push(strong(
                tokens.next().unwrap_or("—"),
                if small { 19. } else { 22. },
                WHITE,
            ));
            if let Some(unit) = tokens.next() {
                line = line.push(container(label(unit, 12., MUTED)).padding([3, 0]))
            }
            column![
                row![icon(g, 14., c), note(title)]
                    .spacing(6)
                    .align_y(Center),
                line
            ]
            .spacing(3)
        };
        let traffic_rows = list(&d["traffic"]);
        let selected = val(&self.profile["settings"], "selectedNode");
        let offline = self.delays.get(&selected);
        let ping = if self.running() {
            millis(&d["ping"])
        } else {
            ms(offline.copied().flatten())
        };
        let heading = row![
            strong("Статистика", 18., WHITE),
            wide(),
            segments(&["Трафик", "Пинг", "Сессия"], self.chart, M::Chart)
        ]
        .align_y(Center);
        let data = match self.chart {
            1 => row![
                metric("ping", "Сейчас", ping, MINT),
                metric("clock", "Средний", millis(&d["avg"]), BLUE),
                metric(
                    "warn",
                    "Потери",
                    d["loss"]
                        .as_u64()
                        .map(|n| format!("{n} %"))
                        .unwrap_or("—".into()),
                    MUTED
                )
            ],
            2 => row![
                metric("down", "Загружено", traffic(count("download"), false), MINT),
                metric("up", "Отправлено", traffic(count("upload"), false), BLUE),
                metric("route", "Соединений", count("active").to_string(), MUTED)
            ],
            _ => row![
                metric("down", "Загрузка", traffic(count("rx"), true), MINT),
                metric("up", "Отдача", traffic(count("tx"), true), BLUE),
                metric("ping", "Пинг", ping, MUTED)
            ],
        }
        .spacing(46);
        let chart_height = if small {
            (self.size.height - 507. - if banner { 55. } else { 0. })
                .clamp(38., if banner { 115. } else { 90. })
        } else {
            (self.size.height * 0.63 - 370. - if banner { 58. } else { 0. }).clamp(48., 230.)
        };
        let mut inner = column![heading, data].spacing(if small { 9 } else { 14 });
        if self.chart == 2 {
            let max = |i: usize| {
                traffic(
                    traffic_rows
                        .iter()
                        .filter_map(|v| v[i].as_u64())
                        .max()
                        .unwrap_or(0),
                    true,
                )
            };
            for (i, t) in ["Пик загрузки за 90 с", "Пик отдачи за 90 с"]
                .into_iter()
                .enumerate()
            {
                inner = inner.push(line()).push(
                    row![label(t, 14., MUTED), wide(), strong(max(i), 15., WHITE)].align_y(Center),
                );
            }
        } else if self.chart == 1 && !self.running() {
            let manual = self.current().is_some();
            let msg = if !manual {
                "Выберите сервер или подключите VPN"
            } else if self.inflight > 0 {
                "Проверка…"
            } else if offline == Some(&None) {
                "Нет ответа"
            } else {
                "Проверка сервера без VPN"
            };
            inner = inner.push(
                container(
                    row![
                        label(msg, 14., MUTED),
                        wide(),
                        if manual {
                            act("Проверить", "ping", "offline")
                        } else {
                            action("Серверы", "servers", M::Page(1), false)
                        }
                    ]
                    .align_y(Center),
                )
                .center_y(chart_height),
            );
        } else {
            let ping = self.chart == 1;
            let plot = plots::Plot {
                values: if ping {
                    list(&d["delays"])
                } else {
                    traffic_rows
                },
                ping,
                appear: self.ease(self.chart_time, 0.4),
                progress: self.ease(self.last_sample, 0.31),
            };
            let labels = if ping {
                ["30 проверок", "20", "10", "Сейчас"]
            } else {
                ["90 с", "60 с", "30 с", "Сейчас"]
            };
            let axis = row![
                label(labels[0], 11., SOFT),
                wide(),
                label(labels[1], 11., SOFT),
                wide(),
                label(labels[2], 11., SOFT),
                wide(),
                label(labels[3], 11., SOFT)
            ];
            inner =
                inner.push(column![canvas(plot).height(chart_height).width(Fill), axis].spacing(5));
        }
        card(inner, if small { [12, 20] } else { [20, 24] })
    }
    fn servers(&self) -> E<'_> {
        let nodes = list(&self.profile["nodes"]);
        if nodes.is_empty() {
            return card(column![icon_tile("globe"),strong("Добавьте первый сервер",19.,WHITE),note("Укажите ссылку на подписку, вставьте список серверов или импортируйте настройки VpnUs 1.x."),
        row![action("Добавить подписку","add",M::Act("subscribe"),true),act("Импорт из 1.x","save","legacy")].spacing(10)].spacing(16),26);
        }
        let q = self.query.trim().to_lowercase();
        let mut found: Vec<_> = nodes
            .iter()
            .filter(|n| {
                ["name", "server", "type"]
                    .iter()
                    .any(|k| val(n, k).to_lowercase().contains(&q))
            })
            .collect();
        found.sort_by_cached_key(|n| {
            (
                if self.by_ping {
                    self.delays
                        .get(&val(n, "tag"))
                        .copied()
                        .flatten()
                        .unwrap_or(u64::MAX)
                } else {
                    0
                },
                clean(&val(n, "name")).to_lowercase(),
            )
        });
        let mut col = column![
            row![
                search("Поиск по названию или адресу", &self.query),
                segments(
                    &["По имени", "По пингу"],
                    self.by_ping as usize,
                    |i| M::ByPing(i == 1)
                )
            ]
            .spacing(15)
            .align_y(Center),
            row![
                note(format!("Серверы · {} из {}", found.len(), nodes.len())),
                wide(),
                note(if self.running() {
                    "Задержка через туннель"
                } else {
                    "Проверка без VPN · TCP / ICMP"
                })
            ]
        ]
        .spacing(16);
        let mut rows = vec![];
        if q.is_empty() {
            rows.push(self.server_row(&json!({"tag":"auto","name":"Автовыбор"})))
        }
        for node in found.iter().take(self.limit) {
            rows.push(self.server_row(node))
        }
        if rows.is_empty() {
            rows.push(item(
                "Ничего не найдено",
                "Попробуйте другое название или адрес.",
                space(),
            ))
        }
        col = col.push(group(rows));
        if found.len() > self.limit {
            col = col.push(action("Показать ещё", "down", M::More, false))
        }
        col.into()
    }
    fn server_row(&self, n: &Value) -> E<'static> {
        let tag = val(n, "tag");
        let name = val(n, "name");
        let auto = tag == "auto";
        let selected = self.profile["settings"]["selectedNode"] == tag;
        let addr = if auto {
            "Самый быстрый доступный сервер".to_owned()
        } else {
            format!("{}:{}", val(n, "server"), n["serverPort"])
        };
        let mut desc = row![
            flag(if auto { "" } else { &name }),
            pair(&crop(&clean(&name), 49), &crop(&addr, 55))
        ]
        .spacing(14)
        .align_y(Center);
        if !auto {
            desc = desc.push(
                container(label(val(n, "type").to_uppercase(), 11.5, MUTED))
                    .padding([4, 8])
                    .style(|_| surface(PANEL, CLEAR, 6.)),
            )
        }
        let mut parts = row![
            button(desc)
                .padding([14, 18])
                .width(Fill)
                .on_press(M::Select(tag.clone()))
                .style(|_, s| style(s, CLEAR, a(WHITE, 0.035), CLEAR, 10.))
        ]
        .align_y(Center);
        if !auto {
            let d = match self.delays.get(&tag) {
                Some(Some(v)) => {
                    label(format!("{v} мс"), 13., if *v < 140 { MINT } else { MUTED }).into()
                }
                Some(None) => E::from(label("Таймаут", 12., RED)),
                None => icon(
                    if self.queue.contains(&tag) {
                        "clock"
                    } else {
                        "ping"
                    },
                    16.,
                    MUTED,
                ),
            };
            parts = parts.push(
                button(container(d).center_x(63).center_y(26))
                    .padding(4)
                    .on_press(M::Ping(tag.clone()))
                    .style(|_, s| style(s, CLEAR, PANEL, CLEAR, 8.)),
            )
        }
        let circle = container(space())
            .center(17)
            .style(move |_| container::Style {
                background: Some((if selected { MINT } else { CLEAR }).into()),
                border: iced::Border {
                    color: if selected { DARK } else { SOFT },
                    width: if selected { 3. } else { 1.5 },
                    radius: 9.into(),
                },
                ..Default::default()
            });
        parts = parts.push(
            button(circle)
                .padding([20, 19])
                .on_press(M::Select(tag))
                .style(|_, s| style(s, CLEAR, PANEL, CLEAR, 9.)),
        );
        container(parts)
            .style(move |_| surface(if selected { a(MINT, 0.07) } else { CLEAR }, CLEAR, 13.))
            .into()
    }
    fn applications(&self) -> E<'_> {
        let s = &self.draft;
        if yes(&self.st, "proxyOnly") {
            return card(column![strong("Локальный прокси",18.,WHITE),label(format!("Укажите HTTP или SOCKS5 по адресу 127.0.0.1:{} в нужной программе. Для маршрутизации по приложениям установите службу VpnUs.",s["localProxyPort"]),14.,MUTED),act("Подробнее","","help")].spacing(14),23);
        }
        let mut rows = vec![item(
            "Маршрутизация",
            "Какой трафик идёт через VPN",
            container(dropdown("mode", &MODES, &s["mode"])).width(285),
        )];
        if s["mode"] == "perApp" {
            let i = SPLITS
                .iter()
                .position(|p| s["appSplit"] == p.0)
                .unwrap_or_default();
            rows.push(item(
                "Через VPN",
                "",
                segments(&SPLITS.map(|p| p.1), i, |j| {
                    M::Set("appSplit", json!(SPLITS[j].0))
                }),
            ))
        }
        let mut col = column![group(rows)].spacing(17);
        if s["mode"] == "perApp" && s["appSplit"] != "allThroughVpn" {
            if s["appSplit"] == "onlySelected" {
                let info = if list(&s["selectedApps"]).is_empty() {
                    "Список пуст. Все приложения используют сеть Windows напрямую."
                } else if yes(&self.st, "appFilter") && !self.dirty {
                    "Фильтр активен · Без TUN. Остальные программы и системный DNS используют сеть Windows."
                } else if yes(&self.st, "filterInstalled") {
                    "Без TUN · Только выбранные .exe идут через VPN. Для дочерних процессов нужны отдельные правила."
                } else {
                    "Без TUN · Для выбранных программ нужны ProxiFyre 2.13.1 и Windows Packet Filter. Системный DNS остаётся прямым."
                };
                if yes(&self.st, "filterInstalled") {
                    col = col.push(note(info));
                } else {
                    col = col.push(
                        row![
                            container(note(info)).width(Fill),
                            act("Установить фильтр", "", "filterDownload")
                        ]
                        .spacing(10)
                        .align_y(Center),
                    );
                }
            }
            let chosen = list(&s["selectedApps"]);
            let selected: HashSet<_> = chosen
                .iter()
                .map(|a| val(a, "path").to_lowercase())
                .collect();
            let all: BTreeMap<_, _> = chosen
                .iter()
                .chain(&self.apps)
                .map(|a| (val(a, "path").to_lowercase(), a))
                .collect();
            let q = self.query.trim().to_lowercase();
            let mut found: Vec<_> = all
                .into_iter()
                .filter(|(p, a)| {
                    let show = match self.app_filter {
                        1 => yes(a, "running"),
                        2 => selected.contains(p),
                        _ => true,
                    };
                    show && (val(a, "name").to_lowercase().contains(&q) || p.contains(&q))
                })
                .collect();
            found.sort_by_cached_key(|(_, a)| val(a, "name").to_lowercase());
            col = col
                .push(
                    row![
                        search("Найти приложение", &self.query),
                        segments(
                            &["Все", "Запущены", "Выбраны"],
                            self.app_filter,
                            M::AppFilter
                        )
                    ]
                    .spacing(13)
                    .align_y(Center),
                )
                .push(row![
                    note(format!(
                        "Выбрано {} · Найдено {}",
                        selected.len(),
                        found.len()
                    )),
                    wide(),
                    note("Перетащите .exe или ярлык в окно")
                ]);
            let mut apps = vec![];
            for (p, app) in found.iter().take(self.limit) {
                let on = selected.contains(p);
                let path = val(app, "path");
                let mut r = row![
                    icon_tile("window"),
                    pair(&crop(&val(app, "name"), 56), &crop(&path, 68))
                ]
                .align_y(Center)
                .spacing(13);
                if yes(app, "running") {
                    r = r.push(label("Запущено", 12., MINT))
                }
                let mark = container(icon("check", 15., if on { DARK } else { BG }))
                    .center(19)
                    .style(move |_| {
                        surface(
                            if on { MINT } else { BG },
                            if on { MINT } else { BORDER },
                            5.,
                        )
                    });
                apps.push(
                    button(r.push(mark))
                        .padding([13, 19])
                        .width(Fill)
                        .style(|_, s| style(s, CLEAR, PANEL, CLEAR, 12.))
                        .on_press(M::App(path))
                        .into(),
                )
            }
            if apps.is_empty() {
                apps.push(item(
                    "Список пуст",
                    "Измените фильтр или добавьте .exe.",
                    space(),
                ))
            }
            col = col.push(group(apps));
            if found.len() > self.limit {
                col = col.push(action("Показать ещё", "down", M::More, false))
            }
        } else if s["mode"] == "selective" {
            let names = [
                "YouTube",
                "Google",
                "Instagram",
                "Facebook",
                "X",
                "TikTok",
                "Telegram",
                "Discord",
                "ChatGPT",
                "Netflix",
                "Spotify",
                "Twitch",
                "Reddit",
                "GitHub",
                "Microsoft",
                "Apple",
                "Steam",
                "Игры",
            ];
            let mut chips = Row::new().spacing(10);
            for (&key, name) in vpnus::RESOURCES.iter().zip(names) {
                let on = list(&s["selectiveRuleSets"]).iter().any(|x| x == key);
                chips = chips.push(
                    button(strong(name, 13., if on { MINT } else { WHITE }))
                        .padding([10, 14])
                        .style(move |_, s| {
                            if on {
                                style(s, a(MINT, 0.09), a(MINT, 0.16), a(MINT, 0.5), 12.)
                            } else {
                                style(s, BAR, PANEL, BORDER, 12.)
                            }
                        })
                        .on_press(M::Resource(key)),
                );
            }
            col=col.push(card(column![strong("Ресурсы через VPN",18.,WHITE),chips.wrap(),note("Если выбрать игры, они будут идти через VPN даже при включённом обходе игровых портов.")].spacing(18),22));
        } else {
            let desc = match s["mode"].as_str() {
                Some("global") => {
                    "Весь трафик направляется через VPN, кроме заданных исключений и локальной сети."
                }
                Some("bypassBlocked") => {
                    "Через VPN идут только адреса из списков Re-filter. Остальной трафик идёт напрямую."
                }
                Some("bypassRu") => {
                    "Российские домены и IP-адреса идут напрямую. Остальной трафик идёт через VPN."
                }
                _ => "Список приложений не ограничивает трафик.",
            };
            let title = if s["mode"] == "perApp" {
                lookup(&SPLITS, &s["appSplit"])
            } else {
                lookup(&MODES, &s["mode"])
            };
            col = col.push(card(
                column![
                    strong(title, 18., WHITE),
                    label(desc, 14., MUTED),
                    note("Для отдельного списка программ выберите режим «По приложениям».")
                ]
                .spacing(14),
                22,
            ));
        }
        col.into()
    }
    fn settings(&self) -> E<'_> {
        let s = &self.draft;
        let switch = |k: Key, title: &str, sub: &str| {
            let on = if k == "login" { self.login } else { yes(s, k) };
            item(
                title,
                sub,
                widget::toggler(on)
                    .size(21)
                    .on_toggle(move |v| M::Set(k, json!(v))),
            )
        };
        let entry = |k: Key| {
            let v = s[k]
                .as_str()
                .map(str::to_owned)
                .unwrap_or_else(|| s[k].to_string());
            input("", &v).on_input(move |v| M::Input(k, v))
        };
        let field = |k: Key, name: &str| column![note(name), entry(k)].spacing(7).width(Fill);
        let mut col = column![segments(
            &["Основные", "Сеть", "Ядро", "О клиенте"],
            self.tab,
            M::Tab
        )]
        .spacing(17);
        match self.tab {
        0=>{
            let count=list(&self.profile["nodes"]).len();
            let caption = if count == 0 { "Не добавлена".into() } else { format!("Серверов {count} · {}", stamp(&self.profile["updated"], true)) };
            col=col.push(group(vec![
                item("Подписка",&caption,act(if count==0{"Добавить"}else{"Изменить"},"link","subscribe")),
                switch("subscriptionAutoUpdate","Обновлять автоматически",""),
                item("Интервал обновления","В часах",entry("subscriptionUpdateHours").width(98))
            ])).push(group(vec![
                switch("login","Запускать при входе в Windows","Открывать в трее"),
                switch("autoConnect","Автоподключение",if yes(&self.st,"service"){"При запуске службы Windows"}else{"При открытии клиента"})
            ])).push(group(vec![
                item("Настройки VpnUs 1.x","Перенести настройки и заново загрузить подписку",act("Импортировать","","legacy"))
            ]))
        }
        1=>{
            let absent=list(&self.st["missing"]).iter().filter_map(|v|v.as_str()).collect::<Vec<_>>().join(", ");
            let info=if absent.is_empty(){"Списки загружены".into()}else{format!("Не хватает списков · {absent}")};
            col=col.push(group(vec![
                switch("bypassGames","Игры напрямую","Явный выбор игр для VPN имеет приоритет"),
                switch("blockAds","Блокировать рекламу","По локальному списку geosite-ads"),
                item("Списки маршрутизации",&info,act("Обновить","sync","rules"))
            ])).push(card(column![strong("DNS",18.,WHITE),
                row![field("dnsDirect","Прямое соединение"),field("dnsProxy","Через VPN")].spacing(15),
                dropdown("dnsStrategy",&[("ipv4_only","Только IPv4"),("ipv6_only","Только IPv6"),("prefer_ipv4","Приоритет IPv4"),("prefer_ipv6","Приоритет IPv6")],&s["dnsStrategy"])].spacing(15),21))
            .push(card(column![strong("Туннель и порты",18.,WHITE),
                row![field("clashApiPort","Порт Clash API"),field("localProxyPort","Локальный прокси · 0 отключает")].spacing(15),
                row![field("tunMtu","MTU"),column![note("Стек TUN"),dropdown("tunStack",&[("mixed","Mixed"),("system","System"),("gvisor","gVisor")],&s["tunStack"])].spacing(7).width(Fill)].spacing(15),
                row![field("urlTestUrl","URL проверки задержки"),field("urlTestInterval","Интервал автовыбора")].spacing(15)
            ].spacing(15),21))
        }
        2=>{
            let installed=yes(&self.st,"core");
            let ver=val(&self.st,"version");
            let detail=if !installed{"Не установлен".into()}else if ver.is_empty(){"Найден локальный файл".into()}else{format!("Версия {ver}")};
            let service=if yes(&self.st,"service"){"VpnUsRust · подключена"}else if yes(&self.st,"proxyOnly"){"Без службы · режим локального прокси"}else if yes(&self.st,"canTun"){"Клиент запущен с правами администратора"}else{"Для TUN установите службу или запустите клиент от имени администратора."};
            col=col.push(group(vec![
                item("sing-box",&detail,act(if installed{"Обновить"}else{"Загрузить"},"save","core")),
                item("Уровень журнала","",container(dropdown("logLevel",&[("trace","Trace"),("debug","Debug"),("info","Info"),("warn","Warn"),("error","Error"),("fatal","Fatal")],&s["logLevel"])).width(166)),
                item("Конфигурация","Проверка через sing-box check",row![act("Просмотр","","preview"),act("Проверить","check","validate")].spacing(10)),
                item("Соединение",if self.running(){"Активно"}else{"Отключено"},act(if self.running(){"Перезапустить"}else{"Подключить"},"sync","restart")),
            ])).push(group(vec![item("Служба Windows",service,act("Подробнее","","help"))]))
        }
        _=>{
            col=col.push(card(column![
                row![svg(svg::Handle::from_memory(include_bytes!("../brand.svg").as_slice())).width(48).height(48),strong(format!("VpnUs {VERSION}"),21.,WHITE)].spacing(13).align_y(Center),
                label("Проверяем обновления при запуске и каждые 6 часов. Установка только с вашего подтверждения.",14.,MUTED),
                line(),note("Ctrl + 1…5 — разделы     ·     Ctrl + Shift + C — подключение     ·     Ctrl + Shift + R — обновление подписки"),
                row![act("Проверить обновления","sync","updates"),act("Релизы","link","releases"),act("Папка клиента","","folder")].spacing(9)
            ].spacing(18),24))
        }
    }
        col.into()
    }
    fn journal(&self) -> E<'_> {
        let q = self.query.to_lowercase();
        let mut col = column![
            row![
                search("Поиск по журналу", &self.query),
                act("", "sync", "logs")
            ]
            .spacing(12)
            .align_y(Center)
        ]
        .spacing(14);
        let mut rows = vec![];
        let mut more = false;
        for l in &self.logs {
            let level = val(l, "level");
            let msg = val(l, "text");
            if !msg.to_lowercase().contains(&q) && !level.to_lowercase().contains(&q) {
                continue;
            }
            if rows.len() == self.limit {
                more = true;
                break;
            }
            let c = match level.as_str() {
                "error" | "fatal" => RED,
                "warn" => color!(0xeac077),
                "info" => MINT,
                _ => MUTED,
            };
            rows.push(
                container(
                    row![
                        note(stamp(&l["time"], false)).width(66),
                        strong(level.to_uppercase(), 11.5, c).width(55),
                        label(msg, 13., WHITE).width(Fill)
                    ]
                    .spacing(12),
                )
                .padding([13, 17])
                .into(),
            );
        }
        if rows.is_empty() {
            rows.push(item(
                if self.logs.is_empty() {
                    "Журнал пуст"
                } else {
                    "Записей не найдено"
                },
                "",
                space(),
            ))
        }
        col = col.push(group(rows));
        if more {
            col = col.push(action("Показать ещё", "down", M::More, false))
        }
        col.into()
    }
    pub fn notice(&self) -> Option<(String, bool)> {
        if let Some(cmd) = self.busy {
            let message = match cmd {
                "core" => return None,
                "connect" | "disconnect" | "restart" if self.page == 0 => return None,
                "refresh" if self.modal.is_some() => return None,
                "refresh" => "Обновление подписки…",
                "connect" => "Подключение…",
                "disconnect" => "Отключение…",
                "restart" => "Перезапуск…",
                "installUpdate" => "Загрузка обновления…",
                "installFilter" => "Загрузка ProxiFyre…",
                "updates" => "Проверка обновлений…",
                "select" => "Смена сервера…",
                "rules" => "Обновление списков…",
                "save" => "Сохранение настроек…",
                "legacy" => "Перенос профиля…",
                "validate" => "Проверка конфигурации…",
                _ => "Подождите…",
            };
            return Some((message.into(), false));
        }
        self.toast.as_ref().map(|(t, b, _)| (crop(t, 360), *b))
    }
    pub fn overlay(&self) -> Option<E<'_>> {
        let mut width = 508;
        let mut content = Column::new().spacing(17);
        if self.busy == Some("core") {
            let n = self.core_progress.unwrap_or_default().min(100);
            content = content
                .push(strong("Установка sing-box", 21., WHITE))
                .push(note(if n == 0 {
                    "Подготовка загрузки…".into()
                } else {
                    format!("Загружено {n} %")
                }))
                .push(
                    widget::progress_bar(0.0..=100.0, n as f32)
                        .length(Fill)
                        .girth(7),
                )
                .push(row![wide(), act("Отменить", "", "cancelCore")]);
        } else {
            let close = || action("Закрыть", "", M::Dismiss, false);
            match self.modal.as_ref()? {
                Modal::Subscription => {
                    width = 560;
                    let busy = self.busy.is_some();
                    content = content
                        .push(
                            row![
                                strong("Подписка", 22., WHITE),
                                wide(),
                                ghost("", "hide", M::Dismiss)
                            ]
                            .align_y(Center),
                        )
                        .push(
                            column![
                                note("Ссылка на подписку"),
                                input("https://…", &self.url)
                                    .secure(true)
                                    .on_input(|s| M::Input("url", s))
                                    .on_submit(M::Act("import"))
                            ]
                            .spacing(8),
                        )
                        .push(
                            column![
                                note("Или вставьте список серверов"),
                                text_editor(&self.body)
                                    .placeholder("vless://…  ·  trojan://…  ·  ss://…")
                                    .on_action(M::Edit)
                                    .size(13)
                                    .padding(12)
                                    .height(116)
                            ]
                            .spacing(8),
                        );
                    if !self.form_error.is_empty() {
                        content = content.push(label(crop(&self.form_error, 250), 13., RED))
                    }
                    content = content.push(
                        row![
                            wide(),
                            ghost("Отмена", "", M::Dismiss),
                            action(
                                if busy {
                                    "Обновление…"
                                } else {
                                    "Импортировать"
                                },
                                "check",
                                M::Act("import"),
                                true
                            )
                        ]
                        .spacing(10)
                        .align_y(Center),
                    );
                }
                Modal::Ask(_, title, body, confirm) => {
                    content = content
                        .push(strong(title, 21., WHITE))
                        .push(label(body, 14., MUTED))
                        .push(
                            row![
                                wide(),
                                ghost("Отмена", "", M::Dismiss),
                                action(confirm, "", M::Accept, true)
                            ]
                            .align_y(Center)
                            .spacing(10),
                        );
                }
                Modal::Info(title, body) => {
                    content = content
                        .push(strong(title, 21., WHITE))
                        .push(label(body, 14., MUTED))
                        .push(row![wide(), close()])
                }
                Modal::Preview(data) => {
                    width = 704;
                    content = content
                        .push(strong("Конфигурация", 21., WHITE))
                        .push(
                            scrollable(label(data, 12., MUTED).font(Font::MONOSPACE).width(Fill))
                                .height((self.size.height - 235.).max(200.)),
                        )
                        .push(row![wide(), close()])
                }
            }
        }
        Some(
            container(content)
                .padding(25)
                .width(width)
                .style(|_| surface(CARD, BORDER, 19.))
                .into(),
        )
    }
}
