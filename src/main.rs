#![cfg_attr(target_os = "windows", windows_subsystem = "windows")]
use eframe::egui::{self, FontData, FontDefinitions, FontFamily, ViewportCommand};
use std::{io::BufWriter, path::{Path, PathBuf}};
#[allow(dead_code,unused_imports)] mod engine;
mod flow;
mod preview;
mod appearance;
#[cfg(windows)]
mod native_text;
mod legacy;
mod rar;
mod iso;
mod password;
mod shell;
mod deploy;
mod open_item;
mod drag_out;
mod reveal;
#[cfg(debug_assertions)] mod qa;

fn main() -> eframe::Result<()> {
    deploy::setup();
    let mut args = std::env::args_os().skip(1);
    let output = args.find(|x| x == "--screenshot").map(|_| {
        PathBuf::from(args.next().expect("--screenshot requires a PNG path"))
    });
    #[cfg(debug_assertions)] if output.is_some(){qa::run();}
    // 같은 묶음을 다른 창이 맡았으면 창을 띄우지 않고 끝낸다.
    let Ok(mut launch) = flow::launch(std::env::args_os().skip(1).collect()) else { return Ok(()) };
    let mut options = eframe::NativeOptions::default();
    let cfg = engine::Settings::load();
    let small = launch.as_ref().and_then(|(flag, _)| flow::small(flag, &cfg));
    options.viewport = if small.is_some() {
        // 우클릭 작업은 진행 막대가 있는 작은 창만 띄운다. 크기는 내용에 맞춰 스스로 바꾼다.
        options.centered = true;
        egui::ViewportBuilder::default().with_inner_size(preview::small::first_size(&cfg))
            .with_resizable(false).with_maximize_button(false)
    } else {
        egui::ViewportBuilder::default()
            .with_inner_size([1200.0, 740.0]).with_min_inner_size([780.0, 490.0])
            .with_drag_and_drop(true)
    };
    if let Ok(icon) = eframe::icon_data::from_png_bytes(include_bytes!("ongi.png")) {
        options.viewport = options.viewport.with_icon(icon);
    }
    if output.is_some() {
        options.viewport = options.viewport.with_active(false);
        #[cfg(target_os = "windows")]
        { options.viewport = options.viewport.with_window_level(egui::WindowLevel::AlwaysOnBottom); }
        #[cfg(target_os = "macos")]
        { options.event_loop_builder = Some(Box::new(|builder| {
            use winit::platform::macos::EventLoopBuilderExtMacOS;
            builder.with_activate_ignoring_other_apps(false);
        })); }
    }
    let mut screen = preview::Screen::default();
    screen.launch = launch.take();
    screen.small = small;
    let early = if output.is_none() { screen.head_start() } else { None };
    // 창은 닫혔거나 뜨지 않았고, 탐색기에서 결과를 골라 주는 일만 잠깐 기다린다.
    let reveal = || reveal::finish(preview::REVEAL);
    if screen.over() { reveal(); return Ok(()) }
    screen.may_leave();
    let over = std::rc::Rc::new(std::cell::Cell::new(false));
    let told = over.clone();
    let shown = eframe::run_native("ONGI ZIP  ·  온기집", options, Box::new(move |cc| {
        screen.stay();
        // 창을 준비하는 사이에 끝났으면 빈 창을 잠깐 보여 주지 않고 바로 마친다.
        if screen.over() { told.set(true); return Err("작업을 마쳤습니다".into()) }
        let ctx = &cc.egui_ctx;
        let mut fonts = FontDefinitions::default();
        // 한글 글꼴은 설치된 시스템 글꼴을 읽어 사용하며 별도로 배포하지 않습니다.
        let windows = PathBuf::from(std::env::var_os("WINDIR").unwrap_or_else(|| "C:\\Windows".into()));
        for path in [windows.join("Fonts/malgun.ttf"), windows.join("Fonts/gulim.ttc"),
            PathBuf::from("/System/Library/Fonts/AppleSDGothicNeo.ttc"),
            PathBuf::from("/usr/share/fonts/truetype/nanum/NanumGothic.ttf")] {
            if let Ok(bytes) = std::fs::read(path) {
                fonts.font_data.insert("ko".into(), FontData::from_owned(bytes).into());
                for family in [FontFamily::Proportional, FontFamily::Monospace] {
                    fonts.families.entry(family).or_default().push("ko".into());
                }
                break;
            }
        }
        if let Ok(bytes) = std::fs::read(windows.join("Fonts/segoeui.ttf")) {
            fonts.font_data.insert("segoe".into(), FontData::from_owned(bytes).into());
            fonts.families.entry(FontFamily::Proportional).or_default().insert(0,"segoe".into());
        }
        let mut strong = fonts.families[&FontFamily::Proportional].clone();
        if let Ok(bytes) = std::fs::read(windows.join("Fonts/malgunbd.ttf")) {
            fonts.font_data.insert("ko-bold".into(), FontData::from_owned(bytes).into());
            strong.insert(0, "ko-bold".into());
        }
        fonts.families.insert(FontFamily::Name("ongi-bold".into()), strong);
        ctx.set_fonts(fonts);
        Ok(Box::new(Review { screen, output, frames: 0,
            #[cfg(windows)]
            lettering: Default::default(),
            #[cfg(windows)]
            caption: None,
        }))
    }));
    reveal();
    if over.get() { return Ok(()) }
    if let (Err(_), Some(job)) = (&shown, early) {
        // 창을 띄우지 못했으면 먼저 시작한 작업을 취소하고, 임시 파일을 치울 시간을 준다.
        job.lock().unwrap().cancel = true;
        for _ in 0..500 {
            if std::sync::Arc::strong_count(&job) == 1 { break }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
    }
    shown
}

struct Review {
    #[cfg(windows)]
    lettering: native_text::Lettering,
    /// 마지막으로 제목 줄에 칠한 색.
    #[cfg(windows)]
    caption: Option<(egui::Color32, egui::Color32)>,
    screen: preview::Screen,
    output: Option<PathBuf>,
    frames: u32,
}

/// 제목 줄을 화면 위쪽과 같은 색으로 맞춘다. Windows 11에만 있는 기능이라, 안 되는 곳에서는 원래 색이 남는다.
#[cfg(windows)]
fn caption(frame: &eframe::Frame, color: (egui::Color32, egui::Color32), last: &mut Option<(egui::Color32, egui::Color32)>) {
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};
    use windows_sys::Win32::Graphics::Dwm::{DwmSetWindowAttribute, DWMWA_CAPTION_COLOR, DWMWA_TEXT_COLOR};
    if last.replace(color) == Some(color) { return }
    let Ok(handle) = frame.window_handle() else { return };
    let RawWindowHandle::Win32(h) = handle.as_raw() else { return };
    let [back, text] = [color.0, color.1].map(|c| u32::from_le_bytes([c.r(), c.g(), c.b(), 0]));
    for (what, value) in [(DWMWA_CAPTION_COLOR, back), (DWMWA_TEXT_COLOR, text)] {
        // SAFETY: 이 프로그램이 띄운 창에 4바이트 색 값 하나만 넘긴다.
        unsafe { DwmSetWindowAttribute(h.hwnd.get() as _, what as u32, (&value as *const u32).cast(), 4); }
    }
}

impl eframe::App for Review {
    fn raw_input_hook(&mut self, _: &egui::Context, raw: &mut egui::RawInput) {
        self.screen.menu_input(raw);
    }
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        #[cfg(debug_assertions)]
        let qa_mode=self.output.is_some()&&qa::ui_mode();
        #[cfg(debug_assertions)]
        if qa_mode{self.screen.inspect_frame(ctx,self.frames);}
        self.screen.tow(ctx);
        self.screen.draw(ctx);
        #[cfg(windows)]
        caption(_frame, self.screen.caption(ctx), &mut self.caption);
        #[cfg(windows)]
        self.lettering.paint(ctx);
        if let Some(path) = &self.output {
            self.frames += 1;
            let shot = ctx.input(|i| i.events.iter().find_map(|e| match e {
                egui::Event::Screenshot { image, .. } => Some(image.clone()),
                _ => None,
            }));
            #[cfg(debug_assertions)]
            if qa_mode && self.frames<117 {
                if let Some(image)=shot {
                    let slot=(self.frames-1)/15;
                    let dest=Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("시험화면-{slot}.png"));
                    save_png(&dest,&image).expect("시험화면");
                }
                if self.frames%15==12{ctx.send_viewport_cmd(ViewportCommand::Screenshot(Default::default()));}
                ctx.request_repaint();return;
            }
            if let Some(image) = shot {
                if let Err(err) = save_png(path, &image) {
                    eprintln!("PNG 저장 실패: {err}");
                    std::process::exit(1);
                }
                ctx.send_viewport_cmd(ViewportCommand::Close);
                return;
            }
            if self.frames == 120 || self.frames == 180 {
                ctx.send_viewport_cmd(ViewportCommand::Screenshot(Default::default()));
            }
            if self.frames > 360 { std::process::exit(2); }
            ctx.request_repaint();
        }
    }
}

fn save_png(path: &Path, image: &egui::ColorImage) -> Result<(), Box<dyn std::error::Error>> {
    if let Some(dir) = path.parent().filter(|p| !p.as_os_str().is_empty()) {
        std::fs::create_dir_all(dir)?;
    }
    let bytes: Vec<u8> = image.pixels.iter().flat_map(|p| p.to_srgba_unmultiplied()).collect();
    let out = BufWriter::new(std::fs::File::create(path)?);
    let mut encoder = png::Encoder::new(out, image.width() as u32, image.height() as u32);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    let mut writer = encoder.write_header()?;
    writer.write_image_data(&bytes)?;
    writer.finish()?;
    Ok(())
}
