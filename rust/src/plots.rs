use super::*;
use canvas::{Frame, Geometry, Path, Stroke, gradient::Linear};
use iced::{Rectangle, Renderer};
pub struct Hero {
    pub power: f32,
    pub hover: f32,
    pub phase: f32,
    pub busy: bool,
    pub inset: f32,
}
fn path_style(color: Color, width: f32) -> Stroke<'static> {
    Stroke::default()
        .with_width(width)
        .with_color(color)
        .with_line_cap(canvas::LineCap::Round)
        .with_line_join(canvas::LineJoin::Round)
}
fn circle(f: &mut Frame, p: Point, r: f32, c: Color) {
    f.fill(&Path::circle(p, r), c)
}
impl canvas::Program<M> for Hero {
    type State = ();
    fn draw(
        &self,
        _: &(),
        renderer: &Renderer,
        _: &Theme,
        b: Rectangle,
        _: mouse::Cursor,
    ) -> Vec<Geometry> {
        let mut f = Frame::new(renderer, b.size());
        let (w, h) = (b.width, b.height);
        let p = self.power;
        let c = Point::new(w - self.inset, h * 0.5);
        let radius = h * 0.263 * (1. + 0.045 * self.hover);
        let base = Path::new(|x| x.rounded_rectangle(Point::ORIGIN, b.size(), 18.into()));
        let gradient = Linear::new(Point::new(0., 0.), Point::new(w, h * 0.8))
            .add_stop(0., iced::color!(0x171b21))
            .add_stop(0.35, mix(CARD, iced::color!(0x152022), p))
            .add_stop(0.78, mix(iced::color!(0x1b222a), iced::color!(0x183932), p))
            .add_stop(1., mix(iced::color!(0x181e24), iced::color!(0x172b29), p));
        f.fill(&base, gradient);
        let mint = mix(iced::color!(0x738a9f), MINT, p);
        let expansion = (self.phase * std::f32::consts::PI).sin();
        // A fan of curves intersects behind the switch; only transitions request frames.
        for i in 0..34 {
            let v = i as f32 / 33.;
            let t = v - 0.5;
            let y = h * (0.62 + 0.08 * t);
            let x1 = c.x - h * 0.49;
            let x2 = c.x + h * 0.405;
            let intensity = 0.098 + 0.048 * p + 0.054 * expansion;
            let motion = expansion * (0.32 + t) * 0.18 + self.hover * 0.04;
            let curve = Path::new(|x| {
                x.move_to(Point::new(w * 0.26, h * 0.71));
                x.bezier_curve_to(
                    Point::new(w * 0.39, h * (0.42 + 1.36 * t - motion)),
                    Point::new(w * 0.48, y + h * t * 0.49),
                    Point::new(x1, y),
                );
                x.bezier_curve_to(
                    Point::new(c.x - 0.22 * h, h * (0.45 - 0.89 * t + motion)),
                    Point::new(c.x + 0.17 * h, h * (0.5 - 0.81 * t + motion)),
                    Point::new(x2, h * (0.4 + t * 0.025)),
                );
                x.bezier_curve_to(
                    Point::new(x2 + h * 0.12, h * (0.37 + t * 0.36)),
                    Point::new(w - h * 0.1, h * (0.5 + t * 0.90)),
                    Point::new(w - 2., h * (0.5 + t * 0.89)),
                );
            });
            let grad = Linear::new(Point::new(w * 0.26, 0.), Point::new(w, 0.))
                .add_stop(0., a(mint, 0.))
                .add_stop(0.54, a(mint, intensity * 0.75))
                .add_stop(1., a(mint, intensity));
            f.stroke(
                &curve,
                Stroke {
                    style: canvas::Style::Gradient(grad.into()),
                    width: 0.91,
                    ..Default::default()
                },
            );
        }
        let rim = Path::new(|x| {
            x.rounded_rectangle(Point::new(0.7, 0.7), Size::new(w - 1.4, h - 1.4), 18.into())
        });
        f.stroke(&rim, path_style(mix(LINE, iced::color!(0x284944), p), 1.));
        for i in (0..15).rev() {
            circle(
                &mut f,
                c,
                radius * (1.12 + i as f32 * 0.047),
                a(
                    mint,
                    (0.003 + p * 0.009 + self.hover * 0.005) * (1. - i as f32 / 16.),
                ),
            );
        }
        circle(
            &mut f,
            c,
            radius * (1.39 + expansion * 0.18),
            a(mint, 0.06 + 0.08 * p),
        );
        circle(&mut f, c, radius * 1.17, a(mint, 0.13 + 0.18 * p));
        let grad = Linear::new(
            Point::new(c.x - 30., c.y - radius),
            Point::new(c.x + 22., c.y + radius),
        )
        .add_stop(0., mix(iced::color!(0x516272), iced::color!(0x9bf4d6), p))
        .add_stop(1., mix(iced::color!(0x2a3641), iced::color!(0x54d9ae), p));
        f.fill(&Path::circle(c, radius), grad);
        f.stroke(
            &Path::circle(c, radius - 0.5),
            path_style(a(WHITE, 0.27), 1.),
        );
        let stroke = mix(WHITE, iced::color!(0x153e36), p);
        let angle = if self.busy {
            self.phase * std::f32::consts::TAU
        } else {
            0.
        };
        let size = radius * 0.32;
        let arc = Path::new(|x| {
            for i in 0..=58 {
                let theta = angle - 0.82 + i as f32 / 58. * 4.78;
                let pos = Point::new(c.x + theta.cos() * size, c.y + theta.sin() * size + 1.);
                if i == 0 {
                    x.move_to(pos)
                } else {
                    x.line_to(pos)
                }
            }
        });
        f.stroke(&arc, path_style(stroke, 3.8));
        if !self.busy {
            f.stroke(
                &Path::line(Point::new(c.x, c.y - size), c),
                path_style(stroke, 3.8),
            );
        }
        vec![f.into_geometry()]
    }
}
pub struct Plot<'a> {
    pub values: &'a [Value],
    pub ping: bool,
    pub appear: f32,
    pub progress: f32,
}
impl canvas::Program<M> for Plot<'_> {
    type State = ();
    fn draw(
        &self,
        _: &(),
        renderer: &Renderer,
        _: &Theme,
        b: Rectangle,
        mouse: mouse::Cursor,
    ) -> Vec<Geometry> {
        let mut f = Frame::new(renderer, b.size());
        let w = b.width;
        let h = b.height;
        if w < 10. || h < 5. {
            return vec![];
        }
        let grid = Path::new(|x| {
            for i in 0..4 {
                let y = 4. + (h - 5.) * i as f32 / 3.;
                let mut l = 0.;
                while l < w {
                    x.move_to(Point::new(l, y));
                    x.line_to(Point::new((l + 3.).min(w), y));
                    l += 8.
                }
            }
        });
        f.stroke(&grid, path_style(iced::color!(0x313a45), 0.85));
        let n = if self.ping { 30 } else { 90 };
        let stride = (w - 2.) / (n - 1) as f32;
        let read = |v: &Value, i: usize| if self.ping { v.as_u64() } else { v[i].as_u64() };
        let max = self
            .values
            .iter()
            .flat_map(|v| [read(v, 0), read(v, 1)])
            .flatten()
            .max()
            .unwrap_or(1)
            .max(1) as f32;
        let mut mark = vec![];
        let hover = mouse.position_in(b);
        for idx in 0..if self.ping { 1 } else { 2 } {
            let c = if idx == 0 { MINT } else { BLUE };
            let paint = |pts: &[Point], frame: &mut Frame| {
                let Some(first) = pts.first() else { return };
                let end = *pts.last().unwrap();
                let line = |x: &mut canvas::path::Builder| {
                    x.move_to(*first);
                    for &v in &pts[1..] {
                        x.line_to(v)
                    }
                };
                let path = Path::new(line);
                let area = Path::new(|x| {
                    line(x);
                    x.line_to(Point::new(end.x, h));
                    x.line_to(Point::new(first.x, h));
                    x.close();
                });
                let gradient = Linear::new(Point::new(0., 0.), Point::new(0., h))
                    .add_stop(0., a(c, 0.27))
                    .add_stop(1., a(c, 0.01));
                if pts.len() > 1 {
                    frame.fill(&area, gradient);
                    frame.stroke(&path, path_style(c, 1.65))
                } else {
                    circle(frame, *first, 1.8, c)
                }
            };
            let mut pts = vec![];
            for (i, s) in self.values.iter().enumerate() {
                let Some(v) = read(s, idx) else {
                    paint(&pts, &mut f);
                    pts.clear();
                    continue;
                };
                let x = (w - 1.) - (self.values.len() - 1 - i) as f32 * stride;
                let end = i + 1 == self.values.len();
                let slide = if self.ping { 0. } else { 1. - self.progress };
                let ratio = if end && i > 0 {
                    let before = read(&self.values[i - 1], idx).unwrap_or(v);
                    ((v as f32) * (1. - slide) + before as f32 * slide) / max
                } else {
                    v as f32 / max
                };
                let point = Point::new(
                    if end { x } else { x + slide * stride },
                    h - 1. - ratio * (h - 9.) * self.appear,
                );
                pts.push(point);
                if let Some(mouse) = hover
                    && (point.x - mouse.x).abs() <= stride * 0.5
                {
                    mark.push((point, c, v))
                }
            }
            paint(&pts, &mut f);
        }
        if let Some(&(pt, _, _)) = mark.first() {
            f.stroke(
                &Path::line(Point::new(pt.x, 2.), Point::new(pt.x, h)),
                path_style(SOFT, 1.),
            );
            let x = (pt.x + 10.).min((w - 114.).max(0.));
            f.fill(
                &Path::new(|p| {
                    p.rounded_rectangle(
                        Point::new(x, 0.),
                        Size::new(110., mark.len() as f32 * 18. + 7.),
                        6.into(),
                    )
                }),
                a(BG, 0.95),
            );
            for (i, (p, c, v)) in mark.into_iter().enumerate() {
                circle(&mut f, p, 3., c);
                f.fill_text(canvas::Text {
                    content: if self.ping {
                        ms(Some(v))
                    } else {
                        traffic(v, true)
                    },
                    position: Point::new(x + 8., 3. + 18. * i as f32),
                    color: c,
                    size: 12.into(),
                    font: SEMI,
                    ..Default::default()
                })
            }
        }
        vec![f.into_geometry()]
    }
}
