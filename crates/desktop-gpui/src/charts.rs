use super::{views::*, *};

pub fn quality(cx: &App, delay: Option<u64>) -> Rgba {
    match delay {
        Some(0..=119) => success(cx),
        Some(120..=249) => tone(cx, 0xc47a13, 0xf6ba5a),
        Some(_) => tone(cx, 0xd05056, 0xff959b),
        None => tone(cx, MUTED, 0xa5b1c6),
    }
}

pub fn latency(cx: &App, delay: Option<u64>) -> Div {
    let color = quality(cx, delay);
    let track = line(cx);
    row()
        .relative()
        .size(px(66.))
        .justify_center()
        .flex_shrink_0()
        .child(
            canvas(
                |_, _, _| (),
                move |b, _, w, _| {
                    for (sweep, ink) in [
                        (1., track),
                        (
                            delay.map_or(0., |n| 1. - (n as f32 / 500.).clamp(0.03, 0.94)),
                            color,
                        ),
                    ] {
                        if sweep == 0. {
                            continue;
                        }
                        let mut path = PathBuilder::stroke(px(3.));
                        for i in 0..=96 {
                            let a = std::f32::consts::TAU * (sweep * i as f32 / 96. - 0.25);
                            let p = b.center() + point(px(30. * a.cos()), px(30. * a.sin()));
                            if i == 0 {
                                path.move_to(p)
                            } else {
                                path.line_to(p)
                            }
                        }
                        if let Ok(p) = path.build() {
                            w.paint_path(p, ink)
                        }
                    }
                },
            )
            .absolute()
            .inset_0()
            .size_full(),
        )
        .child(
            column()
                .gap_0()
                .items_center()
                .child(
                    heading(cx, delay.map_or_else(|| "—".into(), |d| d.to_string()))
                        .text_color(color)
                        .text_size(if delay.is_some_and(|v| v >= 1000) {
                            fonts(cx).subtitle
                        } else {
                            fonts(cx).gauge
                        })
                        .line_height(px(23.)),
                )
                .child(subtitle(cx, "ms").line_height(px(15.))),
        )
}

pub fn colors(cx: &App) -> [Rgba; 2] {
    [tone(cx, 0x416fff, 0x779fff), tone(cx, 0xe89b27, 0xffbb58)]
}

pub fn traffic(cx: &App, m: &Workspace, axis: Option<usize>) -> impl IntoElement {
    let inks = colors(cx);
    let lines = line(cx);
    let series: Vec<_> = (0..2)
        .filter(|i| axis.is_none_or(|a| a == *i))
        .map(|i| (inks[i], m.rates(i).collect::<Vec<_>>()))
        .collect();
    let peak = series
        .iter()
        .flat_map(|(_, v)| v.iter().copied())
        .fold(1., f64::max);
    canvas(
        |_, _, _| (),
        move |b, _, w, _| {
            let width = f32::from(b.size.width);
            let height = f32::from(b.size.height) - 4.;
            if width < 1. || height < 1. {
                return;
            }
            let at = |x: f32, y: f32| b.origin + point(px(x), px(height - y));
            if axis.is_none() {
                let mut grid = PathBuilder::stroke(px(1.));
                for i in 0..4 {
                    let y = height * i as f32 / 3.;
                    grid.move_to(at(0., y));
                    grid.line_to(at(width, y));
                }
                if let Ok(p) = grid.build() {
                    w.paint_path(p, lines)
                }
            }
            for (ink, values) in series {
                if values.len() < 2 {
                    continue;
                }
                let step = width / 39.;
                let left = width - (values.len() - 1) as f32 * step;
                let y = |i: usize| (values[i].max(0.) / peak) as f32 * height * 0.89;
                for fill in [true, false] {
                    let mut path = if fill {
                        PathBuilder::fill()
                    } else {
                        PathBuilder::stroke(px(if axis.is_some() { 1.55 } else { 2. }))
                    };
                    path.move_to(at(left, y(0)));
                    for i in 1..values.len() {
                        let x = left + i as f32 * step;
                        // Interpolate without overshoot at local extrema.
                        let slope = |j: usize| {
                            if j == 0 || j + 1 == values.len() {
                                return 0.;
                            }
                            let l = y(j) - y(j - 1);
                            let r = y(j + 1) - y(j);
                            if l * r <= 0. {
                                0.
                            } else {
                                2. * l * r / (l + r)
                            }
                        };
                        path.cubic_bezier_to(
                            at(x, y(i)),
                            at(x - step * 2. / 3., y(i - 1) + slope(i - 1) / 3.),
                            at(x - step / 3., y(i) - slope(i) / 3.),
                        );
                    }
                    if fill {
                        path.line_to(at(width, 0.));
                        path.line_to(at(left, 0.));
                        path.close();
                    }
                    if let Ok(p) = path.build() {
                        if fill {
                            w.paint_path(
                                p,
                                linear_gradient(
                                    180.,
                                    linear_color_stop(ink.opacity(0.26), 0.),
                                    linear_color_stop(ink.opacity(0.015), 1.),
                                ),
                            )
                        } else {
                            w.paint_path(p, ink)
                        }
                    }
                }
            }
        },
    )
    .size_full()
}
