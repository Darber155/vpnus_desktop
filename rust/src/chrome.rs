use super::*;
use iced::widget::column;
use iced::{
    Border, Padding, color,
    font::{Family, Weight},
};
pub const BG: Color = color!(0x0e1014);
pub const BAR: Color = color!(0x12151a);
pub const CARD: Color = color!(0x171b21);
pub const LINE: Color = color!(0x282e37);
pub const BORDER: Color = color!(0x343b47);
pub const PANEL: Color = color!(0x212730);
pub const WHITE: Color = color!(0xf1f5fa);
pub const MUTED: Color = color!(0xa2afc2);
pub const SOFT: Color = color!(0x8899af);
pub const MINT: Color = color!(0x79ecc7);
pub const BLUE: Color = color!(0x8ba9ff);
pub const RED: Color = color!(0xff878c);
pub const DARK: Color = color!(0x0b2822);
pub const CLEAR: Color = Color::TRANSPARENT;
pub const SEMI: Font = Font {
    family: Family::Name("Segoe UI"),
    weight: Weight::Semibold,
    ..Font::DEFAULT
};
pub const BOLD: Font = Font {
    weight: Weight::Bold,
    ..SEMI
};
pub fn a(c: Color, alpha: f32) -> Color {
    Color { a: alpha, ..c }
}
pub fn mix(x: Color, y: Color, t: f32) -> Color {
    Color {
        r: x.r + (y.r - x.r) * t,
        g: x.g + (y.g - x.g) * t,
        b: x.b + (y.b - x.b) * t,
        a: x.a + (y.a - x.a) * t,
    }
}
pub fn edge(c: Color, r: f32) -> Border {
    Border {
        color: c,
        width: if c.a == 0. { 0. } else { 1. },
        radius: r.into(),
    }
}
pub fn surface(c: Color, b: Color, r: f32) -> container::Style {
    container::Style {
        background: Some(c.into()),
        border: edge(b, r),
        ..Default::default()
    }
}
pub fn label<'a>(s: impl Into<String>, size: f32, c: Color) -> widget::Text<'a> {
    text(s.into()).size(size).color(c)
}
pub fn strong<'a>(s: impl Into<String>, size: f32, c: Color) -> widget::Text<'a> {
    label(s, size, c).font(SEMI)
}
pub fn note<'a>(s: impl Into<String>) -> widget::Text<'a> {
    label(s, 12., MUTED)
}
pub fn line() -> E<'static> {
    container(space())
        .width(Fill)
        .height(1)
        .style(|_| surface(LINE, CLEAR, 0.))
        .into()
}
pub fn wide() -> widget::Space {
    space().width(Fill)
}
pub fn gap(n: f32) -> widget::Space {
    space().height(n)
}
pub fn card<'a>(child: impl Into<E<'a>>, p: impl Into<Padding>) -> E<'a> {
    container(child)
        .width(Fill)
        .padding(p)
        .style(|_| surface(CARD, LINE, 17.))
        .into()
}
pub fn style(s: button::Status, bg: Color, hover: Color, stroke: Color, r: f32) -> button::Style {
    let c = match s {
        button::Status::Hovered => hover,
        button::Status::Pressed => mix(hover, BG, 0.28),
        _ => bg,
    };
    button::Style {
        background: Some(c.into()),
        text_color: WHITE,
        border: edge(stroke, r),
        ..Default::default()
    }
}
pub fn action<'a>(title: &str, glyph: &str, m: M, primary: bool) -> E<'a> {
    let fg = if primary { DARK } else { WHITE };
    let mut row = Row::new().align_y(Center).spacing(8);
    if !glyph.is_empty() {
        row = row.push(icon(glyph, 16., fg))
    }
    if !title.is_empty() {
        row = row.push(strong(title, 13., fg))
    }
    button(row)
        .on_press(m)
        .padding([10, 14])
        .style(move |_, s| {
            if primary {
                style(s, MINT, color!(0xa0f6db), CLEAR, 10.)
            } else {
                style(s, PANEL, color!(0x303844), BORDER, 10.)
            }
        })
        .into()
}
pub fn act<'a>(t: &str, g: &str, k: Key) -> E<'a> {
    action(t, g, M::Act(k), false)
}
pub fn ghost<'a>(t: &str, g: &str, m: M) -> E<'a> {
    let mut content = Row::new().align_y(Center).spacing(9);
    if !g.is_empty() {
        content = content.push(icon(g, 16., MUTED))
    }
    if !t.is_empty() {
        content = content.push(label(t, 13., MUTED))
    }
    button(content)
        .padding([8, 8])
        .style(|_, s| style(s, CLEAR, PANEL, CLEAR, 8.))
        .on_press(m)
        .into()
}
pub fn segments(labels: &[&str], current: usize, msg: impl Fn(usize) -> M) -> E<'static> {
    let mut items = Row::new().spacing(1).align_y(Center);
    for (i, &s) in labels.iter().enumerate() {
        let on = i == current;
        let t = if on {
            strong(s, 12.5, WHITE)
        } else {
            label(s, 12.5, MUTED)
        };
        items = items.push(
            button(t)
                .on_press(msg(i))
                .padding([7, 12])
                .style(move |_, s| {
                    style(
                        s,
                        if on { color!(0x2a313b) } else { CLEAR },
                        color!(0x303844),
                        CLEAR,
                        7.,
                    )
                }),
        )
    }
    container(items)
        .padding(3)
        .style(|_| surface(color!(0x101318), LINE, 10.))
        .into()
}
pub fn icon_tile(g: &str) -> E<'static> {
    container(icon(g, 17., MUTED))
        .center(34)
        .style(|_| surface(PANEL, CLEAR, 10.))
        .into()
}
pub fn field_style(_: &Theme, s: text_input::Status) -> text_input::Style {
    let color = match s {
        text_input::Status::Focused { .. } => MINT,
        text_input::Status::Hovered => SOFT,
        _ => BORDER,
    };
    text_input::Style {
        background: color!(0x101318).into(),
        border: edge(color, 10.),
        icon: MUTED,
        placeholder: SOFT,
        value: WHITE,
        selection: a(MINT, 0.35),
    }
}
pub fn input<'a>(hint: &str, v: &str) -> widget::TextInput<'a, M> {
    text_input(hint, v)
        .style(field_style)
        .size(14)
        .padding([11, 13])
}
pub fn search(hint: &str, v: &str) -> E<'static> {
    container(
        row![
            icon("search", 17., SOFT),
            input(hint, v)
                .on_input(M::Filter)
                .padding([9, 0])
                .style(|t, s| text_input::Style {
                    background: CLEAR.into(),
                    border: Border::default(),
                    ..field_style(t, s)
                })
        ]
        .spacing(10)
        .align_y(Center),
    )
    .width(Fill)
    .padding([1, 13])
    .style(|_| surface(CARD, LINE, 10.))
    .into()
}
pub fn crop(s: &str, limit: usize) -> String {
    if s.chars().count() > limit {
        format!(
            "{}…",
            s.chars().take(limit.saturating_sub(1)).collect::<String>()
        )
    } else {
        s.to_string()
    }
}
pub fn duration(n: u64) -> String {
    format!("{:02}:{:02}:{:02}", n / 3600, (n % 3600) / 60, n % 60)
}
pub fn traffic(n: u64, per_sec: bool) -> String {
    let mut v = n as f64;
    let mut i = 0;
    while v >= 1024. && i < 4 {
        v /= 1024.;
        i += 1;
    }
    let number = if v < 100. && i > 0 {
        format!("{v:.1}").replace('.', ",")
    } else {
        format!("{v:.0}")
    };
    format!(
        "{number} {}{}",
        ["Б", "КБ", "МБ", "ГБ", "ТБ"][i],
        if per_sec { "/с" } else { "" }
    )
}
pub fn ms(n: Option<u64>) -> String {
    n.map(|n| format!("{n} мс")).unwrap_or_else(|| "—".into())
}
pub fn clean(s: &str) -> String {
    s.chars()
        .filter(|c| !('\u{1f1e6}'..='\u{1f1ff}').contains(c))
        .collect::<String>()
        .trim()
        .to_owned()
}
pub fn flag(name: &str) -> E<'static> {
    if name.is_empty() {
        return container(icon("auto", 17., MINT))
            .center(29)
            .style(|_| surface(a(MINT, 0.08), CLEAR, 8.))
            .into();
    }
    let low = name.to_lowercase();
    let tag = name
        .chars()
        .filter(|c| ('\u{1f1e6}'..='\u{1f1ff}').contains(c))
        .take(2)
        .filter_map(|c| char::from_u32(c as u32 - 127397))
        .collect::<String>();
    let countries = [
        (
            "NL",
            "нидерланд|амстердам|netherlands|amsterdam",
            "d5434d ffffff 365eba",
        ),
        (
            "DE",
            "германи|франкфурт|берлин|frankfurt|germany|berlin",
            "121313 e63d46 ffe066",
        ),
        ("RU", "росси|москва|russia|moscow", "ffffff 315dd8 e34341"),
        ("FR", "франци|париж|paris|france", "2147ac ffffff eb444c"),
        (
            "IT",
            "италия|италии|италия|милан|italy|milan",
            "20966b ffffff d44444",
        ),
        ("PL", "польш|варшава|warsaw|poland", "ffffff ffffff e73553"),
        ("AT", "вена|австрия|austria|vienna", "eb474a ffffff eb474a"),
        (
            "SE",
            "швец|стокгольм|sweden|stockholm",
            "0463a0 ffce3c 0463a0",
        ),
        (
            "FI",
            "финлян|хельсинки|finland|helsinki",
            "ffffff 3059af ffffff",
        ),
        (
            "GB",
            "англия|лондон|британ|london|england",
            "294581 ffffff ec3348",
        ),
        ("JP", "япон|токио|japan|tokyo", "ffffff d22a48 ffffff"),
        ("US", "сша|америк|new york|usa", "ca394a ffffff 2b4683"),
        ("EE", "эстон|таллин|estonia|tallinn", "3997e6 191919 ffffff"),
    ];
    let Some(&(code, _, colors)) = countries.iter().find(|(code, words, _)| {
        tag == *code
            || words.split('|').any(|w| low.contains(w))
            || low
                .split(|c: char| !c.is_alphabetic())
                .any(|w| w == code.to_lowercase())
    }) else {
        return container(icon("globe", 19., MUTED)).center(28).into();
    };
    let v = colors.split_whitespace().collect::<Vec<_>>();
    let mut paths = format!("<rect width='28' height='20' fill='#{}'/>", v[0]);
    paths+=&match code{
   "FR"|"IT"=>format!("<path fill='#{}' d='M9.3 0H19V20H9.3Z'/><path fill='#{}' d='M18.7 0H28V20H18.7Z'/>",v[1],v[2]),
   "JP"=>"<circle cx='14' cy='10' r='5.8' fill='#d6314a'/>".into(),
   "SE"|"FI"=>format!("<path stroke='#{}' stroke-width='4' d='M10 0V20M0 10H28'/>",v[1]),
   "GB"=>"<path stroke='white' stroke-width='4' d='M0 0L28 20M0 20L28 0'/><path stroke='white' stroke-width='7' d='M14 0V20M0 10H28'/><path stroke='#ec3348' stroke-width='4' d='M14 0V20M0 10H28'/>".into(),
   "US"=>"<path stroke='white' stroke-width='2' d='M0 3H28M0 7H28M0 11H28M0 15H28M0 19H28'/><rect width='13' height='11' fill='#2b4683'/>".into(),
   "PL"=>format!("<rect width='28' height='10' y='10' fill='#{}'/>",v[2]),
   _=>format!("<path fill='#{}' d='M0 6.7H28V14H0Z'/><path fill='#{}' d='M0 13.3H28V20H0Z'/>",v[1],v[2])
 };
    let svg_data = format!(
        "<svg xmlns='http://www.w3.org/2000/svg' width='28' height='20'><clipPath id='corners'><rect width='28' height='20' rx='4'/></clipPath><g clip-path='url(#corners)'>{paths}</g></svg>"
    );
    svg(svg::Handle::from_memory(svg_data.into_bytes()))
        .width(28)
        .height(20)
        .into()
}
impl Ui {
    pub fn narrow(&self) -> bool {
        self.size.width < 940.
    }
    pub fn compact(&self) -> bool {
        self.size.height < 690.
    }
    fn navbar(&self) -> E<'static> {
        let small = self.narrow();
        let mut brand = row![
            svg(svg::Handle::from_memory(
                include_bytes!("../brand.svg").as_slice()
            ))
            .width(36)
            .height(36)
        ]
        .spacing(10)
        .align_y(Center);
        if !small {
            brand = brand.push(strong("VpnUs", 23., WHITE).font(BOLD))
        }
        let nav = |i: usize| {
            let (glyph, title) = PAGES[i];
            let on = self.page == i;
            let ease = self.ease(self.page_time, 0.2);
            let weight =
                (self.last_page == i) as u8 as f32 * (1. - ease) + (on as u8 as f32) * ease;
            let fg = mix(MUTED, MINT, weight);
            let mut r = row![icon(glyph, 18., fg)].align_y(Center).spacing(13);
            if !small {
                r = r.push(strong(title, 14., fg))
            }
            let b = button(
                container(r)
                    .center_y(45)
                    .padding([0, if small { 14 } else { 15 }]),
            )
            .width(Fill)
            .padding(0)
            .on_press(M::Page(i))
            .style(move |_, s| {
                style(
                    s,
                    mix(BAR, iced::color!(0x1d322f), weight),
                    if on { iced::color!(0x25423a) } else { PANEL },
                    CLEAR,
                    11.,
                )
            });
            if small {
                E::from(
                    widget::tooltip(b, text(title).size(13), widget::tooltip::Position::Right)
                        .style(|_| surface(PANEL, BORDER, 8.)),
                )
            } else {
                b.into()
            }
        };
        let mut col = column![
            mouse_area(
                container(brand)
                    .padding([0, if small { 5 } else { 12 }])
                    .center_y(89)
            )
            .on_press(M::Drag),
            gap(1.)
        ]
        .spacing(5);
        for i in [0, 1, 2, 4] {
            col = col.push(nav(i))
        }
        col = col
            .push(space().height(Fill))
            .push(line())
            .push(gap(4.))
            .push(nav(3));
        if !small {
            col =
                col.push(container(label(format!("VpnUs {VERSION}"), 11.5, SOFT)).padding([7, 15]))
        }
        container(col)
            .padding([12, if small { 12 } else { 16 }])
            .height(Fill)
            .width(if small { 71 } else { 216 })
            .style(|_| surface(BAR, CLEAR, 0.))
            .into()
    }
    pub fn shell<'a>(&'a self, main: E<'a>, extra: E<'a>) -> E<'a> {
        let mut controls = Row::new();
        for (g, m) in [
            ("minimize", M::Min),
            ("maximize", M::Max),
            ("hide", M::Hide),
        ] {
            controls = controls.push(
                button(container(icon(g, 15., MUTED)).center_x(46).center_y(33))
                    .padding(0)
                    .style(move |_, s| {
                        style(
                            s,
                            CLEAR,
                            if g == "hide" {
                                iced::color!(0xab3648)
                            } else {
                                PANEL
                            },
                            CLEAR,
                            0.,
                        )
                    })
                    .on_press(m),
            );
        }
        let top = row![
            mouse_area(space().height(33).width(Fill))
                .on_press(M::Drag)
                .on_double_click(M::Max),
            controls
        ];
        let padding = if self.narrow() { 22 } else { 38 };
        let headline = row![strong(PAGES[self.page].1, 26., WHITE), wide(), extra]
            .spacing(8)
            .align_y(Center)
            .height(48);
        let mut right = column![top, container(headline).padding([0, padding]).width(Fill)];
        let offset =
            if self.compact() { 8. } else { 18. } + 8. * (1. - self.ease(self.page_time, 0.22));
        let scroller = scrollable(container(main).width(Fill).padding(Padding {
            top: offset,
            right: padding as f32,
            left: padding as f32,
            bottom: 22.,
        }))
        .height(Fill)
        .id("page");
        right = right.push(scroller);
        if self.dirty {
            let bar = row![
                strong("Есть изменения", 14., MINT),
                wide(),
                ghost("Отменить", "", M::Act("discard")),
                action("Применить", "check", M::Act("save"), true)
            ]
            .spacing(14)
            .align_y(Center);
            right = right.push(
                container(bar)
                    .padding([12, padding])
                    .style(|_| surface(BAR, LINE, 0.)),
            );
        }
        let content = row![
            self.navbar(),
            container(space())
                .height(Fill)
                .width(1)
                .style(|_| surface(LINE, CLEAR, 0.)),
            right.width(Fill).height(Fill)
        ];
        let mut layers = stack![content].width(Fill).height(Fill);
        if let Some((msg, bad)) = self.notice() {
            let c = if bad { RED } else { MINT };
            let notice = container(
                row![
                    icon(
                        if bad {
                            "warn"
                        } else if self.busy.is_some() {
                            "sync"
                        } else {
                            "check"
                        },
                        17.,
                        c
                    ),
                    label(msg, 13., WHITE)
                ]
                .align_y(Center)
                .spacing(10),
            )
            .max_width(510)
            .padding([13, 19])
            .style(|_| surface(iced::color!(0x252c35), BORDER, 11.));
            layers = layers.push(
                container(notice)
                    .padding(if self.dirty { 76 } else { 21 })
                    .center_x(Fill)
                    .align_bottom(Fill),
            );
        }
        if let Some(modal) = self.overlay() {
            let t = if self.modal.is_some() {
                self.ease(self.modal_time, 0.21)
            } else {
                1.
            };
            let mut cover = container(widget::opaque(modal))
                .padding(Padding {
                    top: 26. * (1. - t),
                    ..Default::default()
                })
                .center(Fill);
            cover = cover.style(move |_| surface(a(BG, 0.52 + 0.27 * t), CLEAR, 0.));
            layers = layers.push(widget::opaque(cover));
        }
        let (w, h) = (self.size.width, self.size.height);
        use mouse::Interaction::*;
        use window::Direction::*;
        for (d, x, y, sx, sy, interaction) in [
            (West, 0., 6., 4., h - 12., ResizingHorizontally),
            (East, w - 4., 6., 4., h - 12., ResizingHorizontally),
            (North, 6., 0., w - 12., 4., ResizingVertically),
            (South, 6., h - 4., w - 12., 4., ResizingVertically),
            (NorthWest, 0., 0., 7., 7., ResizingDiagonallyDown),
            (SouthEast, w - 7., h - 7., 7., 7., ResizingDiagonallyDown),
            (NorthEast, w - 7., 0., 7., 7., ResizingDiagonallyUp),
            (SouthWest, 0., h - 7., 7., 7., ResizingDiagonallyUp),
        ] {
            let edge = mouse_area(space().width(sx.max(0.)).height(sy.max(0.)))
                .on_press(M::Resize(d))
                .interaction(interaction);
            layers = layers.push(widget::pin(edge).position(Point::new(x, y)));
        }
        layers.into()
    }
}
