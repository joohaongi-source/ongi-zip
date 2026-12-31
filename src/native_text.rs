//! Windows 글꼴의 작은 획을 실제 화면 배율에서 맞춘다.
//! 글자 배치, 선택 영역, 단축키 및 입력 처리는 기존 egui가 담당한다.
use eframe::egui::{self, *};
use std::{collections::HashMap, ptr::null_mut};
use windows_sys::Win32::Graphics::Gdi::*;
const SIDE: usize = 1024;

#[derive(Clone, Copy, Hash, PartialEq, Eq)]
struct Key {
    ch: char,
    px: i32,
    heavy: bool,
    korean: bool,
}

#[derive(Clone, Copy)]
struct Cell {
    uv: Rect,
    offset: Vec2,
    size: Vec2,
}

#[derive(Default)]
pub struct Lettering {
    map: HashMap<Key, Cell>,
    page: Option<TextureHandle>,
    x: usize,
    y: usize,
    height: usize,
    full: bool,
}

impl Lettering {
    pub fn paint(&mut self, ctx: &Context) {
        let scale = ctx.pixels_per_point();
        if self.full {
            self.map.clear();
            self.x = 0;
            self.y = 0;
            self.height = 0;
            self.full = false;
        }
        let tex = self
            .page
            .get_or_insert_with(|| {
                ctx.load_texture(
                    "Windows text",
                    ColorImage::new([SIDE, SIDE], Color32::TRANSPARENT),
                    TextureOptions::NEAREST,
                )
            })
            .id();
        let mut layers = ctx.memory(|m| m.layer_ids().collect::<Vec<_>>());
        if !layers.contains(&LayerId::background()) {
            layers.push(LayerId::background());
        }
        let mut updates = vec![];
        ctx.graphics_mut(|graphics|{
    for layer in layers{
     if let Some(list)=graphics.get_mut(layer){
       for i in 0..list.next_idx().0{
        list.mutate_shape(egui::layers::ShapeIdx(i),|item|{
          let Shape::Text(t)=&item.shape else{return};
          if t.angle!=0.||t.galley.job.sections.len()!=1||!t.underline.is_empty(){return}
          // 선택 배경과 밑줄이 합성된 텍스트는 원래 그리기 경로로 보낸다.
          if t.galley.rows.iter().any(|row|row.visuals.glyph_vertex_range.start!=0
            ||row.visuals.glyph_vertex_range.end!=row.visuals.mesh.vertices.len()){return}
          let format=&t.galley.job.sections[0].format;
          if format.italics||format.background!=Color32::TRANSPARENT||!format.underline.is_empty()||!format.strikethrough.is_empty(){return}
          let font=&format.font_id;
          let px=(font.size*scale).round() as i32;
          if !(10..=48).contains(&px)||font.family==FontFamily::Monospace{return}
          let heavy=matches!(&font.family,FontFamily::Name(n) if n.as_ref()=="ongi-bold");
          // 쓸 수 없는 항목은 egui가 글자 꼭짓점 색만 흐리게 하므로 원래 색이 아닌 그 색을 따른다.
          let drawn=t.galley.rows.iter().flat_map(|r|r.visuals.mesh.vertices.first()).next().map(|v|v.color);
          let mut color=t.override_text_color.or(drawn).unwrap_or(format.color);
          if color==Color32::PLACEHOLDER{color=t.fallback_color;}
          color=color.gamma_multiply(t.opacity_factor);
          let mut mesh=Mesh::with_texture(tex);
          for row in &t.galley.rows{
           if !row.rect.translate(t.pos.to_vec2()).intersects(item.clip_rect){continue}
           for glyph in &row.glyphs{
             let ch=glyph.chr;
             if ch.is_whitespace(){continue}
             let korean=matches!(ch,'가'..='힣'|'ㄱ'..='ㆎ');
             // 다른 언어, 이모지, 특수 기호는 기존 글꼴 대체 경로를 유지한다.
             if !korean&&!ch.is_ascii_graphic()&&!"·…–—‘’“”›↑".contains(ch){return}
             let key=Key{ch,px,heavy,korean:korean||heavy};
             let cell=if let Some(v)=self.map.get(&key){*v}else{
               let Some((image,offset))=raster(key) else{return};
               let [w,h]=image.size;
               if self.x+w>SIDE{self.y+=self.height+1;self.height=0;self.x=0;}
               if self.y+h>SIDE{self.full=true;return}
               let size=vec2(w as f32,h as f32);
               let uv=Rect::from_min_size(pos2(self.x as f32,self.y as f32)/SIDE as f32,size/SIDE as f32);
               updates.push(([self.x,self.y],image));
               self.x+=w+1;self.height=self.height.max(h);
               let c=Cell{uv,offset,size};self.map.insert(key,c);c
             };
             let pt=t.pos+glyph.pos.to_vec2();
             let pos=pos2((pt.x*scale).round(),(pt.y*scale).round())+cell.offset;
             mesh.add_rect_with_uv(Rect::from_min_size(pos/scale,cell.size/scale),cell.uv,color);
           }
          }
          if !mesh.is_empty(){item.shape=Shape::mesh(mesh);}
        });
       }
     }
    }
   });
        // 텍스처 변경은 egui 그래픽 잠금을 해제한 뒤 적용한다.
        if let Some(handle) = self.page.as_mut() {
            for (pos, image) in updates {
                handle.set_partial(pos, image, TextureOptions::NEAREST);
            }
        }
    }
}

// 화면 캡처가 아닌 메모리 비트맵에 글자 한 개만 렌더링한다.
// 색 번짐 방지를 위해 RGB 서브픽셀을 하나의 투명도 값으로 합친다.
fn raster(key: Key) -> Option<(ColorImage, Vec2)> {
    let face = if key.korean {
        "Malgun Gothic"
    } else {
        "Segoe UI"
    };
    let family: Vec<u16> = face.encode_utf16().chain([0]).collect();
    let n = key.px + 12;
    let base = key.px + 3;
    let mut bitmap = BITMAPINFO::default();
    let header = &mut bitmap.bmiHeader;
    header.biSize = std::mem::size_of::<BITMAPINFOHEADER>() as u32;
    header.biWidth = n;
    header.biHeight = -n;
    header.biPlanes = 1;
    header.biBitCount = 32;
    let mut data = null_mut();
    // SAFETY: 길이가 제한된 32비트 DIB이며 동기화 뒤 선택을 해제하고 핸들을 반환한다.
    unsafe {
        let dc = CreateCompatibleDC(null_mut());
        if dc.is_null() {
            return None;
        }
        let bmp = CreateDIBSection(dc, &bitmap, DIB_RGB_COLORS, &mut data, null_mut(), 0);
        let font = CreateFontW(
            -key.px,
            0,
            0,
            0,
            if key.heavy { 700 } else { 400 },
            0,
            0,
            0,
            DEFAULT_CHARSET as u32,
            0,
            0,
            CLEARTYPE_NATURAL_QUALITY,
            0,
            family.as_ptr(),
        );
        let mut out = None;
        if !font.is_null() && !bmp.is_null() && !data.is_null() {
            let old_b = SelectObject(dc, bmp);
            let old_f = SelectObject(dc, font);
            if !old_b.is_null() && !old_f.is_null() {
                SetTextAlign(dc, TA_BASELINE);
                SetBkColor(dc, 0xffffff);
                SetTextColor(dc, 0);
                std::ptr::write_bytes(data.cast::<u8>(), 255, (n * n * 4) as usize);
                let code = key.ch as u16;
                let ok = TextOutW(dc, 4, base, &code, 1);
                if GdiFlush() != 0 && ok != 0 {
                    let buf = std::slice::from_raw_parts(data.cast::<u8>(), (n * n * 4) as usize);
                    let mut image = ColorImage::new([n as usize, n as usize], Color32::TRANSPARENT);
                    for (px, c) in image.pixels.iter_mut().zip(buf.chunks_exact(4)) {
                        // 수직 획은 중심 화소를 우선한다. 좌우 번짐을 억제하고
                        // 작은 글자의 약한 획만 보강해 글자 안쪽 여백을 남긴다.
                        let coverage = 255 - (c[0] as i32 + 6 * c[1] as i32 + c[2] as i32) / 8;
                        let a = if key.px <= 19 && !key.heavy {
                            ((coverage - 27) * 255 / 162).clamp(0,255) as u8
                        } else {
                            ((coverage - 18) * 255 / 215).clamp(0,255) as u8
                        };
                        *px = Color32::from_rgba_premultiplied(a, a, a, a);
                    }
                    out = Some((image, vec2(-4., -base as f32)));
                }
            }
            if !old_f.is_null() {
                SelectObject(dc, old_f);
            }
            if !old_b.is_null() {
                SelectObject(dc, old_b);
            }
        }
        DeleteDC(dc);
        if !font.is_null() {
            DeleteObject(font);
        }
        if !bmp.is_null() {
            DeleteObject(bmp);
        }
        out
    }
}
