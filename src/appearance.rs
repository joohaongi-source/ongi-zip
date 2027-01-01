//! 온기 이미지 뷰어와 캡처 도구의 공통 색상, 아이콘, 화면 구성.
use eframe::egui::*;

pub const NAMES: [&str; 7] = [
    "Windows 연동",
    "온기 버터",
    "블랙",
    "그레이",
    "라이트 블루",
    "웜 크림",
    "짙은 남색",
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
    /// 큰 아이콘 줄과 제목 줄의 바탕. 테마를 가장 크게 구별하는 색이다.
    pub deep: Color32,
    /// deep 위에 쓰는 글자색.
    pub on: Color32,
    /// 아이콘을 모두 같은 색으로 그린다.
    pub mono: bool,
    pub dark: bool,
}
impl Palette {
    /// 강조하지 않는 단추와 머리 부분의 옅은 바탕.
    pub fn soft(&self) -> Color32 {
        self.line.lerp_to_gamma(self.surface, 0.42)
    }
    /// 큰 아이콘의 바탕색.
    pub fn tile(&self, group: usize) -> Color32 {
        if self.mono {
            rgb(0x7b8490)
        } else if self.dark && group == 6 {
            rgb(0x5a5f6a)
        } else {
            hue(group)
        }
    }
    /// 고른 폴더 줄의 바탕색. 위에는 흰 글자를 쓴다.
    pub fn picked(&self) -> Color32 {
        if self.dark || self.on != Color32::WHITE { self.primary } else { self.deep }
    }
    /// 위쪽 줄에서 마우스를 올린 단추의 바탕.
    pub fn glow(&self) -> Color32 {
        self.on.gamma_multiply(0.12)
    }
}
fn rgb(n: u32) -> Color32 {
    Color32::from_rgb((n >> 16) as u8, (n >> 8) as u8, n as u8)
}
pub fn palette(id: usize, ctx: &Context) -> Palette {
    // 0~2는 기존 환경설정의 Windows, 밝게, 어둡게 순서를 유지한다.
    let i = if id == 0 && ctx.system_theme() == Some(Theme::Dark) { 2 } else { id };
    // 이름만 다르고 비슷해 보이지 않도록 위쪽 줄, 옆 칸, 강조색을 테마마다 다르게 둔다.
    let [canvas, surface, bar, panel, ink, dim, line, accent, primary, tint, dot] = match i {
        // Windows 기본 창처럼 밝은 회백색
        0 => [
            0xf0f3f7, 0xffffff, 0xfbfcfd, 0xf6f7f9, 0x1a1a1a, 0x4b5563, 0xd3d8de, 0x005fb8,
            0x005fb8, 0xd9eafb, 0xc8d0d9,
        ],
        // 푸른 기가 없는 검정
        2 => [
            0x000000, 0x121212, 0x242426, 0x1e1e20, 0xf5f5f5, 0xbcbcc2, 0x4a4a50, 0x7cc4ff,
            0x0b6bcb, 0x173f66, 0x4a4a50,
        ],
        // 아이콘까지 무채색
        3 => [
            0xd6d9dd, 0xf3f4f5, 0xe9ebed, 0xdfe2e5, 0x1b1e22, 0x454c55, 0xb3b9c1, 0x343b44,
            0x4a525c, 0xc6ccd4, 0xb3b9c1,
        ],
        4 => [
            0xdff1ff, 0xffffff, 0xf1f9ff, 0xe0f2ff, 0x0b2a45, 0x3a5a78, 0xaed6f5, 0x0264a8,
            0x0b6fbf, 0xbfe3ff, 0xaed6f5,
        ],
        5 => [
            0xefe0cb, 0xfffaf2, 0xf9efe0, 0xf4e5d0, 0x33211a, 0x6b4a38, 0xdcc3a6, 0x9a3412,
            0xb5451b, 0xffd9bd, 0xdcc3a6,
        ],
        6 => [
            0xeaeff5, 0xffffff, 0xf3f5f8, 0xf0f3f7, 0x16202f, 0x465464, 0xcdd5df, 0x245fb8,
            0x2a69c4, 0xd6e6fb, 0xc5d0dd,
        ],
        _ => [
            0xfff3c4, 0xfffdf5, 0xfff9e3, 0xfff2c2, 0x2b2108, 0x665323, 0xe5cf88, 0x8a5200,
            0x96590a, 0xffe594, 0xe5cf88,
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
        deep: rgb(match i {
            0 => 0xe3e8ee,
            2 => 0x000000,
            3 => 0x555b63,
            4 => 0x9fd4fc,
            5 => 0x6b3f2a,
            6 => 0x1d3557,
            _ => 0xfcd34d,
        }),
        on: if matches!(i, 2 | 3 | 5 | 6) { Color32::WHITE } else { ink },
        mono: i == 3,
        dark: i == 2,
    }
}
/// 지금 화면에 쓰는 색.
pub fn now(ui: &Ui) -> Palette {
    ui.data(|d| d.get_temp(Id::new("palette"))).unwrap_or_else(|| palette(6, ui.ctx()))
}
pub fn bold(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("ongi-bold".into()))
}
pub fn style(ctx: &Context, p: Palette, size: f32) {
    ctx.data_mut(|d| d.insert_temp(Id::new("palette"), p));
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
    v.window_corner_radius = CornerRadius::same(14);
    v.window_highlight_topmost = false;
    v.window_shadow = epaint::Shadow {
        offset: [0, 8],
        blur: 28,
        spread: 1,
        color: Color32::from_black_alpha(32),
    };
    let w = &mut v.widgets;
    w.noninteractive.bg_stroke = v.window_stroke;
    w.noninteractive.bg_fill = p.panel;
    // 창이 떠 있을 때 뒤쪽을 이 색으로 흐리게 한다.
    w.noninteractive.weak_bg_fill = p.panel;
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
    w.inactive.bg_stroke = Stroke::new(1.0_f32, p.line.lerp_to_gamma(p.dim, 0.35));
    w.inactive.fg_stroke.color = p.ink;
    ctx.set_visuals(v);
    ctx.style_mut(|s| {
        s.spacing.item_spacing = vec2(8., 7.);
        s.spacing.button_padding = vec2(12., 5.);
        s.spacing.interact_size.y = 29.;
        s.spacing.window_margin = Margin::same(18);
        for t in [TextStyle::Body, TextStyle::Button] {
            s.text_styles.insert(t, FontId::proportional(size));
        }
        s.text_styles.insert(TextStyle::Heading, bold(16.));
    });
}
// 원본 ongi-symbol.svg의 원과 두 곡선을 같은 좌표계로 그린다.
pub fn brand(ui: &mut Ui) {
    let (r, _) = ui.allocate_exact_size(vec2(32., 29.), Sense::hover());
    let p = ui.painter();
    // 짙은 바탕에서도 빨간 획이 또렷하게 보이도록 흰 바탕을 깐다.
    p.rect_filled(r, 8., Color32::WHITE);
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
/// 폭을 넘으면 …로 줄여 한 줄로 그린다. align은 0 왼쪽, 1 오른쪽. 그린 자리를 돌려준다.
pub fn line(p: &Painter, at: Pos2, width: f32, align: f32, text: &str, font: FontId, color: Color32) -> Rect {
    let mut job = text::LayoutJob::simple_singleline(text.to_owned(), font, color);
    job.wrap = text::TextWrapping::truncate_at_width(width.max(1.));
    let g = p.ctx().fonts(|f| f.layout_job(job));
    let r = Rect::from_min_size(pos2(at.x - g.size().x * align, at.y - g.size().y / 2.), g.size());
    p.galley(r.min, g, color);
    r
}
pub fn primary(ui: &mut Ui, p: Palette, text: &str, width: f32, h: f32) -> Response {
    button(ui, p, text, vec2(width, h), true)
}
/// 글자만 있는 단추. 가장 중요한 것만 strong으로 그린다.
pub fn button(ui: &mut Ui, p: Palette, text: &str, size: Vec2, strong: bool) -> Response {
    let look = if strong { (p.primary, Color32::WHITE) } else { (p.soft(), p.ink) };
    action(ui, p, usize::MAX, text, size, 7., look)
}
/// 바탕을 채운 단추. look은 바탕색과 글자색, 그림이 없으면 id에 usize::MAX를 넣는다.
pub fn action(ui: &mut Ui, p: Palette, id: usize, text: &str, size: Vec2, round: f32, look: (Color32, Color32)) -> Response {
    let g = ui.painter().layout_no_wrap(text.into(), bold(if size.y > 40. { 15. } else { 13.5 }), look.1);
    let icon = if id == usize::MAX { 0. } else { 28. };
    let size = vec2(size.x.max(g.size().x + icon + 28.), size.y);
    let (r, res) = ui.allocate_exact_size(size, Sense::click());
    let on = ui.is_enabled();
    res.widget_info(|| WidgetInfo::labeled(WidgetType::Button, on, text));
    let hot = on && (res.hovered() || res.has_focus());
    let down = on && res.is_pointer_button_down_on();
    let fill = look.0.lerp_to_gamma(p.ink, if down { 0.18 } else if hot { 0.09 } else { 0. });
    let paint = ui.painter();
    paint.rect_filled(r, round, fill);
    if res.has_focus() {
        paint.rect_stroke(r.expand(2.), round + 2., Stroke::new(1.5_f32, p.accent), StrokeKind::Outside);
    }
    let x = r.center().x - (g.size().x + icon) / 2.;
    if icon > 0. {
        glyph(paint, pos2(x + 9., r.center().y), id, look.1, 1., 1.8);
    }
    paint.galley(pos2(x + icon, r.center().y - g.size().y / 2.), g, look.1);
    res
}
/// 네모 칸이 뚜렷한 확인란.
pub fn check(ui: &mut Ui, p: Palette, value: &mut bool, text: &str) -> Response {
    let g = ui.painter().layout_no_wrap(text.into(), TextStyle::Body.resolve(ui.style()), p.ink);
    let (r, mut res) = ui.allocate_exact_size(vec2(g.size().x + 26., 30.), Sense::click());
    if res.clicked() {
        *value = !*value;
        res.mark_changed();
    }
    res.widget_info(|| WidgetInfo::selected(WidgetType::Checkbox, true, *value, text));
    let paint = ui.painter();
    let b = Rect::from_center_size(pos2(r.left() + 9., r.center().y), vec2(18., 18.));
    let hot = res.hovered() || res.has_focus();
    paint.rect_filled(b, 4., if *value { p.primary } else { p.surface });
    let edge = if *value || hot { p.accent } else { p.dim.gamma_multiply(0.75) };
    paint.rect_stroke(b, 4., Stroke::new(1.5_f32, edge), StrokeKind::Inside);
    if *value {
        tick(paint, b.center(), 0.5, 2., Color32::WHITE);
    }
    paint.galley(pos2(r.left() + 26., r.center().y - g.size().y / 2.), g, p.ink);
    res
}
pub fn tick(p: &Painter, c: Pos2, scale: f32, width: f32, color: Color32) {
    let at = |x: f32, y: f32| c + vec2(x, y) * scale;
    p.add(Shape::line(vec![at(-8., 0.5), at(-2.5, 6.), at(8.5, -6.)], Stroke::new(width, color)));
}
/// 진행 막대.
pub fn bar(ui: &mut Ui, p: Palette, value: Option<f32>, h: f32) {
    let (all, _) = ui.allocate_exact_size(vec2(ui.available_width(), h), Sense::hover());
    let paint = ui.painter();
    paint.rect_filled(all, h / 2., p.tint.lerp_to_gamma(p.line, 0.35));
    let done = Rect::from_min_size(all.min, vec2(all.width() * value.unwrap_or(0.), h));
    paint.with_clip_rect(done.intersect(ui.clip_rect())).rect_filled(all, h / 2., p.primary);
}
/// 20칸짜리 그림을 scale배로 그린다.
pub fn glyph(p: &Painter, c: Pos2, id: usize, color: Color32, scale: f32, width: f32) {
    let xy = |x: f32, y: f32| c + vec2(x - 10., y - 10.) * scale;
    let st = Stroke::new(width, color);
    let path = |v: &[(f32, f32)]| {
        p.add(Shape::line(v.iter().map(|q| xy(q.0, q.1)).collect(), st));
    };
    let rect = |x, y, a, b| {
        p.rect_stroke(Rect::from_min_max(xy(x, y), xy(a, b)), 1.8 * scale, st, StrokeKind::Middle);
    };
    match id {
        // 열기
        1 => {
            path(&[(2.5, 16.), (2.5, 4.), (8., 4.), (10., 6.), (16.5, 6.), (16.5, 9.)]);
            path(&[(2.5, 16.), (5.5, 9.), (19., 9.), (16., 16.), (2.5, 16.)]);
        }
        // 압축 풀기, 자동 풀기
        2 | 3 => {
            path(&[(3., 13.), (3., 17.), (17., 17.), (17., 13.)]);
            let top = if id == 3 { 6. } else { 2.5 };
            path(&[(10., top), (10., 12.5)]);
            path(&[(6., 8.8), (10., 12.8), (14., 8.8)]);
            if id == 3 {
                path(&[(2., 5.), (6.4, 5.)]);
                path(&[(4.2, 2.8), (4.2, 7.2)]);
            }
        }
        // 선택 풀기
        4 => {
            for y in [4., 10., 16.] {
                path(&[(2., y), (3.7, y + 1.7), (6.6, y - 1.7)]);
                path(&[(10., y), (18., y)]);
            }
        }
        // 파일 추가
        5 => {
            path(&[(8.5, 18.), (4., 18.), (4., 2.), (11., 2.), (16., 7.), (16., 9.5)]);
            path(&[(11., 2.), (11., 7.), (16., 7.)]);
            path(&[(14.5, 12.), (14.5, 18.5)]);
            path(&[(11.2, 15.2), (17.8, 15.2)]);
        }
        // 파일 삭제
        6 => {
            path(&[(3., 5.), (17., 5.)]);
            path(&[(7.3, 5.), (7.3, 2.4), (12.7, 2.4), (12.7, 5.)]);
            path(&[(4.8, 5.), (5.7, 17.6), (14.3, 17.6), (15.2, 5.)]);
            path(&[(8.4, 8.5), (8.4, 14.)]);
            path(&[(11.6, 8.5), (11.6, 14.)]);
        }
        // 검사
        7 => {
            p.circle_stroke(c, 7.6 * scale, st);
            path(&[(6.4, 10.2), (9., 12.8), (13.8, 7.4)]);
        }
        // 찾기
        8 => {
            p.circle_stroke(xy(8.5, 8.5), 5.6 * scale, st);
            path(&[(12.7, 12.7), (17.5, 17.5)]);
        }
        // 환경설정
        9 => {
            for (y, x) in [(4., 12.5), (10., 7.), (16., 14.)] {
                path(&[(2., y), (x - 2.1, y)]);
                path(&[(x + 2.1, y), (18., y)]);
                p.circle_stroke(xy(x, y), 2.1 * scale, st);
            }
        }
        // 분할 압축, 분할 합치기
        12 => {
            rect(2.5, 3., 8.3, 17.);
            rect(11.7, 3., 17.5, 17.);
        }
        13 => {
            rect(3., 2.5, 17., 17.5);
            path(&[(10., 4.5), (10., 8.6)]);
            path(&[(7.6, 6.4), (10., 8.8), (12.4, 6.4)]);
            path(&[(10., 15.5), (10., 11.4)]);
            path(&[(7.6, 13.6), (10., 11.2), (12.4, 13.6)]);
        }
        // 일괄 풀기
        14 => {
            path(&[(6., 5.), (6., 2.5), (17.5, 2.5), (17.5, 14.), (15., 14.)]);
            rect(2.5, 6., 14., 17.5);
            path(&[(8.25, 8.5), (8.25, 14.)]);
            path(&[(6., 12.), (8.25, 14.2), (10.5, 12.)]);
        }
        // 위로
        15 => {
            path(&[(10., 17.), (10., 3.5)]);
            path(&[(5., 8.5), (10., 3.5), (15., 8.5)]);
        }
        // 최근 파일
        16 => {
            p.circle_stroke(c, 7.6 * scale, st);
            path(&[(10., 5.6), (10., 10.3), (13.2, 12.2)]);
        }
        // 새 압축
        _ => {
            path(&[(10., 3.5), (10., 16.5)]);
            path(&[(3.5, 10.), (16.5, 10.)]);
        }
    }
}
/// 바탕 없이 그림과 이름만 있는 도구 단추. compact면 그림만 그린다.
pub fn tool(ui: &mut Ui, p: Palette, id: usize, title: &str, on: bool, compact: bool) -> Response {
    let g = ui.painter().layout_no_wrap(title.into(), FontId::proportional(13.5), p.ink);
    let size = vec2(if compact { 36. } else { g.size().x + 46. }, 36.);
    let (r, res) = ui.allocate_exact_size(size, if on { Sense::click() } else { Sense::hover() });
    res.widget_info(|| WidgetInfo::labeled(WidgetType::Button, on, title));
    let paint = ui.painter();
    let hot = on && (res.hovered() || res.has_focus());
    if hot {
        paint.rect_filled(r, 9., p.tint);
    }
    let color = if !on { p.dim.gamma_multiply(0.7) } else if hot { p.accent } else { p.ink };
    let x = if compact { r.center().x } else { r.left() + 19. };
    glyph(paint, pos2(x, r.center().y), id, color, 0.88, 1.6);
    if !compact {
        paint.galley_with_override_text_color(pos2(r.left() + 35., r.center().y - g.size().y / 2.), g, color);
    }
    res
}
/// 큰 아이콘 줄의 아이콘 색. 쓰임새가 같은 것끼리 같은 색을 쓴다.
pub fn hue(group: usize) -> Color32 {
    rgb([0xdb5a22, 0xb47a0c, 0x2f7de1, 0x2f7de1, 0x218a62, 0xc9433a, 0x50688c][group.min(6)])
}
/// 짙은 바탕 위에 놓는 큰 아이콘 단추.
pub fn big(ui: &mut Ui, p: Palette, id: usize, title: &str, fill: Color32, on: bool, width: f32) -> Response {
    let (r, res) = ui.allocate_exact_size(vec2(width, 76.), if on { Sense::click() } else { Sense::hover() });
    res.widget_info(|| WidgetInfo::labeled(WidgetType::Button, on, title));
    let paint = ui.painter();
    if on && (res.hovered() || res.has_focus()) {
        paint.rect_filled(r, 10., p.glow());
    }
    let fade = if on { 1. } else { 0.5 };
    let c = pos2(r.center().x, r.top() + 27.);
    paint.rect_filled(Rect::from_center_size(c, vec2(40., 40.)), 11., fill.gamma_multiply(fade));
    glyph(paint, c, id, Color32::WHITE.gamma_multiply(fade), 1.06, 2.);
    let g = paint.layout_no_wrap(title.into(), FontId::proportional(13.), if on { p.on } else { p.on.gamma_multiply(0.66) });
    paint.galley(pos2(r.center().x - g.size().x / 2., r.bottom() - 17. - g.size().y / 2.), g, p.on);
    res
}
pub fn folder(p: &Painter, c: Pos2, size: f32) {
    let k = size / 24.;
    let at = |x: f32, y: f32| c + vec2(x - 12., y - 12.) * k;
    p.rect_filled(Rect::from_min_max(at(2., 4.5), at(11.2, 13.)), 2. * k, rgb(0xe0a02c));
    p.rect_filled(Rect::from_min_max(at(2., 6.8), at(22., 14.)), 2. * k, rgb(0xe0a02c));
    p.rect_filled(Rect::from_min_max(at(2., 8.6), at(22., 20.)), 2. * k, rgb(0xf7c352));
}
/// 확장자에 따라 색과 무늬가 다른 파일 그림.
pub fn page(p: &Painter, c: Pos2, size: f32, ext: &str) {
    let (color, sign) = match ext {
        "jpg" | "jpeg" | "png" | "gif" | "bmp" | "webp" | "svg" | "heic" | "psd" | "ico" | "tif" | "tiff" => (0x1f86c7, 1),
        "xls" | "xlsx" | "csv" | "cell" | "ods" => (0x1b8a4b, 2),
        "mp3" | "wav" | "flac" | "m4a" | "ogg" | "aac" | "wma" | "mid" => (0x8a4fc2, 3),
        "mp4" | "mkv" | "avi" | "mov" | "wmv" | "webm" | "m4v" => (0xc23d78, 4),
        "pdf" => (0xcf3a30, 0),
        "doc" | "docx" | "odt" | "rtf" => (0x2b62c9, 0),
        "hwp" | "hwpx" => (0x1787a8, 0),
        "ppt" | "pptx" | "show" => (0xd0601f, 0),
        "zip" | "7z" | "rar" | "alz" | "egg" | "tar" | "gz" | "iso" | "cab" | "xz" | "zst" | "bz2" | "tar.gz" => (0xb9820f, 5),
        "exe" | "msi" | "bat" | "cmd" | "dll" | "com" => (0x45536a, 6),
        _ => (0x66758c, 0),
    };
    let k = size / 24.;
    let at = |x: f32, y: f32| c + vec2(x - 12., y - 12.) * k;
    p.add(Shape::convex_polygon(
        [(5., 2.), (14.5, 2.), (20., 7.5), (20., 21.), (19., 22.), (5., 22.), (4., 21.), (4., 3.)].map(|q| at(q.0, q.1)).to_vec(),
        rgb(color),
        Stroke::NONE,
    ));
    p.add(Shape::convex_polygon(vec![at(14.5, 2.), at(20., 7.5), at(14.5, 7.5)], Color32::from_white_alpha(140), Stroke::NONE));
    let st = Stroke::new(1.5 * k, Color32::WHITE);
    let path = |v: &[(f32, f32)]| {
        p.add(Shape::line(v.iter().map(|q| at(q.0, q.1)).collect(), st));
    };
    let fill = |v: &[(f32, f32)]| {
        p.add(Shape::convex_polygon(v.iter().map(|q| at(q.0, q.1)).collect(), Color32::WHITE, Stroke::NONE));
    };
    match sign {
        1 => {
            fill(&[(6.3, 18.7), (10.2, 12.8), (14., 18.7)]);
            fill(&[(11., 18.7), (14.5, 14.8), (17.8, 18.7)]);
            p.circle_filled(at(15.2, 11.2), 1.4 * k, Color32::WHITE);
        }
        2 => {
            path(&[(7.3, 11.3), (16.7, 11.3), (16.7, 18.7), (7.3, 18.7), (7.3, 11.3)]);
            path(&[(7.3, 15.), (16.7, 15.)]);
            path(&[(12., 11.3), (12., 18.7)]);
        }
        3 => {
            p.circle_filled(at(9.3, 17.6), 1.9 * k, Color32::WHITE);
            path(&[(10.8, 17.6), (10.8, 10.6), (15.2, 12.6)]);
        }
        4 => fill(&[(9.3, 11.), (16.2, 15.), (9.3, 19.)]),
        5 => {
            for y in [5., 8., 11.] {
                path(&[(9., y), (11., y)]);
                path(&[(11., y + 1.5), (13., y + 1.5)]);
            }
            path(&[(9.4, 15.), (12.6, 15.), (12.6, 18.6), (9.4, 18.6), (9.4, 15.)]);
        }
        6 => path(&[(7.5, 12.), (10.5, 15.), (7.5, 18.), (7.5, 18.)]),
        _ => {
            for (y, x) in [(12., 16.), (15., 16.), (18., 13.)] {
                path(&[(8., y), (x, y)]);
            }
        }
    }
}
/// 압축파일을 나타내는 지퍼 그림.
pub fn archive_mark(p: &Painter, c: Pos2, size: f32, t: Palette) {
    let k = size / 64.;
    p.rect_filled(Rect::from_center_size(c, Vec2::splat(size)), 16. * k, t.primary);
    let at = |x: f32, y: f32| c + vec2(x, y) * k;
    let st = Stroke::new(3.6 * k, Color32::WHITE);
    for j in 0..4 {
        let x = if j % 2 == 0 { -3.6 } else { 0.8 };
        let y = -19. + j as f32 * 6.;
        p.line_segment([at(x, y), at(x + 4.6, y)], st);
    }
    p.rect_stroke(Rect::from_min_max(at(-5.5, 6.5), at(5.5, 18.)), 3. * k, st, StrokeKind::Middle);
}

pub fn welcome(ui: &mut Ui, t: Palette, cmd: &mut Option<String>) {
    let bounds = ui.max_rect();
    let p = ui.painter().clone();
    let hover = ui.ctx().input(|i| !i.raw.hovered_files.is_empty());
    p.rect_filled(bounds, 0., t.canvas);
    let small = bounds.height() < 315.;
    let area = Rect::from_center_size(bounds.center(), vec2(452., if small { 222. } else { 292. }));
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
        20.,
        Color32::from_black_alpha(10),
    );
    p.rect_filled(area, 20., t.surface);
    p.rect_stroke(
        area,
        20.,
        if hover {
            Stroke::new(2.0_f32, t.accent)
        } else {
            Stroke::new(1.0_f32, t.line)
        },
        StrokeKind::Inside,
    );
    let c = area.center();
    archive_mark(&p, pos2(c.x, area.top() + if small { 42. } else { 64. }), if small { 50. } else { 66. }, t);
    p.text(
        pos2(c.x, c.y - if small { 13. } else { 11. }),
        Align2::CENTER_CENTER,
        if hover {
            "여기에 놓으세요"
        } else {
            "압축파일을 열어보세요"
        },
        bold(if small { 21. } else { 26. }),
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
        vec2(330., 42.),
    );
    let mut u = ui.new_child(
        UiBuilder::new()
            .max_rect(row)
            .layout(Layout::left_to_right(Align::Center)),
    );
    u.spacing_mut().item_spacing.x = 10.;
    for (id, text, a, tip) in [(1, "압축파일 열기", "열기", "Ctrl+O"), (0, "새로 압축하기", "새 압축", "Ctrl+N")] {
        let look = if id == 1 { (t.primary, Color32::WHITE) } else { (t.soft(), t.ink) };
        if action(&mut u, t, id, text, vec2(160., 42.), 12., look).on_hover_text(tip).clicked() {
            *cmd = Some(a.into());
        }
    }
}
pub fn themes(ui: &mut Ui, current: &mut usize) {
    let ctx = ui.ctx().clone();
    let active = palette(*current, &ctx);
    let width = ((ui.available_width() - 20.) / 3.).floor();
    let compact = ctx.screen_rect().height() < 600.;
    let h = if compact { 70. } else { 96. };
    ui.add_space(3.);
    ui.label("테마를 선택하면 창과 작업 화면에 바로 반영됩니다.");
    ui.add_space(5.);
    for group in [&[6, 1, 3][..], &[4, 5, 2], &[0]] {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 9.;
            for &id in group {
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
                p.rect_filled(mini, 4., t.surface);
                p.rect_filled(Rect::from_min_size(mini.min, vec2(mini.width() * 0.26, mini.height())), 4., t.panel);
                p.rect_filled(Rect::from_min_size(mini.min, vec2(mini.width(), 19.)), 4., t.deep);
                for (k, n) in [0, 1, 2, 4, 5, 6].into_iter().enumerate() {
                    let at = mini.min + vec2(6. + k as f32 * 14., 5.);
                    p.rect_filled(Rect::from_min_size(at, vec2(9., 9.)), 2.5, t.tile(n));
                }
                let sample = Rect::from_center_size(
                    mini.center() + vec2(0., 10.),
                    vec2(51., (mini.height() - 27.).min(34.)),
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
