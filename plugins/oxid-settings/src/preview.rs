use crate::accent::accent_color;
use crate::Glass;
use rust_glass::prelude::*;
use winrust_common::style as st;

impl Glass {
    /// The glass of the dock with these settings, as liquid.rs in the bar makes it: rust-glass's REGULAR glass,
    /// moving towards its CLEAR glass as the clarity rises.
    fn dock_material(&self) -> Material {
        let (r, c, t) = (Material::REGULAR, Material::CLEAR, self.clarity * 0.85);
        let mix = |a: f32, b: f32, t: f32| a + (b - a) * t;
        Material {
            refraction: mix(r.refraction, c.refraction, t),
            depth: mix(r.depth, c.depth, t),
            outer_refraction: mix(r.outer_refraction, c.outer_refraction, t),
            dispersion: mix(r.dispersion, c.dispersion, t),
            blur: mix(r.blur * 1.25, c.blur, t),
            light_range: (mix(r.light_range.0, c.light_range.0, t), 1.0),
            dark_range: (mix(r.dark_range.0, c.dark_range.0, t), mix(r.dark_range.1, c.dark_range.1, t * 0.6)),
            saturation: mix(r.saturation, c.saturation, t),
            rim: mix(r.rim, c.rim, t),
            inner_glow: mix(r.inner_glow, c.inner_glow, t),
            inner_shadow: mix(r.inner_shadow, c.inner_shadow, t),
            shadow: 0.0,
            light_spill: 0.0,
            ..r
        }
    }

    /// A small dock over the wallpaper that follows the settings as they change: Start, the search pill, apps.
    pub(crate) fn preview(&self, ctx: &mut Context, area: Rect) {
        let n = 6;
        let (icon, h) = st::dock_sizes(st::DOCK_ICONS[self.icon], self.cfg.dock, 0.0);
        let cell = icon + 12.0;
        let search = [0.0, 40.0, 150.0][self.search.min(2)];
        let pill = self.search == 2;
        let tv = if self.cfg.taskview { 40.0 } else { 0.0 };
        let w = 12.0 + cell + search + tv + 29.0 + cell * n as f32 + 12.0;
        let (gap, side) = (10.0, 128.0); // the second dock: network, notifications, the time
        let dock = Rect::from_center_size(vec2(area.center().x - (gap + side) / 2.0, area.max.y - h / 2.0 - 22.0), vec2(w, h));
        let radius = (h / 2.0) * (0.12 + 0.88 * self.round);
        ctx.theme.glass_tint = self.tint;
        let dark = self.dark();
        ctx.theme.dark = dark;
        let ink = if dark { Color::WHITE } else { Color::gray(0.1) };
        let accent = accent_color(self.accent);
        let colors = [accent, Color::ORANGE, Color::GREEN, Color::PINK, Color::INDIGO, Color::TEAL];
        let icons = [Icon::Folder, Icon::Mail, Icon::Music, Icon::Photo, Icon::Calendar, Icon::Gear];
        let dots = self.cfg.dots;
        Panel::new("preview-dock", dock).corner(Corner::Radius(radius)).material(self.dock_material()).padding(0.0).show(ctx, |ui| {
            let mut p = ui.painter();
            let mid = dock.center().y;
            let mut x = dock.min.x + 12.0;
            p.icon(vec2(x + cell / 2.0, mid), icon * 0.6, Icon::Grid, ink.alpha(0.9));
            x += cell;
            if pill {
                let r = rect(x + 8.0, dock.min.y + 6.0, search - 8.0, h - 12.0);
                p.fill(r, Corner::Capsule, Color::WHITE.alpha(if dark { 0.1 } else { 0.5 }));
                p.icon(vec2(r.min.x + 18.0, mid), 13.0, Icon::Search, ink.alpha(0.6));
            } else if search > 0.0 {
                p.icon(vec2(x + search / 2.0, mid), 16.0, Icon::Search, ink.alpha(0.9));
            }
            x += search;
            if tv > 0.0 {
                p.icon(vec2(x + tv / 2.0, mid), 17.0, Icon::Layers, ink.alpha(0.9));
                x += tv;
            }
            p.fill(rect(x + 14.0, dock.min.y + 13.0, 1.0, h - 26.0), Corner::Radius(0.0), ink.alpha(0.2));
            x += 29.0;
            for i in 0..n {
                let cx = x + cell * (i as f32 + 0.5);
                let r = Rect::from_center_size(vec2(cx, mid - 1.0), vec2(icon, icon));
                p.gradient(r, icon * 0.23, colors[i].lerp(Color::WHITE, 0.18), colors[i], vec2(0.0, 1.0));
                p.icon(r.center(), icon * 0.5, icons[i], Color::WHITE);
                if dots && i < 3 {
                    p.fill(Rect::from_center_size(vec2(cx, dock.max.y - 3.0), vec2(4.0, 4.0)), Corner::Capsule, ink.alpha(if i == 1 { 0.95 } else { 0.6 }));
                }
            }
        });
        let second = rect(dock.max.x + gap, dock.min.y, side, h);
        Panel::new("preview-second", second).corner(Corner::Radius(radius)).material(self.dock_material()).padding(0.0).show(ctx, |ui| {
            let mut p = ui.painter();
            let mid = second.center().y;
            for (i, icon) in [Icon::Wifi, Icon::Bell, Icon::Calendar].into_iter().enumerate() {
                p.icon(vec2(second.min.x + 28.0 + 36.0 * i as f32, mid), 15.0, icon, ink.alpha(0.9));
            }
        });
        ctx.theme.dark = true;
    }
}
