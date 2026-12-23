//! 온기 이미지 뷰어와 캡처 도구의 공통 색상, 아이콘, 화면 구성.
use eframe::egui::*;

pub const NAMES: [&str; 6] = [
    "Windows 연동",
    "온기 버터",
    "블랙",
    "그레이",
    "라이트 블루",
    "웜 크림",
];
#[derive(Clone, Copy)]
pub struct Palette {
    pub canvas: Color32,
    pub surface: Color32,
    pub bar: Color32,
    pub panel: Color32,
    pub ink: Color32,
    pub dim: Color32,
    pub line: Color32,
    pub accent: Color32,
    pub primary: Color32,
    pub tint: Color32,
    pub dot: Color32,
    pub dark: bool,
}
fn rgb(n: u32) -> Color32 {
    Color32::from_rgb((n >> 16) as u8, (n >> 8) as u8, n as u8)
}
pub fn palette(id: usize, ctx: &Context) -> Palette {
    // 0~2는 기존 환경설정의 Windows, 밝게, 어둡게 순서를 유지한다.
    let i = if id == 0 {
        if ctx.system_theme() == Some(Theme::Dark) {
            2
        } else {
            1
        }
    } else {
        id
    };
    let [canvas, surface, bar, panel, ink, dim, line, accent, primary, tint, dot] = match i {
        2 => [
            0x12141a, 0x1e222d, 0x1e222d, 0x252b39, 0xf1f5f9, 0xb7c0d5, 0x424c64, 0xb1baff,
            0x5148dd, 0x353e67, 0x303746,
        ],
        3 => [
            0xeceef1, 0xffffff, 0xfbf9fb, 0xf5f6f8, 0x1f2328, 0x525d6a, 0xcbd1d9, 0x0068b5,
            0x006ec5, 0xe1effb, 0xcdd3dc,
        ],
        4 => [
            0xebf2fa, 0xffffff, 0xf7fafe, 0xeff6ff, 0x172e56, 0x465f80, 0xbed1e9, 0x1e50c4,
            0x245bdd, 0xdbeafe, 0xc2d5ed,
        ],
        5 => [
            0xf2ede4, 0xfffdfa, 0xfcf9f4, 0xf8f2e7, 0x30251e, 0x6e5743, 0xdacbb5, 0x994307,
            0xb45309, 0xfce6cd, 0xdacbb5,
        ],
        _ => [
            0xf5f3e1, 0xffffff, 0xffffff, 0xfcfaed, 0x0d1116, 0x273646, 0xcecab2, 0x214fee,
            0x2457f7, 0xe5ebff, 0xdcd8bf,
        ],
    }
    .map(rgb);
    Palette {
        canvas,
        surface,
        bar,
        panel,
        ink,
        dim,
        line,
        accent,
        primary,
        tint,
        dot,
        dark: i == 2,
    }
}
pub fn bold(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("ongi-bold".into()))
}
pub fn style(ctx: &Context, p: Palette, size: f32) {
    let mut v = if p.dark {
        Visuals::dark()
    } else {
        Visuals::light()
    };
    v.override_text_color = Some(p.ink);
    v.hyperlink_color = p.accent;
    v.selection.bg_fill = p.tint;
    v.selection.stroke = Stroke::new(1.5_f32, p.accent);
    v.panel_fill = p.surface;
    v.window_fill = p.surface;
    v.faint_bg_color = p.panel;
    v.extreme_bg_color = if p.dark { p.canvas } else { Color32::WHITE };
    v.window_stroke = Stroke::new(1.0_f32, p.line);
    v.window_corner_radius = CornerRadius::same(10);
    v.window_highlight_topmost = false;
    v.window_shadow = epaint::Shadow {
        offset: [0, 5],
        blur: 20,
        spread: 1,
        color: Color32::from_black_alpha(32),
    };
    let w = &mut v.widgets;
    w.noninteractive.bg_stroke = v.window_stroke;
    w.noninteractive.bg_fill = p.panel;
    w.noninteractive.fg_stroke.color = p.ink;
    for b in [&mut w.inactive, &mut w.hovered, &mut w.active, &mut w.open] {
        b.corner_radius = CornerRadius::same(5);
        b.expansion = 0.;
        b.bg_stroke = Stroke::new(1.0_f32, p.accent);
        b.bg_fill = p.tint;
        b.weak_bg_fill = p.tint;
        b.fg_stroke = Stroke::new(1.6_f32, p.accent);
    }
    w.inactive.bg_fill = v.extreme_bg_color;
    w.inactive.weak_bg_fill = p.bar;
    w.inactive.bg_stroke = Stroke::new(1.0_f32, p.line);
    w.inactive.fg_stroke.color = p.ink;
    ctx.set_visuals(v);
    ctx.style_mut(|s| {
        s.spacing.item_spacing = vec2(7., 6.);
        s.spacing.button_padding = vec2(10., 5.);
        s.spacing.interact_size.y = 26.;
        s.spacing.window_margin = Margin::same(12);
        for t in [TextStyle::Body, TextStyle::Button] {
            s.text_styles.insert(t, FontId::proportional(size));
        }
        s.text_styles.insert(TextStyle::Heading, bold(16.));
    });
}
// 원본 ongi-symbol.svg의 원과 두 곡선을 같은 좌표계로 그린다.
pub fn brand(ui: &mut Ui) {
    let (r, _) = ui.allocate_exact_size(vec2(26., 23.), Sense::hover());
    let p = ui.painter();
    let point = |x, y| r.center() + vec2(x - 256., y - 284.) / 16.;
    let mut curve = Vec::new();
    for i in 0..=48 {
        let t = (i as f32 - 24.).abs() / 24.;
        let u = 1. - t;
        let x = 3. * u * u * t * 98. + 3. * u * t * t * 176. + t * t * t * 176.;
        let y = u * u * u * 420. + 3. * u * u * t * 420. + 3. * u * t * t * 346. + t * t * t * 236.;
        curve.push(point(if i < 24 { 256. - x } else { 256. + x }, y));
    }
    let red = rgb(0xc9433a);
    for i in [0, 48] {
        p.circle_filled(curve[i], 1.75, red);
    }
    p.add(Shape::line(curve, Stroke::new(3.5_f32, red)));
    let c = point(256., 212.);
    let mut mesh = Mesh::default();
    mesh.colored_vertex(c, rgb(0xf88743));
    for i in 0..=32 {
        let v = Vec2::angled(i as f32 * std::f32::consts::TAU / 32.);
        let t = (v.x + v.y + 2.) * 0.25;
        mesh.colored_vertex(
            c + v * 5.75,
            Color32::from_rgb(
                (255. - 15. * t) as u8,
                (181. - 93. * t) as u8,
                (71. - 8. * t) as u8,
            ),
        );
        if i > 0 {
            mesh.add_triangle(0, i, i + 1);
        }
    }
    p.add(mesh);
}
pub fn primary(ui: &mut Ui, p: Palette, text: &str, width: f32, h: f32) -> Response {
    let size = ui.text_style_height(&TextStyle::Body).clamp(13., 14.);
    let res = ui.add(
        Button::new(RichText::new(text).font(bold(size)).color(Color32::WHITE))
            .min_size(vec2(width, h))
            .fill(p.primary)
            .stroke(Stroke::NONE)
            .corner_radius(7),
    );
    if res.hovered() || res.has_focus() {
        ui.painter().rect_stroke(
            res.rect.expand(2.),
            8.,
            Stroke::new(1.5_f32, p.accent),
            StrokeKind::Outside,
        );
    }
    res
}
pub fn tool_icon(p: &Painter, c: Pos2, id: usize, color: Color32) {
    let xy = |x:f32, y:f32| c + vec2(x - 10., y - 10.);
    let st = Stroke::new(1.55_f32, color);
    let line = |x, y, a, b| {
        p.line_segment([xy(x, y), xy(a, b)], st);
    };
    let rect = |x, y, a, b| {
        p.rect_stroke(
            Rect::from_min_max(xy(x, y), xy(a, b)),
            1.5,
            st,
            StrokeKind::Middle,
        );
    };
    match id {
        1 => {
            p.add(Shape::line(
                vec![
                    xy(2., 16.),
                    xy(2., 4.),
                    xy(8., 4.),
                    xy(10., 6.),
                    xy(17., 6.),
                    xy(17., 9.),
                ],
                st,
            ));
            p.add(Shape::closed_line(
                vec![xy(2., 16.), xy(5., 9.), xy(19., 9.), xy(16., 16.)],
                st,
            ));
        }
        2..=4 => {
            line(3., 13., 3., 17.);
            line(3., 17., 17., 17.);
            line(17., 17., 17., 13.);
            line(10., 2., 10., 13.);
            line(6., 9., 10., 13.);
            line(10., 13., 14., 9.);
            if id == 3 {
                line(2., 5., 6., 5.);
                line(4., 3., 4., 7.);
            }
            if id == 4 {
                rect(1., 2., 6., 7.);
            }
        }
        5 => {
            rect(3., 2., 15., 17.);
            line(6., 6., 12., 6.);
            line(6., 10., 10., 10.);
            p.circle_filled(xy(15., 14.), 5., p.ctx().style().visuals.panel_fill);
            line(11., 14., 19., 14.);
            line(15., 10., 15., 18.);
        }
        6 => {
            rect(5., 6., 15., 17.);
            line(3., 5., 17., 5.);
            line(8., 2., 12., 2.);
            line(8., 8., 8., 14.);
            line(12., 8., 12., 14.);
        }
        7 => {
            p.circle_stroke(c, 7.4, st);
            line(6., 10., 9., 13.);
            line(9., 13., 14., 7.);
        }
        8 => {
            p.circle_stroke(xy(8., 8.), 6., st);
            line(12.5, 12.5, 18., 18.);
        }
        9 => {
            for (y, x) in [(4., 7.), (10., 13.), (16., 6.)] {
                line(2., y, x - 2., y);
                line(x + 2., y, 18., y);
                p.circle_stroke(xy(x, y), 2., st);
            }
        }
        12 => {
            rect(2., 3., 8., 17.);
            rect(12., 3., 18., 17.);
        }
        13 => {
            rect(3., 2., 17., 18.);
            line(10.,4.,10.,9.); line(7.,6.,10.,9.); line(10.,9.,13.,6.);
            line(10.,16.,10.,11.);line(7.,14.,10.,11.);line(10.,11.,13.,14.);
        }
        _ => {
            rect(2., 3., 18., 17.);
            line(2., 7., 18., 7.);
            line(10., 9., 10., 15.);
            line(7., 12., 13., 12.);
        }
    }
}
pub fn tool(ui: &mut Ui, p: Palette, id: usize, title: &str, on: bool, compact: bool) -> Response {
    let galley = ui
        .painter()
        .layout_no_wrap(title.into(), FontId::proportional(13.), p.ink);
    let size = vec2(if compact { 34. } else { galley.size().x + 46. }, 31.);
    let (r, res) = ui.allocate_exact_size(size, if on { Sense::click() } else { Sense::hover() });
    res.widget_info(|| WidgetInfo::labeled(WidgetType::Button, on, title));
    let paint = ui.painter();
    let hot = on && (res.hovered() || res.has_focus());
    if hot {
        paint.rect_filled(r, 5., p.tint);
    }
    let color = if !on {
        p.dim.lerp_to_gamma(p.bar, 0.24)
    } else if id == 6 {
        if p.dark {
            rgb(0xff9a97)
        } else {
            rgb(0xb22c23)
        }
    } else if hot {
        p.accent
    } else {
        p.ink
    };
    tool_icon(
        paint,
        pos2(
            if compact {
                r.center().x
            } else {
                r.left() + 18.
            },
            r.center().y,
        ),
        id,
        color,
    );
    if !compact {
        paint.galley_with_override_text_color(
            pos2(r.left() + 33., r.center().y - galley.size().y / 2.),
            galley,
            color,
        );
    }
    res
}

// 작은 지퍼 모양을 그려 사진 뷰어의 시작 화면과 용도를 구별한다.
fn archive_mark(p: &Painter, c: Pos2, t: Palette) {
    let v = |x: f32, y: f32| c + vec2(x + 0.10 * y, y - 0.10 * x);
    let st = Stroke::new(2.1_f32, t.accent);
    let mut edge = Vec::new();
    for (x, y, a) in [
        (19., -18., -90.),
        (19., 18., 0.),
        (-19., 18., 90.),
        (-19., -18., 180.),
    ] {
        for k in 0..=6 {
            let d = Vec2::angled((a + k as f32 * 15.).to_radians()) * 6.;
            edge.push(v(x + d.x, y + d.y));
        }
    }
    p.add(Shape::convex_polygon(
        edge,
        t.tint,
        Stroke::new(1.3_f32, t.accent),
    ));
    for j in 0..5 {
        let x = if j % 2 == 0 { -2. } else { 2. };
        let y = -20. + j as f32 * 4.;
        p.line_segment(
            [v(x - 2.4, y), v(x + 2.4, y)],
            Stroke::new(2.8_f32, t.accent),
        );
    }
    p.add(Shape::closed_line(
        vec![
            v(-4., 0.),
            v(4., 0.),
            v(6., 12.),
            v(4., 14.),
            v(-4., 14.),
            v(-6., 12.),
        ],
        st,
    ));
    p.line_segment([v(-2., 10.), v(2., 10.)], st);
}
pub fn welcome(ui: &mut Ui, t: Palette, cmd: &mut Option<String>) {
    let bounds = ui.max_rect();
    let p = ui.painter().clone();
    let hover = ui.ctx().input(|i| !i.raw.hovered_files.is_empty());
    p.rect_filled(bounds, 0., t.canvas);
    let small = bounds.height() < 315.;
    let area = Rect::from_center_size(bounds.center(), vec2(426., if small { 216. } else { 266. }));
    // 온기 이미지 뷰어처럼 18 단위의 점무늬를 깐다.
    let mut y = bounds.top() + 9.;
    while y < bounds.bottom() {
        let mut x = bounds.left() + 9.;
        while x < bounds.right() {
            let q = pos2(x, y);
            if !area.contains(q) {
                p.circle_filled(q, 0.95, t.dot);
            }
            x += 18.;
        }
        y += 18.;
    }
    p.rect_filled(
        area.translate(vec2(0., 3.)),
        14.,
        Color32::from_black_alpha(10),
    );
    p.rect_filled(area, 14., t.surface);
    p.rect_stroke(
        area,
        14.,
        if hover {
            Stroke::new(2.0_f32, t.accent)
        } else {
            Stroke::new(1.0_f32, t.line)
        },
        StrokeKind::Inside,
    );
    let c = area.center();
    archive_mark(&p, pos2(c.x, area.top() + if small { 39. } else { 54. }), t);
    p.text(
        pos2(c.x, c.y - 13.),
        Align2::CENTER_CENTER,
        if hover {
            "여기에 놓으세요"
        } else {
            "압축파일을 열어보세요"
        },
        bold(if small { 23. } else { 28. }),
        t.ink,
    );
    p.text(
        pos2(c.x, c.y + 22.),
        Align2::CENTER_CENTER,
        "파일이나 폴더를 여기로 끌어다 놓으세요.",
        FontId::proportional(14.),
        t.dim,
    );
    let row = Rect::from_center_size(
        pos2(c.x, area.bottom() - if small { 36. } else { 52. }),
        vec2(306., 40.),
    );
    let mut u = ui.new_child(
        UiBuilder::new()
            .max_rect(row)
            .layout(Layout::left_to_right(Align::Center)),
    );
    u.spacing_mut().item_spacing.x = 10.;
    if primary(&mut u, t, "압축파일 열기", 148., 39.)
        .on_hover_text("Ctrl+O")
        .clicked()
    {
        *cmd = Some("열기".into());
    }
    if u.add(
        Button::new(RichText::new("새로 압축하기").font(bold(14.)))
            .min_size(vec2(148., 39.))
            .corner_radius(7),
    )
    .on_hover_text("Ctrl+N")
    .clicked()
    {
        *cmd = Some("새 압축".into());
    }
}
pub fn themes(ui: &mut Ui, current: &mut usize) {
    let ctx = ui.ctx().clone();
    let active = palette(*current, &ctx);
    let width = ((ui.available_width() - 20.) / 3.).floor();
    let compact = ctx.screen_rect().height() < 600.;
    let h = if compact { 76. } else { 108. };
    ui.add_space(3.);
    ui.label("테마를 선택하면 창과 작업 화면에 바로 반영됩니다.");
    ui.add_space(5.);
    for group in [[1, 3, 4], [5, 2, 0]] {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 9.;
            for id in group {
                let t = palette(id, &ctx);
                let (r, res) = ui.allocate_exact_size(vec2(width, h), Sense::click());
                res.widget_info(|| WidgetInfo::labeled(WidgetType::Button, true, NAMES[id]));
                if res.clicked() {
                    *current = id;
                    ctx.request_repaint();
                }
                let selected = *current == id;
                let p = ui.painter();
                let inside = r.shrink(5.);
                let mini = Rect::from_min_max(inside.min, inside.max - vec2(0., 26.));
                p.rect_filled(
                    r,
                    7.,
                    if selected {
                        active.tint
                    } else {
                        active.surface
                    },
                );
                p.rect_filled(mini, 4., t.canvas);
                p.rect_filled(
                    Rect::from_min_size(mini.min, vec2(mini.width(), 14.)),
                    3.,
                    t.bar,
                );
                p.rect_filled(
                    Rect::from_min_size(mini.min + vec2(5., 4.), vec2(22., 6.)),
                    2.,
                    t.primary,
                );
                for x in [32., 49., 66.] {
                    p.rect_filled(
                        Rect::from_min_size(mini.min + vec2(x, 6.), vec2(12., 2.)),
                        1.,
                        t.ink,
                    );
                }
                let sample = Rect::from_center_size(
                    mini.center() + vec2(0., 7.),
                    vec2(51., (mini.height() - 20.).min(34.)),
                );
                p.rect_filled(sample, 3., t.surface);
                p.rect_stroke(sample, 3., Stroke::new(1.0_f32, t.line), StrokeKind::Inside);
                p.rect_filled(
                    Rect::from_center_size(sample.center() - vec2(0., 4.), vec2(32., 2.)),
                    1.,
                    t.ink,
                );
                p.rect_filled(
                    Rect::from_center_size(sample.center() + vec2(0., 4.), vec2(22., 5.)),
                    1.,
                    t.primary,
                );
                let cy = r.bottom() - 16.;
                let dot = pos2(r.left() + 16., cy);
                p.circle_stroke(
                    dot,
                    6.,
                    Stroke::new(1.5_f32, if selected { active.accent } else { active.dim }),
                );
                if selected {
                    p.circle_filled(dot, 3.4, active.accent);
                }
                p.text(
                    pos2(r.left() + 29., cy),
                    Align2::LEFT_CENTER,
                    NAMES[id],
                    if selected {
                        bold(13.)
                    } else {
                        FontId::proportional(13.)
                    },
                    active.ink,
                );
                p.rect_stroke(
                    r,
                    7.,
                    Stroke::new(
                        if selected { 2.0_f32 } else { 1.0_f32 },
                        if selected || res.hovered() || res.has_focus() {
                            active.accent
                        } else {
                            active.line
                        },
                    ),
                    StrokeKind::Inside,
                );
            }
        });
        ui.add_space(3.);
    }
    ui.colored_label(
        active.dim,
        "‘확인’이나 ‘적용’으로 저장하고 ‘취소’로 되돌릴 수 있습니다.",
    );
}
