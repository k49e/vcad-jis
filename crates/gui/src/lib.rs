//! Native editor: keep vector geometry immutable, repaint just the paper dimensions.
use eframe::egui::{self as eg, Color32, FontId, Pos2, Shape, Stroke, Vec2};
use engineering::{Notation, PaperDim};
use rfd::FileDialog;
use serde_json::json;
use std::path::Path;
use std::path::PathBuf;
use vcad_jis_core::{bridge, edit, pipeline};
use vcad_jis_model::{engineering, Res, Settings};
use vcad_kernel_drafting::{LineClass as L, Point2D as P, *};
const ACCENT: Color32 = Color32::from_rgb(0, 107, 135);
type Undo = Vec<PaperDim>;
#[derive(Default)]
struct App {
    doc: Option<edit::Document>,
    folder: PathBuf,
    selected: Option<usize>,
    undo: Vec<Undo>,
    redo: Vec<Undo>,
    msg: String,
    zoom: f32,
    pan: Vec2,
    add: Option<Vec<[f64; 2]>>,
    vertical: bool,
    scale: f64,
    drag: bool,
    profile: usize,
    custom: Option<PathBuf>,
    standard: Option<PathBuf>,
    properties: bool,
    info: [String; 5],
    axis: usize,
    warnings: Vec<String>,
}
fn pick_folder(title: &str) -> Option<PathBuf> {
    FileDialog::new().set_title(title).pick_folder()
}
fn pick_file(ext: &str) -> Option<PathBuf> {
    FileDialog::new().add_filter(ext, &[ext]).pick_file()
}
fn dest(parent: &Path) -> PathBuf {
    let mut i = 1;
    loop {
        let p = parent.join(format!(
            "{}_製図_{i:03}",
            chrono::Local::now().format("%Y-%m-%d")
        ));
        if !p.exists() {
            return p;
        }
        i += 1
    }
}
impl App {
    fn load(&mut self, p: PathBuf) -> Res<()> {
        let doc = edit::Document::open(&p)?;
        let report = pipeline::load(&p.join("check.json"))?;
        self.warnings = serde_json::from_value(report["warnings"].clone())?;
        self.scale = doc.base.scale;
        self.folder = p;
        self.doc = Some(doc);
        self.undo.clear();
        self.redo.clear();
        self.selected = None;
        self.add = None;
        self.zoom = 1.;
        self.pan = Vec2::ZERO;
        self.msg = format!("読込済み    {}", self.folder.display());
        Ok(())
    }
    fn generate(&mut self, live: bool) -> Res<()> {
        let tmp = tempfile::tempdir()?;
        let input = if live {
            let f = tmp.path().join("part.stl");
            bridge::current(&f)?;
            f
        } else if let Some(f) = pick_file("stl") {
            f
        } else {
            return Ok(());
        };
        let Some(dir) = pick_folder("保存先を選択（新しい製図フォルダを作成）")
        else {
            return Ok(());
        };
        let mut profile = match self.profile {
            1 => pipeline::load(self.custom.as_deref().ok_or("設定JSONを選択")?)?,
            _ => json!({}),
        };
        if self.profile == 0 {
            for (key, value) in ["title", "number", "organization", "author", "date"]
                .iter()
                .zip(&self.info)
            {
                if !value.trim().is_empty() {
                    profile[*key] = json!(value.trim())
                }
            }
            if self.axis > 0 {
                profile["axis"] = json!(["", "x", "y", "z"][self.axis])
            }
        }
        let c = pipeline::settings(profile, self.standard.as_deref())?;
        let out = dest(&dir);
        pipeline::generate(&input, c, &out)?;
        self.load(out)
    }
    fn save(&mut self) -> Res<()> {
        let Some(doc) = &self.doc else { return Ok(()) };
        let p = dest(self.folder.parent().ok_or("保存先を選択")?);
        let report = doc.save(&p)?;
        self.warnings = serde_json::from_value(report["warnings"].clone())?;
        self.msg = format!(
            "別版を保存    {}    要確認 {}件",
            p.display(),
            report["warnings"].as_array().map_or(0, Vec::len)
        );
        self.folder = p;
        Ok(())
    }
    fn remember(&mut self, snapshot: Undo) {
        if self.undo.len() >= 80 {
            self.undo.remove(0);
        }
        self.undo.push(snapshot);
        self.redo.clear();
    }
    fn history(&mut self, redo: bool) {
        let Some(doc) = &mut self.doc else { return };
        let (from, to) = if redo {
            (&mut self.redo, &mut self.undo)
        } else {
            (&mut self.undo, &mut self.redo)
        };
        if let Some(state) = from.pop() {
            to.push(std::mem::replace(&mut doc.cfg.paper_dims, state));
            self.selected = None;
        }
    }
    fn header(&mut self, ui: &mut eg::Ui) -> Res<()> {
        ui.horizontal_wrapped(|ui| -> Res<()> {
            ui.heading(eg::RichText::new("vcad-jis").color(ACCENT).strong());
            ui.separator();
            eg::ComboBox::from_id_salt("profile").show_index(ui, &mut self.profile, 2, |i| {
                ["自動製図", "設定ファイル"][i]
            });
            if self.profile == 0
                && ui
                    .button("表題・軸")
                    .on_hover_text("次の自動製図の表題欄と軸方向")
                    .clicked()
            {
                self.properties = true
            }
            if self.profile == 1 && ui.button("設定 JSON").clicked() {
                self.custom = pick_file("json")
            }
            if ui
                .button(if self.standard.is_some() {
                    "規格を解除"
                } else {
                    "規格を選ぶ"
                })
                .on_hover_text("次に生成する図面に適用")
                .clicked()
            {
                self.standard = if self.standard.is_some() {
                    None
                } else {
                    pick_file("json")
                }
            }
            if ui.button("STL から製図").clicked() {
                self.generate(false)?
            }
            if ui.button("vcad から製図").clicked() {
                self.generate(true)?
            }
            if ui.button("図面を開く").clicked() {
                if let Some(p) = pick_folder("drawing.sheet.json があるフォルダ") {
                    self.load(p)?
                }
            }
            if self.doc.is_some() {
                ui.separator();
                if ui.button("元に戻す").clicked() {
                    self.history(false)
                }
                if ui.button("やり直す").clicked() {
                    self.history(true)
                }
                if ui
                    .button(eg::RichText::new("別版を保存  ⌘S").color(ACCENT).strong())
                    .clicked()
                {
                    self.save()?
                }
            }
            Ok(())
        })
        .inner
    }
    fn controls(&mut self, ui: &mut eg::Ui) -> Res<()> {
        let Some(doc) = &mut self.doc else {
            return Ok(());
        };
        let cfg = &mut doc.cfg;
        ui.heading(&cfg.title);
        ui.label(format!("{}   /   {}", cfg.number, cfg.standard.id));
        ui.horizontal(|ui| {
            if ui.small_button("全体表示").clicked() {
                self.zoom = 1.;
                self.pan = Vec2::ZERO
            }
            ui.add(eg::Slider::new(&mut self.zoom, 1.0..=6.0).suffix(" 倍"));
        });
        ui.separator();
        ui.horizontal(|ui| {
            ui.selectable_value(&mut self.vertical, false, "横");
            ui.selectable_value(&mut self.vertical, true, "縦");
            ui.label("尺度");
            ui.add(
                eg::DragValue::new(&mut self.scale)
                    .range(0.01..=100.)
                    .speed(0.1),
            );
        });
        if ui
            .button(if self.add.is_none() {
                "＋ 寸法を追加"
            } else {
                "追加を中止"
            })
            .clicked()
        {
            self.add = if self.add.is_some() {
                None
            } else {
                Some(vec![])
            }
        }
        if let Some(a) = &self.add {
            ui.colored_label(
                ACCENT,
                [
                    "始点をクリック",
                    "終点をクリック",
                    "寸法線を置く位置をクリック",
                ][a.len()],
            );
        }
        ui.separator();
        ui.strong(format!("寸法    {} 件", cfg.paper_dims.len()));
        eg::ScrollArea::vertical()
            .id_salt("list")
            .max_height(176.)
            .show(ui, |ui| {
                for (i, d) in cfg.paper_dims.iter().enumerate() {
                    let mut s = empty();
                    let name = d
                        .place(&mut s, cfg)
                        .map(|z| z.label)
                        .unwrap_or_else(|_| "要修正".into());
                    if ui
                        .selectable_label(
                            self.selected == Some(i),
                            format!(
                                "{:02}     {}      {}",
                                i + 1,
                                if d.vertical { "↕" } else { "↔" },
                                name
                            ),
                        )
                        .clicked()
                    {
                        self.selected = Some(i);
                        self.add = None
                    }
                }
            });
        let mut change = None;
        if let Some(i) = self.selected.filter(|i| *i < cfg.paper_dims.len()) {
            let mut d = cfg.paper_dims[i].clone();
            let mut changed = false;
            ui.separator();
            ui.strong(format!("寸法 {:02}  の編集", i + 1));
            for (key, v) in [
                ("線の位置", &mut d.at),
                ("文字の移動", &mut d.notation.shift),
                ("尺度", &mut d.scale),
            ] {
                ui.horizontal(|ui| {
                    ui.label(key);
                    changed |= ui.add(eg::DragValue::new(v).speed(0.1)).changed()
                });
            }
            ui.horizontal(|ui| {
                ui.label("記号");
                for p in ["", "⌀", "M"] {
                    if ui
                        .selectable_label(d.prefix == p, if p.is_empty() { "なし" } else { p })
                        .clicked()
                    {
                        d.prefix = p.into();
                        d.notation = Notation {
                            thread_pitch: if p == "M" {
                                let j = usize::from(d.vertical);
                                let nominal = (d.a[j] - d.b[j]).abs() / d.scale;
                                cfg.standard
                                    .thread_pitch_mm
                                    .iter()
                                    .find(|[dia, _]| (dia - nominal).abs() < 1e-9)
                                    .map(|pair| pair[1])
                            } else {
                                None
                            },
                            shift: d.notation.shift,
                            ..Default::default()
                        };
                        changed = true
                    }
                }
            });
            if let Some(p) = &mut d.notation.thread_pitch {
                ui.horizontal(|ui| {
                    ui.label("ピッチ");
                    changed |= ui.add(eg::DragValue::new(p).speed(0.1)).changed()
                });
            } else {
                let n = &mut d.notation;
                let mut mode = if n.reference {
                    1
                } else if n.pm.is_some() {
                    2
                } else if n.fit.is_some() {
                    3
                } else if n.limits.is_some() {
                    4
                } else {
                    0
                };
                if eg::ComboBox::from_label("公差")
                    .show_index(ui, &mut mode, 5, |j| {
                        ["指定なし", "参考寸法", "±", "はめあい", "上下偏差"][j]
                    })
                    .changed()
                {
                    *n = Notation {
                        shift: n.shift,
                        reference: mode == 1,
                        pm: (mode == 2).then_some(0.05),
                        fit: if mode == 3 {
                            cfg.standard.fit_offsets_um.keys().next().cloned()
                        } else {
                            None
                        },
                        limits: (mode == 4).then_some([0., 0.03]),
                        ..Default::default()
                    };
                    changed = true;
                }
                if let Some(pm) = &mut n.pm {
                    changed |= ui.add(eg::DragValue::new(pm).speed(0.001)).changed()
                }
                if let Some(l) = &mut n.limits {
                    for (v, label) in l.iter_mut().zip(["下", "上"]) {
                        ui.horizontal(|ui| {
                            ui.label(label);
                            changed |= ui.add(eg::DragValue::new(v).speed(0.001)).changed();
                        });
                    }
                }
                if let Some(f) = &mut n.fit {
                    ui.horizontal_wrapped(|ui| {
                        for key in cfg.standard.fit_offsets_um.keys() {
                            changed |= ui.selectable_value(f, key.clone(), key).changed()
                        }
                    });
                }
            }
            if changed {
                d.place(&mut empty(), cfg)?;
                change = Some(cfg.paper_dims.clone());
                cfg.paper_dims[i] = d
            }
            if ui.button("寸法を削除").clicked() {
                change = Some(cfg.paper_dims.clone());
                cfg.paper_dims.remove(i);
                self.selected = None
            }
        }
        ui.separator();
        ui.label("数字をドラッグして移動。背景をドラッグして表示位置を調整。");
        ui.collapsing(
            format!("保存時の確認事項  {} 件", self.warnings.len()),
            |ui| {
                for w in &self.warnings {
                    ui.label(w);
                }
            },
        );
        if let Some(prev) = change {
            self.remember(prev)
        }
        Ok(())
    }
    fn canvas(&mut self, ui: &mut eg::Ui) -> Res<()> {
        let Some(doc) = &mut self.doc else {
            ui.vertical_centered(|ui| {
                ui.add_space(ui.available_height() * 0.32);
                ui.heading("部品から A3 図面を作成");
                ui.add_space(10.);
                ui.label("上の「STL から製図」または「vcad から製図」を選択");
                ui.label("保存した図面の寸法は「図面を開く」から調整できます。");
            });
            return Ok(());
        };
        let (resp, painter) = ui.allocate_painter(ui.available_size(), eg::Sense::click_and_drag());
        let rect = resp.rect;
        let k = (rect.width() / 430.).min(rect.height() / 307.) * self.zoom;
        let origin = rect.center() - Vec2::new(210., 148.5) * k + self.pan;
        let pos = |p: P| origin + Vec2::new(p.x as f32, 297. - p.y as f32) * k;
        painter.rect_filled(
            eg::Rect::from_min_size(origin, Vec2::new(420., 297.) * k),
            1.,
            Color32::WHITE,
        );
        paint(&painter, &doc.base.sheet, &doc.cfg, k, pos, false);
        let mut targets = vec![];
        for (i, d) in doc.cfg.paper_dims.iter().enumerate() {
            let mut s = empty();
            d.place(&mut s, &doc.cfg)?;
            targets.push(pos(s.texts[0].position));
            paint(&painter, &s, &doc.cfg, k, pos, self.selected == Some(i));
        }
        if resp.hovered() {
            let z = ui.input(|i| i.zoom_delta());
            if z != 1. {
                self.zoom = (self.zoom * z).clamp(1., 6.)
            }
        }
        let Some(mouse) = resp.interact_pointer_pos().or_else(|| resp.hover_pos()) else {
            return Ok(());
        };
        let pick = |p: Pos2| {
            targets
                .iter()
                .enumerate()
                .min_by(|(_, a), (_, b)| a.distance(p).total_cmp(&b.distance(p)))
                .filter(|(_, a)| a.distance(p) < 18.)
                .map(|(j, _)| j)
        };
        let mut history = None;
        if let Some(points) = &mut self.add {
            let q = (mouse - origin) / k;
            let mut here = P::new(q.x as f64, 297. - q.y as f64);
            let mut min = 9.;
            for p in doc
                .base
                .sheet
                .lines
                .iter()
                .flat_map(|l| [l.start, l.end])
                .chain(doc.base.sheet.arcs.iter().flat_map(|t| {
                    let o = t.arc.center;
                    let r = t.arc.radius;
                    [
                        o,
                        P::new(o.x + r, o.y),
                        P::new(o.x - r, o.y),
                        P::new(o.x, o.y + r),
                        P::new(o.x, o.y - r),
                    ]
                }))
            {
                let dist = pos(p).distance(mouse);
                if dist < min {
                    min = dist;
                    here = p
                }
            }
            painter.circle_stroke(pos(here), 5., Stroke::new(1.5, ACCENT));
            for p in points.iter() {
                painter.circle_filled(pos(P::new(p[0], p[1])), 3., ACCENT);
            }
            if resp.clicked() {
                if points.len() < 2 {
                    points.push([here.x, here.y])
                } else {
                    let d = PaperDim {
                        a: points[0],
                        b: points[1],
                        scale: self.scale,
                        vertical: self.vertical,
                        at: if self.vertical { here.x } else { here.y },
                        prefix: String::new(),
                        notation: Default::default(),
                    };
                    d.place(&mut empty(), &doc.cfg)?;
                    history = Some(doc.cfg.paper_dims.clone());
                    self.selected = Some(doc.cfg.paper_dims.len());
                    doc.cfg.paper_dims.push(d);
                    self.add = None
                }
            }
        } else {
            if resp.clicked() {
                self.selected = pick(mouse)
            }
            if resp.drag_started() {
                self.selected = pick(ui.input(|i| i.pointer.press_origin().unwrap_or(mouse)));
                self.drag = self.selected.is_some();
                if self.drag {
                    history = Some(doc.cfg.paper_dims.clone())
                }
            }
            if resp.dragged() {
                let delta = resp.drag_delta();
                if let Some(i) = self.selected.filter(|_| self.drag) {
                    let mut d = doc.cfg.paper_dims[i].clone();
                    let dx = (delta.x / k) as f64;
                    let dy = (-delta.y / k) as f64;
                    d.at += if d.vertical { dx } else { dy };
                    d.notation.shift += if d.vertical { dy } else { dx };
                    if d.place(&mut empty(), &doc.cfg).is_ok() {
                        doc.cfg.paper_dims[i] = d
                    }
                } else {
                    self.pan += delta
                }
            }
            if resp.drag_stopped() {
                self.drag = false
            }
        }
        if let Some(p) = history {
            self.remember(p)
        }
        Ok(())
    }
}
fn empty() -> DrawingSheet {
    let mut s = DrawingSheet::new(SheetSize::A3);
    s.lines.clear();
    s
}
fn paint(
    p: &eg::Painter,
    s: &DrawingSheet,
    c: &Settings,
    k: f32,
    pos: impl Fn(P) -> Pos2,
    selected: bool,
) {
    let ink = if selected {
        Color32::from_rgb(0, 125, 193)
    } else {
        Color32::from_gray(26)
    };
    let draw = |l: L, points: Vec<Pos2>| {
        let stroke = Stroke::new((k * c.weight(l) as f32).max(0.62), ink);
        let pat = l.dash_pattern_mm();
        if pat.is_empty() {
            p.add(Shape::line(points, stroke));
        } else {
            let v: Vec<_> = pat.iter().map(|x| *x as f32 * k).collect();
            let (d, g): (Vec<_>, Vec<_>) = v.chunks_exact(2).map(|x| (x[0], x[1])).unzip();
            p.extend(Shape::dashed_line_with_offset(&points, stroke, &d, &g, 0.));
        }
    };
    for l in &s.lines {
        draw(l.class, vec![pos(l.start), pos(l.end)])
    }
    for a in &s.arcs {
        let r = &a.arc;
        let n = (r.radius * k as f64).clamp(24., 400.) as usize;
        draw(
            a.class,
            (0..=n)
                .map(|i| {
                    let t = r.start_angle + (r.end_angle - r.start_angle) * i as f64 / n as f64;
                    pos(P::new(
                        r.center.x + r.radius * t.cos(),
                        r.center.y + r.radius * t.sin(),
                    ))
                })
                .collect(),
        )
    }
    for tr in &s.polygons {
        p.add(Shape::convex_polygon(
            tr.points.iter().copied().map(&pos).collect(),
            ink,
            Stroke::NONE,
        ));
    }
    for t in &s.texts {
        let g = p.layout_no_wrap(
            t.text.clone(),
            FontId::proportional((t.height as f32 * k * 1.26).max(3.)),
            ink,
        );
        let delta = Vec2::new(
            -0.5 * g.size().x * t.alignment.dxf_horizontal() as f32,
            -0.5 * g.size().y * (3. - t.alignment.dxf_vertical() as f32),
        );
        let phi = -t.rotation as f32;
        let orig = pos(t.position) + eg::emath::Rot2::from_angle(phi) * delta;
        p.add(eg::epaint::TextShape::new(orig, g, ink).with_angle(phi));
    }
}
impl eframe::App for App {
    fn update(&mut self, ctx: &eg::Context, _: &mut eframe::Frame) {
        if ctx.input_mut(|i| i.consume_key(eg::Modifiers::COMMAND, eg::Key::S)) {
            if let Err(e) = self.save() {
                self.msg = e.to_string()
            }
        }
        if ctx.input_mut(|i| i.consume_key(eg::Modifiers::COMMAND, eg::Key::Z)) {
            self.history(false)
        }
        if ctx.input(|i| i.key_pressed(eg::Key::Escape)) {
            self.add = None;
        }
        eg::TopBottomPanel::top("nav").show(ctx, |ui| {
            ui.add_space(6.);
            if let Err(e) = self.header(ui) {
                self.msg = e.to_string()
            }
            ui.add_space(6.);
        });
        eg::Window::new("次の自動製図に適用")
            .open(&mut self.properties)
            .resizable(false)
            .show(ctx, |ui| {
                eg::Grid::new("info").spacing([14., 9.]).show(ui, |ui| {
                    for (s, v) in ["品名", "図番", "所属", "製図者", "作成日"]
                        .iter()
                        .zip(&mut self.info)
                    {
                        ui.label(*s);
                        ui.text_edit_singleline(v);
                        ui.end_row();
                    }
                    ui.label("軸方向");
                    eg::ComboBox::from_id_salt("axis")
                        .show_index(ui, &mut self.axis, 4, |i| ["自動判定", "X", "Y", "Z"][i]);
                    ui.end_row();
                });
                ui.label("閉じると次の自動製図に反映します。");
            });
        eg::TopBottomPanel::bottom("status").show(ctx, |ui| {
            ui.label(&self.msg);
        });
        if self.doc.is_some() {
            eg::SidePanel::right("controls")
                .default_width(250.)
                .show(ctx, |ui| {
                    eg::ScrollArea::vertical().show(ui, |ui| {
                        if let Err(e) = self.controls(ui) {
                            self.msg = e.to_string()
                        }
                    });
                });
        }
        eg::CentralPanel::default()
            .frame(eg::Frame::new().fill(Color32::from_rgb(221, 229, 234)))
            .show(ctx, |ui| {
                if let Err(e) = self.canvas(ui) {
                    self.msg = e.to_string()
                }
            });
    }
}
pub fn open(folder: Option<PathBuf>) -> Res<()> {
    let font = vcad_jis_export::font()?.into_owned();
    let mut app = App {
        msg: "A3  /  mm     保存時は別フォルダを作成".into(),
        zoom: 1.,
        info: [
            String::new(),
            String::new(),
            String::new(),
            String::new(),
            chrono::Local::now().format("%Y-%m-%d").to_string(),
        ],
        ..Default::default()
    };
    if let Some(f) = folder {
        app.load(f)?
    }
    let opts = eframe::NativeOptions {
        viewport: eg::ViewportBuilder::default()
            .with_inner_size([1160., 720.])
            .with_min_inner_size([840., 540.]),
        ..Default::default()
    };
    eframe::run_native(
        "vcad-jis   |   機械製図",
        opts,
        Box::new(move |cc| {
            let mut fonts = eg::FontDefinitions::default();
            fonts
                .font_data
                .insert("jp".into(), eg::FontData::from_owned(font).into());
            fonts
                .families
                .get_mut(&eg::FontFamily::Proportional)
                .unwrap()
                .insert(0, "jp".into());
            cc.egui_ctx.set_fonts(fonts);
            cc.egui_ctx.set_visuals(eg::Visuals::light());
            Ok(Box::new(app))
        }),
    )
    .map_err(|e| e.to_string().into())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn drag_undo_redo_add_and_reopen() {
        let tmp = tempfile::tempdir().unwrap();
        let out = tmp.path().join("drawing");
        let part = tmp.path().join("shaft.stl");
        std::fs::write(
            &part,
            vcad_jis_geometry::samples::bytes(vcad_jis_geometry::samples::shaft(96)),
        )
        .unwrap();
        pipeline::generate(&part, Settings::default(), &out).unwrap();
        let mut app = App::default();
        app.load(out).unwrap();
        let ctx = eg::Context::default();
        let mut target = Pos2::ZERO;
        let mut frame = |app: &mut App, events| {
            let input = eg::RawInput {
                screen_rect: Some(eg::Rect::from_min_size(Pos2::ZERO, Vec2::new(860., 614.))),
                events,
                ..Default::default()
            };
            let _ = ctx.run(input, |ctx| {
                eg::CentralPanel::default()
                    .frame(eg::Frame::NONE)
                    .show(ctx, |ui| {
                        let doc = app.doc.as_ref().unwrap();
                        let mut sheet = empty();
                        doc.cfg.paper_dims[0].place(&mut sheet, &doc.cfg).unwrap();
                        let p = sheet.texts[0].position;
                        target = Pos2::new(10. + p.x as f32 * 2., 604. - p.y as f32 * 2.);
                        app.canvas(ui).unwrap();
                    });
            });
            target
        };
        let down = |pos, pressed| eg::Event::PointerButton {
            pos,
            button: eg::PointerButton::Primary,
            pressed,
            modifiers: eg::Modifiers::NONE,
        };
        let p = frame(&mut app, vec![]);
        let end = p + Vec2::new(10., -6.);
        let at = |app: &App| app.doc.as_ref().unwrap().cfg.paper_dims[0].at;
        let start = at(&app);
        frame(&mut app, vec![eg::Event::PointerMoved(p), down(p, true)]);
        frame(&mut app, vec![eg::Event::PointerMoved(end)]);
        frame(&mut app, vec![down(end, false)]);
        assert_eq!(app.selected, Some(0));
        assert!((at(&app) - start - 3.).abs() < 0.01);
        app.history(false);
        assert_eq!(at(&app), start);
        app.history(true);
        assert!((at(&app) - start - 3.).abs() < 0.01);
        app.add = Some(vec![]);
        for (x, y) in [(50., 90.), (90., 90.), (70., 65.)] {
            let pos = Pos2::new(10. + x * 2., 604. - y * 2.);
            frame(
                &mut app,
                vec![eg::Event::PointerMoved(pos), down(pos, true)],
            );
            frame(&mut app, vec![down(pos, false)]);
        }
        let doc = app.doc.as_ref().unwrap();
        assert_eq!(doc.cfg.paper_dims.len(), 9);
        assert_eq!(
            doc.cfg.paper_dims[8]
                .place(&mut empty(), &doc.cfg)
                .unwrap()
                .label,
            "20"
        );
        app.history(false);
        app.save().unwrap();
        let reread = edit::Document::open(&app.folder).unwrap();
        assert_eq!(reread.cfg.paper_dims.len(), 8);
        assert_eq!(reread.cfg.paper_dims[0].at, at(&app));
    }
}
