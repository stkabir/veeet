//! Panel de ajustes a la derecha.
//!
//! Dos estados: un *handle* discreto (menú cerrado) y el panel completo, con
//! la escena y su estado, los ajustes rápidos y las secciones en chips.

use eframe::egui::{
    self, Align, Color32, Id, Label, Layout, Popup, Rect, Response, RichText, Sense, Stroke,
    StrokeKind, Ui, UiBuilder, pos2, vec2,
};

use super::menu::{self, Lead};
use super::scene::{self, Item, Kind, Row};
use super::theme::{
    BRAND_BLUE, BRAND_CYAN, BRAND_VIOLET, EDGE_HOVER, EDGE_REST, INK, INK_FAINT, INK_MUTED,
    INK_SOFT, OBSIDIAN, apply_style, body, display, hairline, mono, with_alpha,
};
use super::widgets::{
    Glyph, Title, Was, accent_button, choice_row, draw_preset_icon, field_label, fmt_2_dec,
    fmt_secs, fmt_times, ghost_button, group_label, icon_button, mark_changed, nav_chip,
    paint_glyph, seg_button, segments, slider, slider_fmt, slider_row, slider_u32, slider_u32_row,
    toggle, toggle_row,
};
use super::{MenuAction, MenuTab, ResetTo, TabGroup};
use crate::audio::AudioApp;
use crate::config::{
    CaptureMode, ColorMode, Config, VisualCfg, VisualPreset, WindowMode, range as r, shuffle_range,
};
use crate::picture::ImageData;
use crate::preset::{Entry, Origin, PresetStore, SceneState};
use crate::update::{CURRENT_VERSION, UpdateState};
use crate::visual::SceneGroup;

/// Panel derecho: angosto, para que el visualizador siga siendo lo principal.
const RAIL_WIDTH: f32 = 300.0;
const MARGIN: f32 = 16.0;
/// Pie del panel: una línea de estado.
const FOOTER_H: f32 = 26.0;
/// Opacidad del fondo del panel: se ve el visualizador detrás.
const PANEL_ALPHA: u8 = 150;

/// Lo que el dock muestra del estado de la app, sin acceso a ella.
pub struct Status<'a> {
    pub source: &'a str,
    pub audio: &'a str,
    /// Apps con sesión de audio, para elegir la fuente.
    pub apps: &'a [AudioApp],
    pub fps: f32,
    /// Hay algo que deshacer / rehacer.
    pub can_undo: bool,
    pub can_redo: bool,
    /// Original, guardada o con cambios sin guardar.
    pub scene_state: SceneState,
    /// Aviso breve para el pie del panel (importaciones, errores).
    pub notice: Option<&'a str>,
    pub update: &'a UpdateState,
}

/// Panel pegado al borde derecho, de arriba abajo. No se pliega: al abrirlo
/// ya se ve cualquier sección a un clic.
fn rail_rect(content: Rect) -> Rect {
    let width =
        RAIL_WIDTH.min(content.width() * 0.6).min(content.width() - 2.0 * MARGIN).max(260.0);
    let height = (content.height() - 2.0 * MARGIN).max(160.0);
    Rect::from_min_size(
        pos2(content.right() - MARGIN - width, content.top() + MARGIN),
        vec2(width, height),
    )
}

/// Píldora vertical en el borde derecho que abre el menú.
pub fn draw_handle(ui: &mut Ui, content: Rect) -> Response {
    let rect = Rect::from_center_size(
        pos2(content.right() - MARGIN - 14.0, content.center().y),
        vec2(28.0, 52.0),
    );
    let response = ui.interact(rect, Id::unique("veeet-dock-handle"), Sense::click());
    let hovered = response.hovered();
    let painter = ui.painter();
    painter.rect_filled(rect, 14.0, with_alpha(OBSIDIAN, 225));
    painter.rect_stroke(
        rect,
        14.0,
        Stroke::new(1.0, hairline(if hovered { EDGE_HOVER } else { EDGE_REST })),
        StrokeKind::Inside,
    );
    paint_glyph(
        painter,
        rect.center() - vec2(0.0, 9.0),
        Glyph::Gear,
        if hovered { INK } else { INK_SOFT },
    );
    // Punto de señal con el violeta del logo.
    painter.circle_filled(rect.center() + vec2(0.0, 13.0), 2.5, BRAND_VIOLET);
    response.on_hover_text("Ajustes")
}

/// Dibuja el panel derecho: cabecera (escena, deshacer/rehacer, cerrar),
/// ajustes rápidos, navegación lateral con la sección elegida y pie. Muta
/// `config` en sitio y devuelve los efectos que debe ejecutar la app.
pub fn draw_dock(
    ui: &mut Ui,
    content: Rect,
    current_tab: &mut MenuTab,
    config: &mut Config,
    presets: &mut PresetStore,
    status: &Status<'_>,
) -> Vec<MenuAction> {
    let mut actions = Vec::new();
    let accent = BRAND_CYAN;
    let editable = presets.active().params_editable();
    let rail = rail_rect(content);

    // El panel tapa la escena: su clic derecho no es de ella.
    ui.interact(rail, Id::unique("veeet-dock-rail"), Sense::click());
    let painter = ui.painter();
    // Fondo translúcido: el visualizador se ve detrás; el borde lo separa.
    painter.rect_filled(rail, 18.0, with_alpha(OBSIDIAN, PANEL_ALPHA));
    painter.rect_stroke(rail, 18.0, Stroke::new(1.0, hairline(22)), StrokeKind::Inside);

    let inner = rail.shrink2(vec2(14.0, 14.0));
    ui.scope_builder(UiBuilder::new().max_rect(inner).layout(Layout::top_down(Align::Min)), |ui| {
        apply_style(ui, accent);
        ui.set_width(inner.width());
        ui.spacing_mut().item_spacing = vec2(6.0, 0.0);

        // Cabecera: la escena (clic para cambiarla) y, a la derecha, el
        // historial junto y cerrar aparte.
        ui.horizontal(|ui| {
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.spacing_mut().item_spacing = vec2(2.0, 0.0);
                if icon_button(ui, Glyph::Close, BRAND_BLUE, false)
                    .on_hover_text("Cerrar menú (Esc)")
                    .clicked()
                {
                    actions.push(MenuAction::Close);
                }
                ui.add_space(6.0);
                ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                    preset_menu(
                        ui,
                        config.visual.preset,
                        presets,
                        &mut config.shuffle.enabled,
                        &mut actions,
                    );
                });
            });
        });
        ui.add_space(6.0);
        let y = ui.cursor().top();
        ui.painter().hline(inner.x_range(), y, Stroke::new(1.0, hairline(EDGE_REST)));
        ui.add_space(10.0);

        // Zona del logo, abajo sobre el pie: el logo a la izquierda y, a su
        // lado, dos filas fijas con la escena (estado y guardar) y sus
        // acciones. Siempre del mismo alto: lo que no aplica se deshabilita.
        const LOGO: f32 = 60.0;
        const ROW: f32 = 32.0;
        const ZONE_H: f32 = 2.0 * ROW + 6.0 + 16.0;
        let footer_top = inner.bottom() - FOOTER_H;
        let zone_top = footer_top - ZONE_H;
        let body = Rect::from_min_max(
            pos2(inner.left(), ui.cursor().top()),
            pos2(inner.right(), zone_top - 10.0),
        );
        draw_body(ui, body, current_tab, config, presets, status, accent, &mut actions);
        ui.painter().hline(inner.x_range(), zone_top - 2.0, Stroke::new(1.0, hairline(EDGE_REST)));

        let logo = Rect::from_min_size(
            pos2(inner.left() + 2.0, zone_top + (ZONE_H - LOGO) * 0.5),
            vec2(LOGO, LOGO),
        );
        super::titlebar::paint_logo(ui, logo, 1.0);
        if ui
            .interact(logo, Id::unique("veeet-menu-logo"), Sense::click())
            .on_hover_text(format!(
                "Veeet {CURRENT_VERSION} · {} · {}",
                super::titlebar::CREDIT,
                super::titlebar::CREDIT_URL
            ))
            .on_hover_cursor(egui::CursorIcon::PointingHand)
            .clicked()
        {
            actions.push(MenuAction::OpenWebsite);
        }
        let rows = Rect::from_min_size(
            pos2(logo.right() + 14.0, zone_top + 8.0),
            vec2(inner.right() - logo.right() - 14.0, 2.0 * ROW + 6.0),
        );
        scene_zone(
            ui,
            rows,
            ROW,
            presets,
            status,
            &mut config.visual,
            editable,
            accent,
            &mut actions,
        );

        let footer = Rect::from_min_max(pos2(inner.left(), footer_top), inner.right_bottom());
        draw_footer(ui, footer, presets, status, &config.hotkeys, &mut actions);
    });

    actions
}

/// Selector de escena: dice la activa y despliega los tipos, cada uno con sus
/// escenas en un submenú.
fn preset_menu(
    ui: &mut Ui,
    engine: VisualPreset,
    presets: &PresetStore,
    shuffle: &mut bool,
    actions: &mut Vec<MenuAction>,
) {
    let button = scene_button(ui, engine, &presets.active().preset.name, *shuffle, BRAND_BLUE)
        .on_hover_text(if *shuffle {
            "Aleatorio · cambiar de escena"
        } else {
            "Cambiar de escena"
        });
    // El marco del menú suma 6 px por lado y uno de borde.
    let width = (button.rect.width() - 14.0).max(226.0);
    menu::show(Popup::menu(&button), width, |ui| {
        // «Aleatorio» es una opción más: elegir cualquier escena lo apaga.
        if menu::choice(ui, Lead::Glyph(Glyph::Dice), "Aleatorio", *shuffle) && !*shuffle {
            *shuffle = true;
            // Arranca ya con otra escena.
            actions.push(MenuAction::ShuffleNext);
        }
        if *shuffle && menu::action(ui, Lead::None, "Siguiente escena", "") {
            actions.push(MenuAction::ShuffleNext);
        }
        menu::line(ui);
        if let Some(id) = super::quick::scenes(ui, presets, *shuffle) {
            if id != presets.active_id() {
                actions.push(MenuAction::SelectPreset(id));
            }
            // Sigue abierto, para probar varias seguidas.
            *shuffle = false;
        }
    });
}

/// Botón grande de la escena activa: icono, nombre y la flecha de un selector.
/// Todo él abre el menú de escenas.
fn scene_button(
    ui: &mut Ui,
    engine: VisualPreset,
    name: &str,
    shuffle: bool,
    accent: Color32,
) -> Response {
    let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), 44.0), Sense::click());
    let open = Popup::is_id_open(ui.ctx(), Popup::default_response_id(&response));
    let hovered = response.hovered();
    let painter = ui.painter_at(rect.expand(1.0));
    let lit = if open {
        14
    } else if hovered {
        10
    } else {
        5
    };
    painter.rect_filled(rect, 12.0, hairline(lit));
    painter.rect_stroke(rect, 12.0, Stroke::new(1.0, hairline(22)), StrokeKind::Inside);
    let tip = if open { -2.5 } else { 2.5 };
    let arrow = pos2(rect.right() - 16.0, rect.center().y);
    painter.add(egui::Shape::line(
        vec![arrow + vec2(-5.0, -tip), arrow + vec2(0.0, tip), arrow + vec2(5.0, -tip)],
        Stroke::new(1.6, INK_SOFT),
    ));
    let tile = Rect::from_min_size(rect.min + vec2(2.0, 2.0), vec2(40.0, 40.0));
    painter.rect_filled(tile, 11.0, with_alpha(accent, 26));
    painter.rect_stroke(tile, 11.0, Stroke::new(1.0, with_alpha(accent, 150)), StrokeKind::Inside);
    let icon = Rect::from_center_size(tile.center(), vec2(20.0, 20.0));
    if shuffle {
        paint_glyph(&painter, icon.center(), Glyph::Dice, accent);
    } else {
        draw_preset_icon(&painter, icon, engine, accent);
    }

    let text_left = tile.right() + 10.0;
    let text_w = (arrow.x - 14.0 - text_left).max(10.0);
    let mut job = egui::text::LayoutJob::single_section(
        name.to_owned(),
        egui::TextFormat::simple(display(14.0), INK),
    );
    job.wrap = egui::text::TextWrapping::truncate_at_width(text_w);
    let title = ui.fonts_mut(|f| f.layout_job(job));
    painter.galley(pos2(text_left, rect.center().y - title.size().y * 0.5), title, INK);
    if hovered {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    response
}

/// Fila compacta de un preset: icono del motor, nombre y procedencia.
fn preset_row(ui: &mut Ui, entry: &Entry, selected: bool) -> Response {
    let engine = entry.preset.engine();
    let accent = BRAND_CYAN;
    let width = ui.available_width();
    let (rect, response) = ui.allocate_exact_size(vec2(width, 32.0), Sense::click());
    let painter = ui.painter_at(rect);
    let hovered = response.hovered();
    if selected || hovered {
        painter.rect_filled(rect, 8.0, if selected { with_alpha(accent, 30) } else { hairline(8) });
    }
    let thumbnail = (entry.origin != Origin::Builtin)
        .then(|| super::thumbs::texture(ui.ctx(), &entry.thumbnail()))
        .flatten();
    let text_left = match &thumbnail {
        Some(texture) => {
            let image = Rect::from_min_size(
                pos2(rect.left() + 4.0, rect.center().y - 10.0),
                vec2(36.0, 20.0),
            );
            painter.image(
                texture.id(),
                image,
                Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)),
                Color32::WHITE,
            );
            46.0
        }
        None => {
            let icon =
                Rect::from_center_size(pos2(rect.left() + 14.0, rect.center().y), vec2(14.0, 14.0));
            draw_preset_icon(&painter, icon, engine, if selected { accent } else { BRAND_BLUE });
            28.0
        }
    };
    let right = match entry.origin {
        Origin::Builtin => "fábrica",
        Origin::User => "tuyo",
        Origin::Market => "importado",
    };
    let tag = painter.layout_no_wrap(right.to_string(), mono(9.0), INK_FAINT);
    let tag_w = tag.size().x;
    painter.galley(
        pos2(rect.right() - 8.0 - tag_w, rect.center().y - tag.size().y * 0.5),
        tag,
        INK_FAINT,
    );
    let mut job = egui::text::LayoutJob::single_section(
        entry.preset.name.clone(),
        egui::TextFormat::simple(
            egui::FontId::proportional(11.5),
            if selected { INK } else { INK_SOFT },
        ),
    );
    job.wrap = egui::text::TextWrapping::truncate_at_width(
        (rect.width() - text_left - 18.0 - tag_w).max(10.0),
    );
    let galley = ui.fonts_mut(|f| f.layout_job(job));
    painter.galley(
        pos2(rect.left() + text_left, rect.center().y - galley.size().y * 0.5),
        galley,
        INK,
    );
    if hovered {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    response.on_hover_text(format!("{} · {}", entry.preset.name, engine.name()))
}

/// Fila de un preset con su menú: el botón ⋯ y el clic derecho.
fn preset_row_with_menu(
    ui: &mut Ui,
    entry: &Entry,
    selected: bool,
    actions: &mut Vec<MenuAction>,
) -> Response {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 2.0;
        let width = ui.available_width() - 34.0;
        let row = ui
            .allocate_ui(vec2(width, 32.0), |ui| {
                ui.set_width(width);
                preset_row(ui, entry, selected)
            })
            .inner;
        let more = icon_button(ui, Glyph::More, BRAND_BLUE, false).on_hover_text("Más opciones");
        preset_actions(Popup::menu(&more), entry, selected, actions);
        preset_actions(Popup::context_menu(&row), entry, selected, actions);
        row
    })
    .inner
}

/// Contexto mutable que comparten las columnas de una pestaña.
struct TabCtx<'a> {
    config: &'a mut Config,
    presets: &'a mut PresetStore,
    actions: &'a mut Vec<MenuAction>,
    accent: Color32,
    audio: &'a str,
    apps: &'a [AudioApp],
    update: &'a UpdateState,
}

/// Todas las secciones como chips arriba y la sección elegida debajo.
#[allow(clippy::too_many_arguments)]
fn draw_body(
    ui: &mut Ui,
    body: Rect,
    current_tab: &mut MenuTab,
    config: &mut Config,
    presets: &mut PresetStore,
    status: &Status<'_>,
    accent: Color32,
    actions: &mut Vec<MenuAction>,
) {
    // Arriba, de quién son los ajustes (la escena o la app); debajo, sus
    // secciones, todas a la vista y a un clic.
    let nav_bottom = ui
        .scope_builder(UiBuilder::new().max_rect(body).layout(Layout::top_down(Align::Min)), |ui| {
            ui.set_width(body.width());
            let app_mode = current_tab.group() == TabGroup::General;
            let options = [
                ("Escena", "Lo que guarda cada escena"),
                ("App", "Aleatorio, presets, ventana y audio: igual en todas las escenas"),
            ];
            if let Some(picked) = segments(ui, &options, usize::from(app_mode)) {
                let target = if picked == 0 { TabGroup::Scene } else { TabGroup::General };
                switch_group(ui, current_tab, target);
            }
            ui.add_space(8.0);
            let group = current_tab.group();
            let changed = config.visual.changed_keys(presets.saved_params());
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = vec2(4.0, 4.0);
                for &candidate in MenuTab::tabs(group) {
                    let label = candidate.label(config.visual.preset);
                    let edited = tab_changed(candidate, config.visual.preset, &changed);
                    let hover = if edited {
                        format!("{}. Tiene cambios sin guardar", candidate.hint())
                    } else {
                        candidate.hint().to_string()
                    };
                    if nav_chip(ui, label, *current_tab == candidate, edited, accent)
                        .on_hover_text(hover)
                        .clicked()
                    {
                        *current_tab = candidate;
                    }
                }
            });
            ui.add_space(4.0);
            ui.cursor().top()
        })
        .inner;
    ui.painter().hline(body.x_range(), nav_bottom + 4.0, Stroke::new(1.0, hairline(EDGE_HOVER)));
    let content = Rect::from_min_max(pos2(body.left(), nav_bottom + 14.0), body.max);

    ui.scope_builder(
        UiBuilder::new().max_rect(content).layout(Layout::top_down(Align::Min)),
        |ui| {
            ui.set_width(content.width());
            let per_preset = current_tab.group() == TabGroup::Scene;
            let tab_name = current_tab.label(config.visual.preset);

            // Título de la sección con su propio «Restablecer», para que quede
            // claro qué devuelve y a dónde.
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new(current_tab.title(config.visual.preset))
                        .font(display(15.0))
                        .color(INK),
                );
                if current_tab.resettable() {
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if per_preset {
                            // La escena vuelve a lo guardado o a fábrica.
                            let editable = presets.active().params_editable();
                            ui.add_enabled_ui(editable, |ui| {
                                reset_menu(
                                    ui,
                                    *current_tab,
                                    tab_name,
                                    &config.visual,
                                    presets.saved_params(),
                                    actions,
                                );
                            });
                        } else if ghost_button(ui, "Restablecer")
                            .on_hover_text(format!(
                                "Vuelve «{tab_name}» a fábrica. Ctrl+Z lo deshace."
                            ))
                            .clicked()
                        {
                            // Lo de la app se restablece aunque la escena
                            // sea importada (de solo lectura).
                            actions.push(MenuAction::Reset(*current_tab, ResetTo::Factory));
                        }
                    });
                }
            });
            hint(
                ui,
                &if per_preset {
                    format!("Se guarda en la escena «{}»", presets.active().preset.name)
                } else {
                    "Igual en todas las escenas".to_string()
                },
            );
            ui.add_space(10.0);

            egui::ScrollArea::vertical()
                .id_salt(("veeet-section", *current_tab as u8))
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    ui.spacing_mut().item_spacing = vec2(8.0, 4.0);
                    let editable = presets.active().params_editable();
                    let mut cx = TabCtx {
                        config: &mut *config,
                        presets: &mut *presets,
                        actions: &mut *actions,
                        accent,
                        audio: status.audio,
                        apps: status.apps,
                        update: status.update,
                    };
                    ui.add_enabled_ui(editable || !per_preset, |ui| match *current_tab {
                        MenuTab::Preset => tab_preset(ui, &mut cx),
                        MenuTab::Light => tab_light(ui, &mut cx),
                        MenuTab::Color => tab_color(ui, &mut cx),
                        MenuTab::Grid => tab_grid(ui, &mut cx),
                        MenuTab::Reaction => tab_reaction(ui, &mut cx),
                        MenuTab::Library => tab_library(ui, &mut cx),
                        MenuTab::Market => tab_market(ui, &mut cx),
                        MenuTab::Shuffle => tab_shuffle(ui, &mut cx),
                        MenuTab::Window => tab_window(ui, &mut cx),
                        MenuTab::Audio => tab_audio(ui, &mut cx),
                    });
                    ui.add_space(12.0);
                });
        },
    );
}

/// Alguno de los ajustes `changed` está en la pestaña `tab`.
fn tab_changed(tab: MenuTab, engine: VisualPreset, changed: &[String]) -> bool {
    let has = |key: &str| changed.iter().any(|c| c == key);
    match tab {
        // Con todo y los botones que barajan, que «Restablecer» no toca.
        MenuTab::Preset => scene::scene(engine).rows().any(|row| has(row.key)),
        _ => super::history::scene_keys(tab, engine)
            .is_some_and(|keys| keys.iter().any(|key| has(key))),
    }
}

/// Pasa al grupo `target` (escena o app), a la última pestaña que se usó
/// en él.
fn switch_group(ui: &Ui, current_tab: &mut MenuTab, target: TabGroup) {
    let memory = Id::unique("veeet-tab-memory");
    let from = current_tab.group();
    if from == target {
        return;
    }
    ui.ctx().data_mut(|d| d.insert_temp(memory.with(from == TabGroup::Scene), *current_tab));
    *current_tab = ui
        .ctx()
        .data(|d| d.get_temp::<MenuTab>(memory.with(target == TabGroup::Scene)))
        .unwrap_or(MenuTab::tabs(target)[0]);
}

/// Pie: el crédito (abre el sitio de Stay True) y el estado; los atajos
/// para ocultar y salir, al pasar el mouse.
fn draw_footer(
    ui: &mut Ui,
    footer: Rect,
    presets: &PresetStore,
    status: &Status<'_>,
    keys: &crate::config::HotkeyCfg,
    actions: &mut Vec<MenuAction>,
) {
    ui.painter().hline(footer.x_range(), footer.top() + 2.0, Stroke::new(1.0, hairline(EDGE_REST)));
    let row = Rect::from_min_max(pos2(footer.left(), footer.top() + 6.0), footer.max);
    ui.scope_builder(
        UiBuilder::new().max_rect(row).layout(Layout::left_to_right(Align::Center)),
        |ui| {
            if super::titlebar::credit_link(ui).clicked() {
                actions.push(MenuAction::OpenWebsite);
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.add(
                    Label::new(match status.notice {
                        Some(notice) => RichText::new(notice).font(mono(9.5)).color(INK),
                        None => RichText::new(format!("{} · {:.0} fps", status.source, status.fps))
                            .font(mono(9.5))
                            .color(INK_MUTED),
                    })
                    .truncate(),
                )
                .on_hover_text(format!(
                    "{} · {}
Ocultar ventana: {} · Salir: {} · Pantalla completa: F11",
                    presets.active().preset.name,
                    status.source,
                    keys.toggle_visible,
                    keys.quit
                ));
            });
        },
    );
}

/// Lo que valía un ajuste, si es distinto de lo guardado.
fn was<T: PartialEq>(now: &T, saved: &T, text: impl FnOnce(&T) -> String) -> Option<Was> {
    (now != saved).then(|| Was::Text(text(saved)))
}

fn was_on(now: bool, saved: bool) -> Option<Was> {
    was(&now, &saved, |on| if *on { "sí" } else { "no" }.to_string())
}

/// Slider de un campo de la escena (`v.$field`), marcado si no vale lo de
/// `$saved`; doble clic lo vuelve al valor de fábrica de su motor.
macro_rules! vslider {
    (@fmt $fmt:expr, $ui:expr, $v:expr, $saved:expr, $label:literal, $field:ident, $range:expr, $a:expr) => {
        let title = Title::new(
            $label,
            was(&$v.$field, &$saved.$field, |value| $fmt(f64::from(*value))),
        );
        if slider_fmt($ui, title, &mut $v.$field, $range, $a, $fmt).double_clicked() {
            $v.$field = VisualCfg::defaults_for($v.preset).$field;
        }
    };
    ($ui:expr, $v:expr, $saved:expr, $label:literal, $field:ident, $range:expr, $a:expr) => {
        vslider!(@fmt fmt_2_dec, $ui, $v, $saved, $label, $field, $range, $a)
    };
}

/// Dos grupos de controles, uno debajo del otro.
fn stack<T>(
    ui: &mut Ui,
    data: &mut T,
    first: impl FnOnce(&mut Ui, &mut T),
    second: impl FnOnce(&mut Ui, &mut T),
) {
    first(ui, data);
    ui.add_space(6.0);
    second(ui, data);
}

/// Ajustes propios de la escena activa, desde su tabla.
fn tab_preset(ui: &mut Ui, cx: &mut TabCtx<'_>) {
    let a = cx.accent;
    let v = &mut cx.config.visual;
    let mut saved = cx.presets.saved_params().clone();
    let mut shown_why = None;
    for (n, item) in scene::scene(v.preset).items.iter().enumerate() {
        match item {
            Item::Group(name) => {
                if n > 0 {
                    ui.add_space(6.0);
                }
                group_label(ui, name);
            }
            Item::Hint(text) => hint(ui, text),
            Item::Row(row) => {
                let ok = row.when.as_ref().is_none_or(|w| (w.ok)(v));
                ui.add_enabled_ui(ok, |ui| match row.kind {
                    Kind::Image => image_row(ui, row, v, &saved, cx.actions),
                    _ => scene_row(ui, row, v, &mut saved, a),
                });
                if let Some(w) = &row.when
                    && !ok
                    && shown_why != Some(w.why)
                {
                    hint(ui, w.why);
                    shown_why = Some(w.why);
                }
            }
        }
    }
}

/// Un control de la tabla de la escena, marcado si no vale lo de `saved`.
fn scene_row(ui: &mut Ui, row: &Row, v: &mut VisualCfg, saved: &mut VisualCfg, a: Color32) {
    let desc = Some(row.desc);
    let title = |was| Title::new(row.label, was);
    match &row.kind {
        Kind::Slider(get, range, fmt) => {
            let title = title(was(get(v), get(saved), |x| fmt(f64::from(*x))));
            if slider_row(ui, title, desc, get(v), range.clone(), a, *fmt).double_clicked() {
                *get(v) = *get(&mut VisualCfg::defaults_for(v.preset));
            }
        }
        Kind::Int(get, range) => {
            let title = title(was(get(v), get(saved), u32::to_string));
            if slider_u32_row(ui, title, desc, get(v), range.clone(), a).double_clicked() {
                *get(v) = *get(&mut VisualCfg::defaults_for(v.preset));
            }
        }
        Kind::Toggle(get) => {
            let title = title(was_on(*get(v), *get(saved)));
            toggle_row(ui, get(v), title, desc, a);
        }
        Kind::Choice(get, options) => {
            let name = |i: &u32| options.get(*i as usize).copied().unwrap_or("otro").to_string();
            let title = title(was(get(v), get(saved), name));
            choice_row(ui, title, desc, get(v), options, a);
        }
        Kind::Bump(get) => {
            let button = accent_button(ui, row.label, a).on_hover_text(row.desc);
            if button.clicked() {
                let count = get(v);
                *count = count.wrapping_add(1);
            }
            let was = (get(v) != get(saved)).then_some(Was::Other);
            let right = ui.max_rect().right();
            mark_changed(ui, was.as_ref(), button.rect, right, button.rect);
        }
        // Pide un archivo a la app: va en `image_row`.
        Kind::Image => {}
    }
}

/// La imagen de la escena y el botón para cambiarla.
fn image_row(
    ui: &mut Ui,
    row: &Row,
    v: &VisualCfg,
    saved: &VisualCfg,
    actions: &mut Vec<MenuAction>,
) {
    const SIDE: f32 = 64.0;
    ui.horizontal(|ui| {
        let (rect, response) = ui.allocate_exact_size(vec2(SIDE, SIDE), Sense::click());
        let edge = if response.hovered() { EDGE_HOVER } else { EDGE_REST };
        ui.painter().rect_filled(rect, 8.0, Color32::BLACK);
        if let Some(texture) = image_preview(ui.ctx(), &v.image) {
            let size = texture.size_vec2();
            let fit = (SIDE - 8.0) / size.max_elem().max(1.0);
            ui.painter().image(
                texture.id(),
                Rect::from_center_size(rect.center(), size * fit),
                Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)),
                Color32::WHITE,
            );
        }
        ui.painter().rect_stroke(rect, 8.0, Stroke::new(1.0, hairline(edge)), StrokeKind::Inside);
        ui.vertical(|ui| {
            ui.add_space(4.0);
            let button = ghost_button(ui, "Elegir imagen…").on_hover_text(row.desc);
            let was = (!v.image.same(&saved.image)).then_some(Was::Other);
            let right = ui.max_rect().right();
            mark_changed(ui, was.as_ref(), button.rect, right, button.rect.union(rect));
            hint(ui, "PNG, JPG o WebP. También puedes soltarla en la ventana.");
            if button.clicked() || response.on_hover_text(row.desc).clicked() {
                actions.push(MenuAction::PickImage);
            }
        });
    });
    ui.add_space(4.0);
}

/// Textura de la imagen; se rehace solo cuando cambia.
fn image_preview(ctx: &egui::Context, image: &ImageData) -> Option<egui::TextureHandle> {
    type Shown = Option<(ImageData, egui::TextureHandle)>;
    let id = Id::unique("veeet-image-preview");
    if let Some((shown, texture)) = ctx.data(|d| d.get_temp::<Shown>(id)).flatten()
        && shown.same(image)
    {
        return Some(texture);
    }
    let pixels = image.pixels().ok()?;
    let texture = ctx.load_texture(
        "veeet-image-preview",
        egui::ColorImage::from_rgba_unmultiplied(
            [pixels.width as usize, pixels.height as usize],
            &pixels.rgba,
        ),
        egui::TextureOptions::LINEAR,
    );
    ctx.data_mut(|d| d.insert_temp::<Shown>(id, Some((image.clone(), texture.clone()))));
    Some(texture)
}

fn tab_light(ui: &mut Ui, cx: &mut TabCtx<'_>) {
    stack(
        ui,
        cx,
        |ui, cx| {
            let a = cx.accent;
            group_label(ui, "RESPLANDOR");
            let v = &mut cx.config.visual;
            let saved = cx.presets.saved_params();
            let glow = *saved.clone().glow_mut();
            let title = Title::new("brillo", was(v.glow_mut(), &glow, |g| fmt_2_dec((*g).into())));
            if slider(ui, title, v.glow_mut(), r::GLOW, a).double_clicked() {
                *v.glow_mut() = *VisualCfg::defaults_for(v.preset).glow_mut();
            }
            vslider!(ui, v, saved, "umbral", bloom_threshold, r::UNIT, a);
            vslider!(ui, v, saved, "radio del resplandor", bloom_radius, r::UNIT, a);
            hint(ui, "Umbral bajo: brilla todo. Alto: solo lo más intenso.");
        },
        |ui, cx| {
            let (a, v) = (cx.accent, &mut cx.config.visual);
            let saved = cx.presets.saved_params();
            group_label(ui, "SALIDA");
            vslider!(ui, v, saved, "exposición", exposure, r::EXPOSURE, a);
            vslider!(ui, v, saved, "contraste", contrast, r::CONTRAST, a);
            vslider!(ui, v, saved, "viñeta", vignette, r::UNIT, a);
        },
    );
}

fn tab_color(ui: &mut Ui, cx: &mut TabCtx<'_>) {
    stack(
        ui,
        cx,
        |ui, cx| {
            let (a, v) = (cx.accent, &mut cx.config.visual);
            let saved = cx.presets.saved_params();
            group_label(ui, "COLORES DEL PRESET");
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                let mut last = Rect::NOTHING;
                for (mode, label) in
                    [(ColorMode::Original, "Originales"), (ColorMode::Custom, "Personalizados")]
                {
                    let response = seg_button(ui, label, v.color_mode == mode, a);
                    if response.clicked() {
                        v.color_mode = mode;
                    }
                    last = response.rect;
                }
                let before = was(&v.color_mode, &saved.color_mode, |mode| {
                    let custom = *mode == ColorMode::Custom;
                    if custom { "personalizados" } else { "originales" }.to_string()
                });
                let row = last.with_min_x(ui.max_rect().left());
                mark_changed(ui, before.as_ref(), last, ui.max_rect().right(), row);
            });
            ui.add_space(4.0);
            ui.add_enabled_ui(v.color_mode == ColorMode::Custom, |ui| {
                color_row(ui, "color 1", &mut v.color_a, saved.color_a);
                color_row(ui, "color 2", &mut v.color_b, saved.color_b);
                color_row(ui, "color 3", &mut v.color_c, saved.color_c);
            });
            ui.add_space(4.0);
            vslider!(ui, v, saved, "ciclo de color", color_cycle, r::COLOR_CYCLE, a);
            ui.add_space(6.0);
            group_label(ui, "AJUSTE DE IMAGEN");
            vslider!(ui, v, saved, "tono", hue_shift, r::UNIT, a);
            vslider!(ui, v, saved, "saturación", saturation, r::SATURATION, a);
            color_row(ui, "tinte", &mut v.tint, saved.tint);
            ui.add_space(4.0);
            vslider!(ui, v, saved, "fuerza del tinte", tint_amount, r::UNIT, a);
            color_row(ui, "fondo", &mut v.background, saved.background);
        },
        |ui, cx| {
            let (a, v) = (cx.accent, &mut cx.config.visual);
            let saved = cx.presets.saved_params();
            group_label(ui, "ENCUADRE");
            vslider!(@fmt fmt_times, ui, v, saved, "tamaño de la escena", scene_scale, r::SCENE_SCALE, a);
            vslider!(ui, v, saved, "posición horizontal", offset_x, r::OFFSET, a);
            vslider!(ui, v, saved, "posición vertical", offset_y, r::OFFSET, a);
            ui.add_space(6.0);
            group_label(ui, "ESPEJO");
            let across = was_on(v.mirror_x, saved.mirror_x);
            let title = Title::new("Reflejar izquierda a derecha", across);
            toggle(ui, &mut v.mirror_x, title, a);
            let title = Title::new("Reflejar arriba a abajo", was_on(v.mirror_y, saved.mirror_y));
            toggle(ui, &mut v.mirror_y, title, a);
            ui.add_space(8.0);
            group_label(ui, "TIEMPO");
            vslider!(@fmt fmt_times, ui, v, saved, "velocidad de la escena", time_scale, r::TIME_SCALE, a);
        },
    );
}

/// Modo aleatorio: cada cuánto, cómo y entre qué escenas.
fn tab_shuffle(ui: &mut Ui, cx: &mut TabCtx<'_>) {
    stack(
        ui,
        cx,
        |ui, cx| {
            let a = cx.accent;
            let s = &mut cx.config.shuffle;
            group_label(ui, "MODO ALEATORIO");
            toggle(ui, &mut s.enabled, "Ir cambiando de escena solo", a);
            slider_fmt(
                ui,
                "tiempo por escena",
                &mut s.interval_secs,
                shuffle_range::INTERVAL,
                a,
                super::widgets::fmt_secs_int,
            );
            toggle(ui, &mut s.wait_for_beat, "Cambiar en el golpe", a);
            slider_fmt(ui, "fundido", &mut s.fade_secs, shuffle_range::FADE, a, fmt_secs);
            ui.add_space(6.0);
            if ghost_button(ui, "Siguiente escena ahora").clicked() {
                cx.actions.push(MenuAction::ShuffleNext);
            }
            hint(ui, "Con «cambiar en el golpe» espera al próximo beat (hasta 4 s).");
        },
        |ui, cx| {
            let a = cx.accent;
            group_label(ui, "ESCENAS");
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                if ghost_button(ui, "Todas").clicked() {
                    cx.config.shuffle.all = true;
                    cx.config.shuffle.presets.clear();
                }
                if ghost_button(ui, "Ninguna").clicked() {
                    cx.config.shuffle.all = false;
                    cx.config.shuffle.presets.clear();
                }
            });
            ui.add_space(4.0);
            let s = &mut cx.config.shuffle;
            toggle(ui, &mut s.all, "Todas, también las que crees después", a);
            ui.add_space(4.0);
            for group in SceneGroup::all() {
                ui.add_space(4.0);
                group_label(ui, &group.name().to_uppercase());
                let members =
                    cx.presets.entries().iter().filter(|e| e.preset.engine().group() == group);
                for entry in members {
                    let id = &entry.preset.id;
                    let mut on = s.all || s.presets.iter().any(|p| p == id);
                    let label = format!("{} · {}", entry.preset.name, entry.preset.engine().name());
                    if toggle(ui, &mut on, label.as_str(), a).changed() {
                        if s.all {
                            // Pasar de "todas" a una lista: todas menos esta.
                            s.all = false;
                            s.presets = cx
                                .presets
                                .entries()
                                .iter()
                                .map(|e| e.preset.id.clone())
                                .filter(|p| p != id)
                                .collect();
                        } else if on {
                            s.presets.push(id.clone());
                        } else {
                            s.presets.retain(|p| p != id);
                        }
                    }
                }
            }
        },
    );
}

/// Etiqueta a la izquierda y selector de color a la derecha.
fn color_row(ui: &mut Ui, label: &str, color: &mut [u8; 3], saved: [u8; 3]) {
    ui.horizontal(|ui| {
        let label = ui.label(field_label(label)).rect;
        let button = ui
            .with_layout(Layout::right_to_left(Align::Center), |ui| {
                egui::color_picker::color_edit_button_srgb(ui, color).rect
            })
            .inner;
        let was = (*color != saved).then_some(Was::Color(saved));
        mark_changed(ui, was.as_ref(), label, button.left(), label.union(button));
    });
}

fn hint(ui: &mut Ui, text: &str) {
    ui.label(RichText::new(text).font(mono(9.0)).color(INK_FAINT));
}

/// Confirmación en dos clics: `draw` recibe si ya va por el segundo y devuelve
/// si se hizo clic. `true` en el segundo. Dura unos segundos: volver más tarde
/// no actúa de un clic.
fn confirm_twice(ui: &mut Ui, key: &str, draw: impl FnOnce(&mut Ui, bool) -> bool) -> bool {
    const CONFIRM_SECS: f64 = 3.0;
    let id = Id::unique("veeet-confirm");
    let now = ui.input(|i| i.time);
    let pending = ui.data(|d| d.get_temp::<(String, f64)>(id));
    let armed = pending.is_some_and(|(p, at)| p == key && now - at < CONFIRM_SECS);
    if !draw(ui, armed) {
        return false;
    }
    if armed {
        ui.data_mut(|d| d.remove::<(String, f64)>(id));
        return true;
    }
    ui.data_mut(|d| d.insert_temp(id, (key.to_string(), now)));
    // Repintar al vencer, para que la etiqueta vuelva sola.
    ui.ctx().request_repaint_after(std::time::Duration::from_secs_f64(CONFIRM_SECS));
    false
}

const CONFIRM_DELETE: &str = "¿Borrar? Clic otra vez";

/// Borrar un preset, con confirmación en dos clics.
fn delete_button(ui: &mut Ui, id: &str, actions: &mut Vec<MenuAction>) {
    if confirm_twice(ui, &format!("delete:{id}"), |ui, armed| {
        ghost_button(ui, if armed { CONFIRM_DELETE } else { "Borrar" })
            .on_hover_text("Borrar este preset")
            .clicked()
    }) {
        actions.push(MenuAction::DeletePreset(id.to_string()));
    }
}

/// Lo que se puede hacer con un preset, en `popup`: su ⋯ o el clic derecho.
fn preset_actions(popup: Popup<'_>, entry: &Entry, active: bool, actions: &mut Vec<MenuAction>) {
    let id = &entry.preset.id;
    menu::show(popup, 190.0, |ui| {
        let mut done = None;
        ui.add_enabled_ui(!active, |ui| {
            let label = if active { "En uso" } else { "Usar" };
            if menu::action(ui, Lead::Glyph(Glyph::Check), label, "") {
                done = Some(MenuAction::SelectPreset(id.clone()));
            }
        });
        if menu::action(ui, Lead::Glyph(Glyph::Copy), "Duplicar", "") {
            done = Some(MenuAction::DuplicatePreset(id.clone()));
        }
        if menu::action(ui, Lead::Glyph(Glyph::Export), "Exportar…", "") {
            done = Some(MenuAction::ExportPreset(id.clone()));
        }
        if entry.removable() {
            menu::line(ui);
            if confirm_twice(ui, &format!("delete-menu:{id}"), |ui, armed| {
                let label = if armed { CONFIRM_DELETE } else { "Borrar" };
                menu::action(ui, Lead::Glyph(Glyph::Trash), label, "")
            }) {
                done = Some(MenuAction::DeletePreset(id.clone()));
            }
        }
        if let Some(action) = done {
            actions.push(action);
            ui.close();
        }
    });
}

/// Estado de la escena activa y lo que se puede hacer con él: guardar,
/// Estado de la escena y sus acciones en dos filas fijas de `row` de alto:
/// estado y Guardar arriba; guardar como nueva, descartar, Sorpréndeme,
/// deshacer y rehacer abajo, como iconos.
#[allow(clippy::too_many_arguments)]
fn scene_zone(
    ui: &mut Ui,
    rect: Rect,
    row: f32,
    presets: &PresetStore,
    status: &Status<'_>,
    visual: &mut VisualCfg,
    editable: bool,
    accent: Color32,
    actions: &mut Vec<MenuAction>,
) {
    let entry = presets.active();
    let edited = status.scene_state == SceneState::Edited;
    let top = Rect::from_min_size(rect.min, vec2(rect.width(), row));
    let bottom =
        Rect::from_min_size(pos2(rect.left(), rect.bottom() - row), vec2(rect.width(), row));

    ui.scope_builder(
        UiBuilder::new().max_rect(top).layout(Layout::left_to_right(Align::Center)),
        |ui| {
            let (label, color, hover) = if !entry.params_editable() {
                ("Solo lectura", INK_MUTED, "Preset importado: duplícalo para cambiarlo")
            } else {
                match status.scene_state {
                    SceneState::Original => {
                        ("Original", INK_FAINT, "Valores de fábrica, sin cambios")
                    }
                    SceneState::Saved => ("Guardado", INK_SOFT, "Tu versión guardada, sin cambios"),
                    SceneState::Edited => (
                        "Editado",
                        BRAND_VIOLET,
                        "Cambios sin guardar: el punto violeta marca cada ajuste que cambió. \
                         Se conservan aunque cambies de escena o cierres",
                    ),
                }
            };
            state_chip(ui, label, color).on_hover_text(hover);
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if !entry.params_editable() {
                    if accent_button(ui, "Duplicar", accent)
                        .on_hover_text("Crea una copia propia que sí puedes editar")
                        .clicked()
                    {
                        actions.push(MenuAction::DuplicatePreset(entry.preset.id.clone()));
                    }
                } else if ui
                    .add_enabled_ui(edited, |ui| accent_button(ui, "Guardar", BRAND_VIOLET))
                    .inner
                    .on_hover_text("Estos ajustes pasan a ser tu versión guardada (Ctrl+S)")
                    .on_disabled_hover_text("Sin cambios que guardar")
                    .clicked()
                {
                    actions.push(MenuAction::SaveScene);
                }
            });
        },
    );

    ui.scope_builder(
        UiBuilder::new().max_rect(bottom).layout(Layout::left_to_right(Align::Center)),
        |ui| {
            ui.spacing_mut().item_spacing = vec2(4.0, 0.0);
            let tool = |ui: &mut Ui, enabled: bool, glyph: Glyph, hover: &str, off: &str| {
                ui.add_enabled_ui(enabled, |ui| icon_button(ui, glyph, BRAND_BLUE, false))
                    .inner
                    .on_hover_text(hover)
                    .on_disabled_hover_text(off)
                    .clicked()
            };
            if tool(
                ui,
                edited,
                Glyph::Plus,
                "Guardar como escena nueva; esta vuelve a lo guardado",
                "Sin cambios para una escena nueva",
            ) {
                actions.push(MenuAction::SaveSceneAsNew);
            }
            if tool(
                ui,
                edited,
                Glyph::Revert,
                "Descartar cambios: vuelve a lo guardado (Ctrl+Z lo deshace)",
                "Sin cambios que descartar",
            ) {
                actions.push(MenuAction::DiscardScene);
            }
            if tool(
                ui,
                editable,
                Glyph::Dice,
                "Sorpréndeme: varía la escena al azar (Ctrl+Z lo deshace)",
                "Preset de solo lectura",
            ) {
                let seed = ui.input(|i| i.time).to_bits();
                scene::surprise(visual, seed);
            }
            let (sep, _) = ui.allocate_exact_size(vec2(9.0, row), Sense::hover());
            ui.painter().vline(
                sep.center().x,
                sep.y_range().shrink(9.0),
                Stroke::new(1.0, hairline(EDGE_HOVER)),
            );
            if tool(ui, status.can_undo, Glyph::Undo, "Deshacer (Ctrl+Z)", "Nada que deshacer") {
                actions.push(MenuAction::Undo);
            }
            if tool(ui, status.can_redo, Glyph::Redo, "Rehacer (Ctrl+Shift+Z)", "Nada que rehacer")
            {
                actions.push(MenuAction::Redo);
            }
        },
    );
}

/// Píldora de estado: punto y texto del color dado.
fn state_chip(ui: &mut Ui, text: &str, color: Color32) -> Response {
    let galley = ui.painter().layout_no_wrap(text.to_owned(), mono(10.0), color);
    let (rect, response) =
        ui.allocate_exact_size(vec2(galley.size().x + 28.0, 30.0), Sense::hover());
    let pill = rect.shrink2(vec2(0.0, 3.0));
    let painter = ui.painter();
    painter.rect(
        pill,
        12.0,
        with_alpha(color, 20),
        Stroke::new(1.0, with_alpha(color, 90)),
        StrokeKind::Inside,
    );
    painter.circle_filled(pos2(pill.left() + 11.0, pill.center().y), 3.0, color);
    painter.galley(
        pos2(pill.left() + 19.0, pill.center().y - galley.size().y * 0.5),
        galley,
        color,
    );
    response
}

/// «Restablecer ▾» de una sección de la escena: abre la elección entre lo
/// guardado y fábrica, solo para esa sección.
fn reset_menu(
    ui: &mut Ui,
    tab: MenuTab,
    tab_name: &str,
    current: &VisualCfg,
    saved: &VisualCfg,
    actions: &mut Vec<MenuAction>,
) {
    let id = ui.next_auto_id();
    let open = Popup::is_id_open(ui.ctx(), id.with("popup"));
    let button = ghost_button(ui, if open { "Restablecer ▴" } else { "Restablecer ▾" })
        .on_hover_text(format!("Volver «{tab_name}» o toda la escena a lo guardado o a fábrica"));
    let keys = super::history::scene_keys(tab, current.preset).unwrap_or_default();
    let factory = current.factory();
    let to_saved = !current.same_keys(saved, &keys);
    let to_factory = !current.same_keys(&factory, &keys);
    let whole = *current != factory;
    let popup = Popup::menu(&button).align(egui::RectAlign::BOTTOM_END);
    menu::show(popup, 250.0, |ui| {
        let mut option = |ui: &mut Ui, enabled: bool, title: &str, sub: &str, action| {
            let clicked = ui
                .add_enabled_ui(enabled, |ui| menu::detailed(ui, title, sub))
                .inner
                .on_hover_text("Ctrl+Z lo deshace")
                .clicked();
            if clicked {
                actions.push(action);
                ui.close();
            }
        };
        let sub = if to_saved {
            format!("«{tab_name}» como en tu versión guardada")
        } else {
            "Ya está como lo guardado".to_string()
        };
        let action = MenuAction::Reset(tab, ResetTo::Saved);
        option(ui, to_saved, "Esta sección a lo guardado", &sub, action);
        let sub = if to_factory {
            format!("«{tab_name}» con los valores originales")
        } else {
            "Ya está con los valores de fábrica".to_string()
        };
        let action = MenuAction::Reset(tab, ResetTo::Factory);
        option(ui, to_factory, "Esta sección a fábrica", &sub, action);
        // Toda la escena, no solo la sección.
        menu::line(ui);
        let sub = if whole {
            "Todas las secciones; guarda si te quedas así"
        } else {
            "Ya está con los valores de fábrica"
        };
        option(ui, whole, "Toda la escena a fábrica", sub, MenuAction::RestoreFactory);
    });
}

fn origin_label(origin: Origin) -> &'static str {
    match origin {
        Origin::Builtin => "DE FÁBRICA",
        Origin::User => "TUYO",
        Origin::Market => "IMPORTADO",
    }
}

fn text_field(ui: &mut Ui, label: &str, value: &mut String, hint_text: &str) -> bool {
    ui.label(field_label(label));
    let changed = ui
        .add(egui::TextEdit::singleline(value).hint_text(hint_text).desired_width(f32::INFINITY))
        .changed();
    ui.add_space(4.0);
    changed
}

fn tab_library(ui: &mut Ui, cx: &mut TabCtx<'_>) {
    stack(
        ui,
        cx,
        |ui, cx| {
            let index = cx.presets.active_index();
            let origin = cx.presets.active().origin;
            let id = cx.presets.active_id().to_string();
            group_label(ui, &format!("PRESET ACTIVO · {}", origin_label(origin)));
            if let Some(meta) = cx.presets.active_meta_mut() {
                let mut changed = false;
                changed |= text_field(ui, "nombre", &mut meta.name, "Nombre del preset");
                changed |= text_field(ui, "autor", &mut meta.author, "Tu nombre");
                let tags_key = Id::unique(("veeet-tags", meta.id.clone()));
                let mut tags = ui
                    .data(|d| d.get_temp::<String>(tags_key))
                    .unwrap_or_else(|| meta.tags.join(", "));
                if text_field(ui, "etiquetas", &mut tags, "chill, neón, techno") {
                    meta.tags = tags
                        .split(',')
                        .map(|t| t.trim().to_lowercase())
                        .filter(|t| !t.is_empty())
                        .take(8)
                        .collect();
                    changed = true;
                }
                ui.data_mut(|d| d.insert_temp(tags_key, tags));
                ui.label(field_label("descripción"));
                changed |= ui
                    .add(
                        egui::TextEdit::multiline(&mut meta.description)
                            .desired_rows(2)
                            .desired_width(f32::INFINITY),
                    )
                    .changed();
                if changed {
                    cx.presets.mark_dirty();
                }
            } else {
                let p = &cx.presets.active().preset;
                ui.label(RichText::new(&p.name).font(super::theme::display(14.0)).color(INK));
                if !p.author.is_empty() {
                    hint(ui, &format!("por {} · v{}", p.author, p.version));
                }
                if !p.description.is_empty() {
                    ui.label(RichText::new(&p.description).color(INK_SOFT));
                }
                hint(ui, "Duplica este preset para ponerle nombre y guardarlo como tuyo.");
            }
            ui.add_space(8.0);
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = vec2(6.0, 6.0);
                if ghost_button(ui, "Duplicar").clicked() {
                    cx.actions.push(MenuAction::DuplicatePreset(id.clone()));
                }
                if ghost_button(ui, "Exportar…")
                    .on_hover_text("Guardar como archivo .veeet.toml para compartirlo")
                    .clicked()
                {
                    cx.actions.push(MenuAction::ExportPreset(id.clone()));
                }
                if cx.presets.entries()[index].removable() {
                    delete_button(ui, &id, cx.actions);
                }
            });
        },
        |ui, cx| {
            group_label(ui, "NUEVO PRESET");
            hint(ui, "Elige el motor; empieza con sus valores de fábrica.");
            ui.add_space(4.0);
            let button = ghost_button(ui, "Elegir motor ▾");
            menu::show(Popup::menu(&button), 220.0, |ui| {
                if let Some(engine) = super::quick::engines(ui) {
                    cx.actions.push(MenuAction::NewPreset(engine));
                    ui.close();
                }
            });
            ui.add_space(10.0);
            group_label(ui, "MIS PRESETS");
            let mine = || cx.presets.entries().iter().filter(|e| e.origin == Origin::User);
            let total = mine().count();
            if total == 0 {
                hint(ui, "Todavía no has creado ninguno.");
                return;
            }
            let needle = search_field(ui, "veeet-library-search", "Buscar por nombre o etiqueta");
            let active_id = cx.presets.active_id();
            let mut shown = 0;
            for entry in mine().filter(|e| preset_matches(&e.preset, &needle)) {
                shown += 1;
                let selected = entry.preset.id == active_id;
                if preset_row_with_menu(ui, entry, selected, cx.actions).clicked() && !selected {
                    cx.actions.push(MenuAction::SelectPreset(entry.preset.id.clone()));
                }
            }
            if shown == 0 {
                hint(ui, "Ningún preset coincide con la búsqueda.");
            }
        },
    );
}

fn tab_market(ui: &mut Ui, cx: &mut TabCtx<'_>) {
    let a = cx.accent;
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = vec2(6.0, 6.0);
        if accent_button(ui, "Importar…", a)
            .on_hover_text("Instalar archivos .veeet.toml")
            .clicked()
        {
            cx.actions.push(MenuAction::ImportPresets);
        }
        if ghost_button(ui, "Abrir carpeta").clicked() {
            cx.actions.push(MenuAction::OpenMarketFolder);
        }
        if ghost_button(ui, "Recargar")
            .on_hover_text("Volver a leer la carpeta de la galería")
            .clicked()
        {
            cx.actions.push(MenuAction::RescanMarket);
        }
    });
    hint(
        ui,
        "Comparte tus presets con «Exportar…» en Mis presets. También puedes arrastrar archivos a la ventana.",
    );
    ui.add_space(6.0);

    let search_key = Id::unique("veeet-market-search");
    let filter_key = Id::unique("veeet-market-engine");
    let mut search = ui.data(|d| d.get_temp::<String>(search_key)).unwrap_or_default();
    let mut filter = ui.data(|d| d.get_temp::<Option<VisualPreset>>(filter_key)).unwrap_or(None);
    ui.horizontal(|ui| {
        ui.add(
            egui::TextEdit::singleline(&mut search)
                .hint_text("Buscar por nombre, autor o etiqueta")
                .desired_width((ui.available_width() - 130.0).max(80.0)),
        );
        egui::ComboBox::from_id_salt("veeet-market-filter")
            .width(110.0)
            .selected_text(filter.map_or("Todos", VisualPreset::name))
            .show_ui(ui, |ui| {
                ui.selectable_value(&mut filter, None, "Todos");
                for engine in VisualPreset::all() {
                    ui.selectable_value(&mut filter, Some(engine), engine.name());
                }
            });
    });
    ui.data_mut(|d| {
        d.insert_temp(search_key, search.clone());
        d.insert_temp(filter_key, filter);
    });
    ui.add_space(6.0);

    let needle = search.trim().to_lowercase();
    let active_id = cx.presets.active_id().to_string();
    let mut shown = 0;
    let mut installed = 0;
    for entry in cx.presets.entries().iter().filter(|e| e.origin == Origin::Market) {
        installed += 1;
        let p = &entry.preset;
        if filter.is_some_and(|f| f != p.engine()) {
            continue;
        }
        if !preset_matches(p, &needle) {
            continue;
        }
        shown += 1;
        market_card(ui, entry, entry.preset.id == active_id, a, cx.actions);
    }
    if installed == 0 {
        hint(ui, "La galería está vacía. Importa un archivo .veeet.toml que te hayan pasado.");
    } else if shown == 0 {
        hint(ui, "Ningún preset coincide con la búsqueda.");
    }
}

/// Campo de búsqueda que recuerda su texto; devuelve la búsqueda en
/// minúsculas.
fn search_field(ui: &mut Ui, id: &str, hint_text: &str) -> String {
    let key = Id::unique(id);
    let mut search = ui.data(|d| d.get_temp::<String>(key)).unwrap_or_default();
    if ui
        .add(
            egui::TextEdit::singleline(&mut search)
                .hint_text(hint_text)
                .desired_width(f32::INFINITY),
        )
        .changed()
    {
        ui.data_mut(|d| d.insert_temp(key, search.clone()));
    }
    ui.add_space(4.0);
    search.trim().to_lowercase()
}

/// El preset tiene `needle` (ya en minúsculas) en su nombre, autor,
/// descripción o etiquetas.
fn preset_matches(p: &crate::preset::Preset, needle: &str) -> bool {
    needle.is_empty()
        || [&p.name, &p.author, &p.description].iter().any(|t| t.to_lowercase().contains(needle))
        || p.tags.iter().any(|t| t.contains(needle))
}

fn market_card(
    ui: &mut Ui,
    entry: &Entry,
    active: bool,
    accent: Color32,
    actions: &mut Vec<MenuAction>,
) {
    let p = &entry.preset;
    let engine = p.engine();
    let card = ui.scope_builder(UiBuilder::new().sense(Sense::click()), |ui| {
        egui::Frame::new()
            .fill(if active { with_alpha(accent, 22) } else { hairline(6) })
            .stroke(Stroke::new(
                1.0,
                if active { with_alpha(accent, 120) } else { hairline(EDGE_REST) },
            ))
            .corner_radius(10.0)
            .inner_margin(10.0)
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                if let Some(texture) = super::thumbs::texture(ui.ctx(), &entry.thumbnail()) {
                    let width = ui.available_width();
                    ui.add(
                        egui::Image::new(&texture)
                            .fit_to_exact_size(vec2(width, width * 9.0 / 16.0))
                            .corner_radius(6.0),
                    );
                    ui.add_space(6.0);
                }
                ui.horizontal(|ui| {
                    let (rect, _) = ui.allocate_exact_size(vec2(28.0, 28.0), Sense::hover());
                    draw_preset_icon(ui.painter(), rect.shrink(4.0), engine, BRAND_BLUE);
                    ui.vertical(|ui| {
                        ui.label(
                            RichText::new(&p.name).font(super::theme::display(12.5)).color(INK),
                        );
                        let mut meta = engine.name().to_string();
                        if !p.author.is_empty() {
                            meta = format!("{meta} · por {}", p.author);
                        }
                        meta = format!("{meta} · v{}", p.version);
                        if !p.tags.is_empty() {
                            meta = format!("{meta} · #{}", p.tags.join(" #"));
                        }
                        hint(ui, &meta);
                    });
                });
                if !p.description.is_empty() {
                    ui.add(Label::new(RichText::new(&p.description).color(INK_SOFT)).wrap());
                }
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 6.0;
                    if active {
                        ui.add_enabled_ui(false, |ui| accent_button(ui, "En uso", accent));
                    } else if accent_button(ui, "Usar", accent).clicked() {
                        actions.push(MenuAction::SelectPreset(p.id.clone()));
                    }
                    if ghost_button(ui, "Duplicar para editar").clicked() {
                        actions.push(MenuAction::DuplicatePreset(p.id.clone()));
                    }
                    let more = icon_button(ui, Glyph::More, BRAND_BLUE, false)
                        .on_hover_text("Más opciones");
                    preset_actions(Popup::menu(&more), entry, active, actions);
                });
            });
    });
    preset_actions(Popup::context_menu(&card.response), entry, active, actions);
    ui.add_space(6.0);
}

fn tab_grid(ui: &mut Ui, cx: &mut TabCtx<'_>) {
    stack(
        ui,
        cx,
        |ui, cx| {
            let (a, v) = (cx.accent, &mut cx.config.visual);
            let saved = cx.presets.saved_params();
            group_label(ui, "COPIAS");
            let title = Title::new("Repetir en mosaico", was_on(v.grid_tile, saved.grid_tile));
            toggle(ui, &mut v.grid_tile, title, a);
            ui.add_enabled_ui(v.grid_tile, |ui| {
                let rows = was(&v.grid_tile_rows, &saved.grid_tile_rows, u32::to_string);
                let title = Title::new("filas", rows);
                if slider_u32(ui, title, &mut v.grid_tile_rows, r::GRID_ROWS, a).double_clicked() {
                    v.grid_tile_rows = VisualCfg::defaults_for(v.preset).grid_tile_rows;
                }
            });
        },
        |ui, cx| {
            let (a, v) = (cx.accent, &mut cx.config.visual);
            let saved = cx.presets.saved_params();
            group_label(ui, "MEZCLA");
            ui.add_enabled_ui(v.grid_tile, |ui| {
                vslider!(ui, v, saved, "solape", grid_tile_overlap, r::UNIT, a);
                vslider!(ui, v, saved, "opacidad", grid_tile_opacity, r::UNIT, a);
            });
        },
    );
}

fn tab_window(ui: &mut Ui, cx: &mut TabCtx<'_>) {
    stack(
        ui,
        cx,
        |ui, cx| {
            let a = cx.accent;
            let w = &mut cx.config.window;
            group_label(ui, "COMPORTAMIENTO");
            if toggle(ui, &mut w.follow_spotify, "Seguir a Spotify", a).changed() {
                cx.actions.push(MenuAction::FollowChanged);
            }
            if toggle(ui, &mut w.always_on_top, "Siempre visible", a).changed() {
                cx.actions.push(MenuAction::TopmostChanged);
            }
            toggle(ui, &mut w.ui_auto_hide, "Ocultar controles en pantalla completa", a);
            ui.add_space(8.0);
            group_label(ui, "ACTUALIZACIONES");
            toggle(ui, &mut cx.config.update.check_on_start, "Buscar al abrir", a);
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = vec2(6.0, 6.0);
                let (text, button) = match cx.update {
                    UpdateState::Checking => ("Buscando…".to_string(), None),
                    UpdateState::Downloading => ("Descargando…".to_string(), None),
                    UpdateState::Available(r) => (
                        format!("Disponible: {}", r.version),
                        Some((format!("Actualizar a {}", r.version), MenuAction::ApplyUpdate)),
                    ),
                    UpdateState::UpToDate => (
                        format!("Veeet {CURRENT_VERSION} está al día"),
                        Some(("Buscar ahora".to_string(), MenuAction::CheckUpdate)),
                    ),
                    UpdateState::Error(msg) => {
                        (msg.clone(), Some(("Reintentar".to_string(), MenuAction::CheckUpdate)))
                    }
                    UpdateState::Idle => (
                        format!("Veeet {CURRENT_VERSION}"),
                        Some(("Buscar ahora".to_string(), MenuAction::CheckUpdate)),
                    ),
                };
                ui.label(text);
                if let Some((label, action)) = button {
                    let response = if action == MenuAction::ApplyUpdate {
                        accent_button(ui, &label, a)
                    } else {
                        ghost_button(ui, &label)
                    };
                    if response.clicked() {
                        cx.actions.push(action);
                    }
                }
            });
        },
        |ui, cx| {
            let a = cx.accent;
            group_label(ui, "MODOS SIN BORDES");
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = vec2(6.0, 6.0);
                let mode = cx.config.mode;
                let mut mode_button = |ui: &mut Ui, label: &str, target: WindowMode| {
                    let response = seg_button(ui, label, mode == target, a);
                    if response.clicked() && mode != target {
                        cx.actions.push(MenuAction::SetMode(target));
                    }
                };
                mode_button(ui, "Ventana", WindowMode::Windowed);
                mode_button(ui, "Acoplar", WindowMode::Docked);
                mode_button(ui, "Flotante", WindowMode::Overlay);
            });
            ui.add_space(8.0);
            let w = &mut cx.config.window;
            slider(ui, "opacidad flotante", &mut w.overlay_opacity, r::OVERLAY_OPACITY, a);
            toggle(ui, &mut w.overlay_click_through, "Ignorar clics en modo flotante", a);
            ui.add_space(10.0);
            group_label(ui, "ACERCA DE");
            about(ui, cx.actions);
        },
    );
}

fn tab_audio(ui: &mut Ui, cx: &mut TabCtx<'_>) {
    stack(
        ui,
        cx,
        |ui, cx| {
            let a = cx.accent;
            group_label(ui, "FUENTE");
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = vec2(6.0, 6.0);
                let au = &mut cx.config.audio;
                let mut mode_button =
                    |ui: &mut Ui, label: &str, hint: &str, target: CaptureMode| {
                        let response = seg_button(ui, label, au.mode == target, a);
                        if response.on_hover_text(hint).clicked() {
                            au.mode = target;
                        }
                    };
                mode_button(
                    ui,
                    "Automático",
                    "Elige sola la app que está sonando",
                    CaptureMode::Auto,
                );
                mode_button(
                    ui,
                    "Todo el sistema",
                    "Mezcla todo lo que suena en el PC",
                    CaptureMode::Device,
                );
            });
            ui.add_space(4.0);
            ui.add(Label::new(RichText::new(cx.audio).font(mono(10.0)).color(INK_SOFT)).truncate());
            ui.add_space(8.0);
            group_label(ui, "APPS CON AUDIO");
            if cx.apps.is_empty() {
                ui.label(RichText::new("No suena nada").color(INK_FAINT));
            }
            for app in cx.apps {
                let au = &mut cx.config.audio;
                let selected =
                    au.mode == CaptureMode::App && au.process.eq_ignore_ascii_case(&app.exe);
                if app_row(ui, app, selected, a).on_hover_text("Escuchar solo esta app").clicked() {
                    au.mode = CaptureMode::App;
                    au.process = app.exe.clone();
                }
            }
        },
        |ui, _cx| {
            group_label(ui, "CÓMO ELIGE");
            hint(ui, "Automático sigue a la app que suena; elegir una app la fija.");
            hint(ui, "La reacción al audio de cada escena está en Escena · Reacción.");
        },
    );
}

/// Logo, versión y crédito a Stay True.
fn about(ui: &mut Ui, actions: &mut Vec<MenuAction>) {
    use super::titlebar::{CREDIT, CREDIT_URL, paint_logo};
    ui.horizontal(|ui| {
        let (rect, _) = ui.allocate_exact_size(vec2(56.0, 56.0), Sense::hover());
        paint_logo(ui, rect, 1.0);
        ui.add_space(6.0);
        ui.vertical(|ui| {
            ui.add_space(4.0);
            ui.label(
                RichText::new(format!("Veeet {CURRENT_VERSION}")).font(display(15.0)).color(INK),
            );
            ui.label(RichText::new(CREDIT).font(body(11.5)).color(INK_SOFT));
            if ui
                .add(
                    egui::Label::new(
                        RichText::new("staytruemx.com")
                            .font(mono(10.0))
                            .color(INK_MUTED)
                            .underline(),
                    )
                    .sense(Sense::click()),
                )
                .on_hover_text(CREDIT_URL)
                .on_hover_cursor(egui::CursorIcon::PointingHand)
                .clicked()
            {
                actions.push(MenuAction::OpenWebsite);
            }
        });
    });
}

/// Cómo reacciona al audio la escena activa (se guarda en el preset).
fn tab_reaction(ui: &mut Ui, cx: &mut TabCtx<'_>) {
    stack(
        ui,
        cx,
        |ui, cx| {
            let (a, v) = (cx.accent, &mut cx.config.visual);
            let saved = cx.presets.saved_params();
            group_label(ui, "MOVIMIENTO Y ESPECTRO");
            vslider!(ui, v, saved, "suavizado del movimiento", smoothing, r::UNIT, a);
            vslider!(ui, v, saved, "suavizado del espectro", spectrum_smoothing, r::UNIT, a);
            if v.preset.uses("freq_influence") {
                vslider!(ui, v, saved, "peso de frecuencias", freq_influence, r::UNIT, a);
            }
        },
        |ui, cx| {
            let (a, v) = (cx.accent, &mut cx.config.visual);
            let saved = cx.presets.saved_params();
            group_label(ui, "GOLPES");
            vslider!(ui, v, saved, "sensibilidad a golpes", beat_sensitivity, r::UNIT, a);
            hint(ui, "Cada escena guarda su propia reacción al audio.");
        },
    );
}

/// Fila de la lista de apps: punto de actividad, nombre y título de ventana.
fn app_row(ui: &mut Ui, app: &AudioApp, selected: bool, accent: Color32) -> Response {
    let width = ui.available_width();
    let (rect, response) = ui.allocate_exact_size(vec2(width, 30.0), Sense::click());
    let painter = ui.painter_at(rect);
    let hovered = response.hovered();
    if selected || hovered {
        let fill = if selected { with_alpha(accent, 34) } else { hairline(8) };
        painter.rect(
            rect,
            8.0,
            fill,
            Stroke::new(1.0, if selected { with_alpha(accent, 140) } else { hairline(EDGE_HOVER) }),
            StrokeKind::Inside,
        );
    }
    let dot = pos2(rect.left() + 12.0, rect.center().y);
    let active = app.is_active();
    painter.circle_filled(dot, 3.5, if active { accent } else { INK_FAINT });
    if active {
        painter.circle_stroke(dot, 6.0, Stroke::new(1.0, with_alpha(accent, 90)));
    }

    let text_left = rect.left() + 24.0;
    let name = app.display_name();
    let galley = painter.layout_no_wrap(
        name,
        egui::FontId::proportional(11.5),
        if selected { INK } else { INK_SOFT },
    );
    let name_w = galley.size().x;
    painter.galley(pos2(text_left, rect.center().y - galley.size().y * 0.5), galley, INK);
    if !app.title.is_empty() {
        let left = text_left + name_w + 8.0;
        let max_w = (rect.right() - 8.0 - left).max(0.0);
        let mut job = egui::text::LayoutJob::single_section(
            app.title.clone(),
            egui::TextFormat::simple(mono(9.5), INK_FAINT),
        );
        job.wrap = egui::text::TextWrapping::truncate_at_width(max_w);
        let galley = ui.fonts_mut(|f| f.layout_job(job));
        painter.galley(pos2(left, rect.center().y - galley.size().y * 0.5), galley, INK_FAINT);
    }
    if hovered {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    response
}

#[cfg(test)]
mod tests {
    use super::*;
    use eframe::egui::{
        Context, Event, FontDefinitions, FontFamily, Pos2, RawInput, Shape, epaint::ClippedShape,
    };

    fn texts(shapes: &[ClippedShape]) -> Vec<(String, Pos2)> {
        fn collect(shape: &Shape, out: &mut Vec<(String, Pos2)>) {
            match shape {
                Shape::Text(t) => {
                    out.push((t.galley.text().to_string(), t.pos + t.galley.size() * 0.5));
                }
                Shape::Vec(shapes) => shapes.iter().for_each(|shape| collect(shape, out)),
                _ => {}
            }
        }
        let mut out = Vec::new();
        shapes.iter().for_each(|clipped| collect(&clipped.shape, &mut out));
        out
    }

    fn dots(shapes: &[ClippedShape]) -> usize {
        fn count(shape: &Shape) -> usize {
            match shape {
                Shape::Circle(c) => usize::from(c.radius == 3.0 && c.fill == BRAND_VIOLET),
                Shape::Vec(shapes) => shapes.iter().map(count).sum(),
                _ => 0,
            }
        }
        shapes.iter().map(|clipped| count(&clipped.shape)).sum()
    }

    /// El ajuste cambiado lleva su punto, igual que su sección, y al pasar el
    /// puntero dice lo que valía. Sin cambios no se marca nada.
    #[test]
    fn el_ajuste_cambiado_se_marca_y_dice_lo_que_valia() {
        let ctx = Context::default();
        let mut fonts = FontDefinitions::default();
        let family = fonts.families[&FontFamily::Proportional].clone();
        for name in ["outfit", "mono"] {
            fonts.families.insert(FontFamily::Name(name.into()), family.clone());
        }
        ctx.set_fonts(fonts);

        let root = std::env::temp_dir().join("veeet-test-panel-sin-archivos");
        let mut presets =
            PresetStore::open(root, &crate::preset::builtin_id(VisualPreset::StayTrue));
        let saved = presets.saved_params().clone();
        assert_eq!(saved.preset, VisualPreset::StayTrue);
        let mut config = Config { visual: saved.clone(), ..Config::default() };
        let mut frame = |visual: &VisualCfg, mut tab: MenuTab, pointer: Option<Pos2>| {
            config.visual = visual.clone();
            let mut shapes = Vec::new();
            for _ in 0..3 {
                let screen = Rect::from_min_size(Pos2::ZERO, vec2(1280.0, 1400.0));
                let events = pointer.map(Event::PointerMoved).into_iter().collect();
                let input = RawInput { screen_rect: Some(screen), events, ..Default::default() };
                let status = Status {
                    source: "",
                    audio: "",
                    apps: &[],
                    fps: 60.0,
                    can_undo: false,
                    can_redo: false,
                    scene_state: SceneState::Edited,
                    notice: None,
                    update: &UpdateState::Idle,
                };
                let mut output = ctx.run_ui(input, |ui| {
                    draw_dock(ui, screen, &mut tab, &mut config, &mut presets, &status);
                });
                output.textures_delta.clear();
                shapes = output.shapes;
            }
            shapes
        };
        let before = |shapes: &[ClippedShape]| -> Vec<String> {
            texts(shapes).into_iter().map(|t| t.0).filter(|t| t.starts_with("antes")).collect()
        };
        // El chip «Editado» lleva su propio punto violeta.
        let own = dots(&frame(&saved, MenuTab::Preset, None));

        type Case = (MenuTab, &'static str, &'static str, fn(&mut VisualCfg));
        let cases: [Case; 5] = [
            (MenuTab::Preset, "tamaño", "antes 1.00", |v| v.staytrue_size = 1.5),
            (MenuTab::Preset, "estilo", "antes logo", |v| v.staytrue_style = 3),
            (MenuTab::Light, "contraste", "antes 1.00", |v| v.contrast = 1.4),
            (MenuTab::Color, "Reflejar arriba a abajo", "antes no", |v| v.mirror_y = true),
            (MenuTab::Color, "fondo", "antes", |v| v.background = [9, 9, 9]),
        ];
        for (tab, label, was, change) in cases {
            let mut visual = saved.clone();
            change(&mut visual);
            let shapes = frame(&visual, tab, Some(Pos2::ZERO));
            // Uno en el ajuste y otro en su sección.
            assert_eq!(dots(&shapes), own + 2, "{label}");
            assert!(before(&shapes).is_empty(), "{label}: solo con el puntero encima");
            let at = texts(&shapes).into_iter().find(|t| t.0 == label).expect(label).1;
            assert_eq!(before(&frame(&visual, tab, Some(at))), [was], "{label}");
        }
        assert_eq!(dots(&frame(&saved, MenuTab::Preset, Some(Pos2::ZERO))), own);
    }
}
