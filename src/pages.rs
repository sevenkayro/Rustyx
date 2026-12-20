use crate::storage::{Bookmark, Profile};
use crate::theme::AppearanceSettings;

pub struct SettingsPageData<'a> {
    pub settings: &'a AppearanceSettings,
    pub rule_count: u64,
    pub blocked_total: u64,
    pub startup_ms: u64,
    pub profiles: &'a [Profile],
    pub active_profile_id: i64,
    pub notif_perms: &'a [(String, bool)],
    pub dark_exceptions: &'a [String],
    pub initial_tab: &'a str,
}

pub const NEWTAB_URL: &str = "rustyx://newtab";
pub const SETTINGS_URL: &str = "rustyx://settings";

pub fn is_internal_url(url: &str) -> bool {
    url == NEWTAB_URL || url == SETTINGS_URL || url.starts_with("rustyx://settings/")
}

pub fn settings_tab_from_url(url: &str) -> &'static str {
    let tab = url
        .strip_prefix("rustyx://settings/")
        .unwrap_or("adblock")
        .split(['?', '#'])
        .next()
        .unwrap_or("adblock");
    match tab {
        "adblock" => "adblock",
        "privacy" => "privacy",
        "account" => "account",
        "tabs" => "tabs",
        "shortcuts" => "shortcuts",
        "newtab" => "newtab",
        "panel" => "panel",
        "spaces" => "spaces",
        "web" => "web",
        "themes" => "themes",
        "toast" => "toast",
        "effects" => "effects",
        _ => "adblock",
    }
}

/// Shared lightweight Canvas script for custom gradient + tiny twinkling stars + tiny drifting snow.
const BACKGROUND_JS: &str = r#"
function createAtmosphereCanvas(canvas, getSettings) {
  const ctx = canvas.getContext('2d');
  let width = 0, height = 0, dpr = Math.min(window.devicePixelRatio || 1, 2);
  let stars = [], flakes = [], raindrops = [], fireflies = [], embers = [], petals = [], sparks = [];
  let lastT = performance.now();
  let time = 0;

  function resize() {
    width = canvas.clientWidth || window.innerWidth;
    height = canvas.clientHeight || window.innerHeight;
    canvas.width = Math.max(1, Math.floor(width * dpr));
    canvas.height = Math.max(1, Math.floor(height * dpr));
    ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
  }

  function hexToRgb(hex) {
    const h = (hex || '#161614').replace('#', '').trim();
    if (h.length !== 6) return [22, 22, 20];
    return [
      parseInt(h.slice(0, 2), 16) || 0,
      parseInt(h.slice(2, 4), 16) || 0,
      parseInt(h.slice(4, 6), 16) || 0,
    ];
  }

  function seedStars(count) {
    stars = [];
    const auroraPalette = ['#00DFA5', '#00FFC3', '#00CFA0'];
    for (let i = 0; i < count; i++) {
      const big = Math.random() > 0.88;
      stars.push({
        x: Math.random(),
        y: Math.random(),
        r: big ? (2.2 + Math.random() * 1.4) : (0.9 + Math.random() * 1.25),
        phase: Math.random() * Math.PI * 2,
        freq: 0.35 + Math.random() * 0.85,
        cross: Math.random() > 0.90,
        glow: big || Math.random() > 0.62,
        paletteIdx: i % auroraPalette.length,
        auroraColor: auroraPalette[i % auroraPalette.length],
      });
    }
  }

  function seedFlakes(count) {
    flakes = [];
    for (let i = 0; i < count; i++) {
      flakes.push({
        x: Math.random(),
        y: Math.random(),
        r: 0.5 + Math.random() * 0.9,
        speed: 0.55 + Math.random() * 0.95,
        driftPhase: Math.random() * Math.PI * 2,
        soft: Math.random() > 0.45,
      });
    }
  }

  function drawBackground(s) {
    if (s.gradient_enabled) {
      const ang = ((s.grad_angle || 0) - 90) * Math.PI / 180;
      const dx = Math.cos(ang), dy = Math.sin(ang);
      const len = Math.hypot(width, height) * 0.52;
      const cx = width * 0.5, cy = height * 0.5;
      const grad = ctx.createLinearGradient(cx - dx * len, cy - dy * len, cx + dx * len, cy + dy * len);
      grad.addColorStop(0, s.grad_color1 || '#161614');
      grad.addColorStop(1, s.grad_color2 || '#222426');
      ctx.fillStyle = grad;
    } else {
      ctx.fillStyle = s.grad_color1 || '#161614';
    }
    ctx.fillRect(0, 0, width, height);
  }

  function drawStars(s) {
    if (!s.stars_enabled) return;
    const baseOp = s.stars_opacity ?? 0.78;
    const scale = s.stars_size ?? 1.0;
    const isAurora = !!s.aurora_enabled;
    const [defR, defG, defB] = hexToRgb(s.stars_color);

    for (const st of stars) {
      let tw = 1.0;
      if (s.stars_twinkle) {
        tw = isAurora
          ? (0.58 + 0.42 * (0.5 + 0.5 * Math.sin(time * st.freq + st.phase)))
          : (0.35 + 0.65 * (0.5 + 0.5 * Math.sin(time * st.freq + st.phase)));
      }
      const alpha = Math.max(0.06, Math.min(1, baseOp * tw));
      const x = st.x * width;
      const y = st.y * height;
      const rad = st.r * (isAurora ? Math.max(0.75, scale * 0.78) : scale);
      const [r, g, b] = isAurora ? hexToRgb(st.auroraColor) : [defR, defG, defB];

      if (isAurora && st.glow) {
        const gr = ctx.createRadialGradient(x, y, 0, x, y, rad * 3.8);
        gr.addColorStop(0, `rgba(${r},${g},${b},${(alpha * 0.68).toFixed(3)})`);
        gr.addColorStop(0.45, `rgba(${r},${g},${b},${(alpha * 0.22).toFixed(3)})`);
        gr.addColorStop(1, `rgba(${r},${g},${b},0)`);
        ctx.fillStyle = gr;
        ctx.beginPath();
        ctx.arc(x, y, rad * 3.8, 0, Math.PI * 2);
        ctx.fill();
      }

      ctx.fillStyle = `rgba(${r},${g},${b},${alpha.toFixed(3)})`;
      ctx.beginPath();
      ctx.arc(x, y, rad, 0, Math.PI * 2);
      ctx.fill();

      if (!isAurora && st.cross && rad >= 1.1) {
        const arm = rad * 2.15;
        ctx.strokeStyle = `rgba(${r},${g},${b},${(alpha * 0.55).toFixed(3)})`;
        ctx.lineWidth = 0.75;
        ctx.beginPath();
        ctx.moveTo(x - arm, y);
        ctx.lineTo(x + arm, y);
        ctx.moveTo(x, y - arm);
        ctx.lineTo(x, y + arm);
        ctx.stroke();
      }
    }
  }

  function drawFlakes(s, dt) {
    if (!s.snow_enabled) return;
    const [r, g, b] = hexToRgb(s.snow_color);
    const baseOp = s.snow_opacity ?? 0.68;
    const scale = s.snow_size ?? 2.0;
    const speed = s.snow_speed ?? 0.65;
    const drift = s.snow_drift ?? 0.35;

    for (const f of flakes) {
      f.y += (dt * 28 * speed * f.speed) / Math.max(180, height);
      f.x += (dt * 16 * drift * Math.sin(time * 0.8 + f.driftPhase)) / Math.max(240, width);
      if (f.y > 1.03) { f.y = -0.03; f.x = Math.random(); }
      if (f.x > 1.03) f.x = -0.03;
      if (f.x < -0.03) f.x = 1.03;

      const x = f.x * width;
      const y = f.y * height;
      const rad = f.r * scale;
      const alpha = Math.max(0.08, Math.min(1, baseOp * (f.soft ? 0.62 : 0.95)));

      ctx.fillStyle = `rgba(${r},${g},${b},${alpha.toFixed(3)})`;
      ctx.beginPath();
      ctx.arc(x, y, rad, 0, Math.PI * 2);
      ctx.fill();
    }
  }

  function seedExtras(s) {
    const rc = s.rain_count || 55;
    if (raindrops.length !== rc) {
      raindrops = Array.from({length: rc}, () => ({
        x: Math.random(), y: Math.random(), len: 8 + Math.random() * 14, sp: 1.4 + Math.random() * 1.2
      }));
    }
    const fc = s.fireflies_count || 28;
    if (fireflies.length !== fc) {
      fireflies = Array.from({length: fc}, () => ({
        x: Math.random(), y: Math.random(), ph: Math.random() * Math.PI * 2, sp: 0.4 + Math.random() * 0.8
      }));
    }
    const ec = s.embers_count || 35;
    if (embers.length !== ec) {
      embers = Array.from({length: ec}, () => ({
        x: Math.random(), y: Math.random(), r: 0.8 + Math.random() * 1.4, sp: 0.5 + Math.random() * 0.9, ph: Math.random() * Math.PI * 2
      }));
    }
    const pc = s.petals_count || 24;
    if (petals.length !== pc) {
      petals = Array.from({length: pc}, () => ({
        x: Math.random(), y: Math.random(), r: 1.6 + Math.random() * 2.0, sp: 0.45 + Math.random() * 0.7, ph: Math.random() * Math.PI * 2
      }));
    }
    const sc = s.sparks_count || 30;
    if (sparks.length !== sc) {
      sparks = Array.from({length: sc}, () => ({
        x: Math.random(), y: Math.random(), r: 0.7 + Math.random() * 1.1, sp: 0.8 + Math.random() * 1.4, ph: Math.random() * Math.PI * 2
      }));
    }
  }

  function drawExtras(s, dt) {
    if (s.rain_enabled) {
      const [r, g, b] = hexToRgb(s.rain_color || '#aacdeb');
      const op = s.rain_opacity ?? 0.32;
      const sz = s.rain_size ?? 1.0;
      const spd = s.rain_speed ?? 1.0;
      ctx.strokeStyle = `rgba(${r},${g},${b},${op.toFixed(3)})`;
      ctx.lineWidth = Math.max(0.7, 1.0 * sz * 0.8);
      for (const d of raindrops) {
        d.y += (dt * 420 * spd * d.sp) / Math.max(200, height);
        d.x -= (dt * 36 * spd) / Math.max(240, width);
        if (d.y > 1.05) { d.y = -0.05; d.x = Math.random(); }
        if (d.x < -0.05) d.x = 1.05;
        const x = d.x * width, y = d.y * height;
        ctx.beginPath(); ctx.moveTo(x, y); ctx.lineTo(x - 2.5 * sz, y + d.len * sz); ctx.stroke();
      }
    }
    if (s.fireflies_enabled) {
      const [r, g, b] = hexToRgb(s.fireflies_color || '#d7e691');
      const op = s.fireflies_opacity ?? 0.72;
      const sz = s.fireflies_size ?? 1.8;
      const spd = s.fireflies_speed ?? 1.0;
      for (const f of fireflies) {
        f.x += (dt * 12 * spd * Math.sin(time * 0.7 + f.ph)) / Math.max(240, width);
        f.y += (dt * 10 * spd * Math.cos(time * 0.6 + f.ph)) / Math.max(200, height);
        const pulse = 0.25 + 0.75 * (0.5 + 0.5 * Math.sin(time * 2.1 * f.sp + f.ph));
        ctx.fillStyle = `rgba(${r},${g},${b},${(pulse * op).toFixed(3)})`;
        ctx.beginPath(); ctx.arc(f.x * width, f.y * height, sz, 0, Math.PI * 2); ctx.fill();
      }
    }
    if (s.embers_enabled) {
      const [r, g, b] = hexToRgb(s.embers_color || '#e88a48');
      const op = s.embers_opacity ?? 0.65;
      const sz = s.embers_size ?? 1.4;
      const spd = s.embers_speed ?? 1.0;
      for (const e of embers) {
        e.y -= (dt * 36 * spd * e.sp) / Math.max(200, height);
        e.x += (dt * 14 * Math.sin(time * 1.4 + e.ph)) / Math.max(240, width);
        if (e.y < -0.05) { e.y = 1.05; e.x = Math.random(); }
        ctx.fillStyle = `rgba(${r},${g},${b},${op.toFixed(3)})`;
        ctx.beginPath(); ctx.arc(e.x * width, e.y * height, e.r * sz * 0.75, 0, Math.PI * 2); ctx.fill();
      }
    }
    if (s.petals_enabled) {
      const [r, g, b] = hexToRgb(s.petals_color || '#e8afbe');
      const op = s.petals_opacity ?? 0.55;
      const sz = s.petals_size ?? 2.0;
      const spd = s.petals_speed ?? 1.0;
      for (const p of petals) {
        p.y += (dt * 26 * spd * p.sp) / Math.max(200, height);
        p.x += (dt * 22 * Math.sin(time * 1.1 + p.ph)) / Math.max(240, width);
        if (p.y > 1.05) { p.y = -0.05; p.x = Math.random(); }
        ctx.fillStyle = `rgba(${r},${g},${b},${op.toFixed(3)})`;
        ctx.beginPath();
        ctx.ellipse(p.x * width, p.y * height, p.r * sz * 0.65, p.r * sz * 0.35, time + p.ph, 0, Math.PI * 2);
        ctx.fill();
      }
    }
    if (s.sparks_enabled) {
      const [r, g, b] = hexToRgb(s.sparks_color || '#ffd078');
      const op = s.sparks_opacity ?? 0.75;
      const sz = s.sparks_size ?? 1.5;
      const spd = s.sparks_speed ?? 1.0;
      for (const k of sparks) {
        k.y -= (dt * 52 * spd * k.sp) / Math.max(200, height);
        k.x += (dt * 28 * Math.sin(time * 3.0 + k.ph)) / Math.max(240, width);
        if (k.y < -0.05) { k.y = 1.05; k.x = Math.random(); }
        const tw = 0.35 + 0.65 * Math.abs(Math.sin(time * 5.0 + k.ph));
        ctx.fillStyle = `rgba(${r},${g},${b},${(op * tw).toFixed(3)})`;
        ctx.beginPath(); ctx.arc(k.x * width, k.y * height, k.r * sz * 0.75, 0, Math.PI * 2); ctx.fill();
      }
    }
  }

  function drawAurora(s) {
    if (!s.aurora_enabled) return;
    const inten = Math.max(0.1, Math.min(1, s.aurora_intensity ?? 0.52));
    const [r1, g1, b1] = hexToRgb(s.aurora_color1 || '#00E6B0');
    const [r2, g2, b2] = hexToRgb(s.aurora_color2 || '#00FFC3');
    const [r3, g3, b3] = hexToRgb(s.aurora_color3 || '#A000FF');

    // Deep dark cosmic green-black base (#001B17 -> near-black center/top)
    const baseGrad = ctx.createLinearGradient(0, 0, 0, height);
    baseGrad.addColorStop(0, '#000807');
    baseGrad.addColorStop(0.45, '#00110E');
    baseGrad.addColorStop(1, '#00241C');
    ctx.fillStyle = baseGrad;
    ctx.fillRect(0, 0, width, height);

    ctx.save();
    ctx.globalCompositeOperation = 'screen';

    // Exact cosmic nebula clouds matching reference screenshot:
    // bright bottom-left emerald glow, right/left blurred green clouds, subtle top-right & bottom-right plumes
    const blobs = [
      { cx: 0.06 + 0.03 * Math.sin(time * 0.16), cy: 0.96 + 0.02 * Math.cos(time * 0.13), rad: 0.56, c: [0, 210, 130], a: inten * 0.85 },
      { cx: 0.18 + 0.04 * Math.cos(time * 0.14), cy: 0.78 + 0.03 * Math.sin(time * 0.15), rad: 0.44, c: [r1, g1, b1], a: inten * 0.42 },
      { cx: 0.92 + 0.03 * Math.sin(time * 0.12), cy: 0.28 + 0.04 * Math.cos(time * 0.17), rad: 0.48, c: [0, 185, 118], a: inten * 0.52 },
      { cx: 0.94 + 0.02 * Math.cos(time * 0.15), cy: 0.82 + 0.03 * Math.sin(time * 0.14), rad: 0.42, c: [r1, g1, b1], a: inten * 0.36 },
      { cx: 0.82 + 0.04 * Math.sin(time * 0.11 + 1.5), cy: 0.08 + 0.02 * Math.cos(time * 0.13), rad: 0.36, c: [r2, g2, b2], a: inten * 0.22 },
      { cx: 0.12 + 0.03 * Math.cos(time * 0.10 + 0.8), cy: 0.16 + 0.03 * Math.sin(time * 0.12), rad: 0.34, c: [0, 150, 105], a: inten * 0.24 },
      { cx: 0.48 + 0.06 * Math.sin(time * 0.10), cy: 0.98, rad: 0.52, c: [0, 160, 112], a: inten * 0.28 },
    ];
    for (const bl of blobs) {
      const x = bl.cx * width, y = bl.cy * height;
      const rad = Math.max(width, height) * bl.rad;
      const gr = ctx.createRadialGradient(x, y, 0, x, y, rad);
      gr.addColorStop(0, `rgba(${bl.c[0]},${bl.c[1]},${bl.c[2]},${bl.a.toFixed(3)})`);
      gr.addColorStop(0.42, `rgba(${bl.c[0]},${bl.c[1]},${bl.c[2]},${(bl.a * 0.34).toFixed(3)})`);
      gr.addColorStop(1, `rgba(${bl.c[0]},${bl.c[1]},${bl.c[2]},0)`);
      ctx.fillStyle = gr;
      ctx.fillRect(0, 0, width, height);
    }

    // Soft blurred cosmic aurora wisps curling across left & right diagonals
    ctx.filter = 'blur(26px)';
    for (let i = 0; i < 3; i++) {
      const ph = time * (0.11 + i * 0.04) + i * 2.0;
      ctx.beginPath();
      if (i === 0) {
        ctx.moveTo(-width * 0.05, height * 0.65);
        ctx.bezierCurveTo(
          width * 0.18, height * 0.28 + Math.sin(ph) * 26,
          width * 0.38, height * 0.10 + Math.cos(ph * 0.9) * 22,
          width * 0.62, -height * 0.05
        );
        ctx.lineTo(width * 0.42, height * 0.12);
        ctx.bezierCurveTo(
          width * 0.25, height * 0.42,
          width * 0.16, height * 0.66,
          -width * 0.05, height * 0.92
        );
      } else if (i === 1) {
        ctx.moveTo(width * 0.56, height * 1.05);
        ctx.bezierCurveTo(
          width * 0.72, height * 0.66 + Math.cos(ph) * 24,
          width * 0.86, height * 0.42 + Math.sin(ph * 0.8) * 28,
          width * 1.06, height * 0.16
        );
        ctx.lineTo(width * 1.06, height * 0.46);
        ctx.bezierCurveTo(
          width * 0.88, height * 0.68,
          width * 0.76, height * 0.88,
          width * 0.68, height * 1.05
        );
      } else {
        ctx.moveTo(width * 0.32, height * 1.04);
        ctx.bezierCurveTo(
          width * 0.44, height * 0.86 + Math.sin(ph) * 18,
          width * 0.58, height * 0.82 + Math.cos(ph) * 18,
          width * 0.78, height * 1.04
        );
      }
      ctx.closePath();
      const wg = ctx.createLinearGradient(0, 0, width, height);
      wg.addColorStop(0, `rgba(${r1},${g1},${b1},${(inten * 0.20).toFixed(3)})`);
      wg.addColorStop(0.65, `rgba(${r2},${g2},${b2},${(inten * 0.14).toFixed(3)})`);
      wg.addColorStop(1, `rgba(${r3},${g3},${b3},${(inten * 0.05).toFixed(3)})`);
      ctx.fillStyle = wg;
      ctx.fill();
    }
    ctx.filter = 'none';

    // Keep center subtly deep so clock & search capsule pop effortlessly
    const vig = ctx.createRadialGradient(width * 0.5, height * 0.44, 0, width * 0.5, height * 0.44, Math.max(width, height) * 0.52);
    vig.addColorStop(0, 'rgba(0, 8, 7, 0.34)');
    vig.addColorStop(1, 'rgba(0, 8, 7, 0)');
    ctx.globalCompositeOperation = 'source-over';
    ctx.fillStyle = vig;
    ctx.fillRect(0, 0, width, height);

    ctx.restore();
  }

  function frame(now) {
    const dt = Math.min(0.05, Math.max(0, (now - lastT) / 1000));
    lastT = now;
    time += dt;

    const s = getSettings();
    if (stars.length !== (s.stars_count || 0)) seedStars(s.stars_count || 0);
    if (flakes.length !== (s.snow_count || 0)) seedFlakes(s.snow_count || 0);
    seedExtras(s);

    drawBackground(s);
    drawAurora(s);
    drawStars(s);
    drawFlakes(s, dt);
    drawExtras(s, dt);

    requestAnimationFrame(frame);
  }

  resize();
  window.addEventListener('resize', resize);
  const init = getSettings();
  seedStars(init.stars_count || 60);
  seedFlakes(init.snow_count || 40);
  requestAnimationFrame(frame);
  return { resize };
}
"#;

pub fn render_newtab_html(settings: &AppearanceSettings, bookmarks: &[Bookmark]) -> String {
    let settings_json = settings.to_json();
    let default_links: Vec<(&str, &str)> = vec![
        ("Google", "https://www.google.com"),
        ("YouTube", "https://www.youtube.com"),
        ("GitHub", "https://github.com"),
        ("Gmail", "https://mail.google.com"),
        ("Telegram", "https://web.telegram.org"),
    ];

    // Filter out internal rustyx:// URLs and deduplicate by host so New Tab shows only clean site icons
    let mut seen_hosts = std::collections::HashSet::new();
    let mut items: Vec<(String, String)> = Vec::new();
    for b in bookmarks {
        let u = b.url.trim();
        if u.is_empty() || is_internal_url(u) || u.starts_with("about:") || u.starts_with("data:") {
            continue;
        }
        let host = crate::adblock_engine::extract_host(u);
        if host.is_empty() || !seen_hosts.insert(host.clone()) {
            continue;
        }
        let title = if b.title.trim().is_empty() || b.title.starts_with("http") {
            host.strip_prefix("www.").unwrap_or(&host).to_string()
        } else {
            b.title.trim().to_string()
        };
        items.push((title, u.to_string()));
        if items.len() >= 8 {
            break;
        }
    }
    if items.is_empty() {
        for (t, u) in &default_links {
            items.push(((*t).to_string(), (*u).to_string()));
        }
    }

    let links_html = items
        .iter()
        .map(|(t, u)| {
            let icon_inner = site_icon_svg(u, t);
            format!(
                r##"<a class="link-item" href="#" data-url="{url}" title="{title}" aria-label="{title}"><span class="link-icon">{icon}</span></a>"##,
                url = html_escape(u),
                title = html_escape(t),
                icon = icon_inner
            )
        })
        .collect::<Vec<_>>()
        .join("");

    format!(
        r##"<!doctype html>
<html lang="ru">
<head>
<meta charset="utf-8">
<title>Новая вкладка</title>
<style>
  :root {{
    --accent: {accent};
    --fg: #eceae3;
    --fg-muted: rgba(236, 234, 227, 0.56);
    --line: rgba(236, 234, 227, 0.14);
    --surface: rgba(18, 18, 16, 0.62);
  }}
  * {{ box-sizing: border-box; margin: 0; padding: 0; }}
  html, body {{
    height: 100%;
    overflow: hidden;
    font-family: "Segoe UI Variable", "Segoe UI", system-ui, sans-serif;
    color: var(--fg);
    background: {bg};
  }}
  #bg {{
    position: fixed;
    inset: 0;
    width: 100%;
    height: 100%;
    display: block;
    z-index: 0;
  }}
  @keyframes fadeRise {{
    from {{ opacity: 0; transform: translateY(12px); }}
    to {{ opacity: 1; transform: translateY(0); }}
  }}
  @keyframes toastIn {{
    from {{ opacity: 0; transform: translateY(10px) scale(0.98); }}
    to {{ opacity: 1; transform: translateY(0) scale(1); }}
  }}
  .stage {{
    position: relative;
    z-index: 1;
    height: 100%;
    display: flex;
    flex-direction: column;
    justify-content: center;
    align-items: center;
    padding: 32px;
  }}
  .inner {{
    width: 100%;
    max-width: 860px;
    display: flex;
    flex-direction: column;
    align-items: center;
    text-align: center;
  }}
  #clockWrap {{
    animation: fadeRise 420ms cubic-bezier(0.22, 1, 0.36, 1) both;
  }}
  .clock {{
    font-size: clamp(64px, 7.2vw, 108px);
    font-weight: 200;
    letter-spacing: -0.025em;
    line-height: 1;
    color: #F5F5F5;
    font-variant-numeric: tabular-nums;
    margin-bottom: 6px;
  }}
  .date {{
    font-size: clamp(16px, 1.45vw, 22px);
    font-weight: 400;
    color: #E8E8E8;
    margin-bottom: 38px;
  }}
  .search-form {{
    width: min(838px, 90vw);
    height: 58px;
    display: flex;
    align-items: center;
    border-bottom: 1px solid rgba(236, 234, 227, 0.28);
    padding: 0 12px;
    margin-bottom: 36px;
    transition: border-color 180ms ease, box-shadow 200ms ease, filter 180ms ease;
    animation: fadeRise 500ms 60ms cubic-bezier(0.22, 1, 0.36, 1) both;
  }}
  .search-form:focus-within {{
    border-bottom-color: var(--accent);
  }}
  body.aurora-mode .stage {{
    justify-content: flex-start;
    padding-top: min(26vh, 215px);
  }}
  body.aurora-mode .search-form {{
    width: min(838px, 90vw);
    height: 65px;
    padding: 0 10px 0 30px;
    border-radius: 35px;
    border: 1.5px solid transparent;
    background:
      linear-gradient(rgba(0, 20, 17, 0.72), rgba(0, 20, 17, 0.72)) padding-box,
      linear-gradient(100deg, var(--aurora1, #00F5C4), #00BFA5, #243F50, var(--aurora3, #A000FF)) border-box;
    backdrop-filter: blur(12px);
    box-shadow:
      -10px 0 28px rgba(0, 245, 196, 0.20),
      10px 0 28px rgba(160, 0, 255, 0.16),
      0 6px 26px rgba(0, 0, 0, 0.34);
  }}
  body.aurora-mode .search-form:hover {{
    box-shadow:
      -12px 0 34px rgba(0, 245, 196, 0.28),
      12px 0 34px rgba(160, 0, 255, 0.24),
      0 8px 30px rgba(0, 0, 0, 0.38);
  }}
  body.aurora-mode .search-form:focus-within {{
    box-shadow:
      -14px 0 40px rgba(0, 245, 196, 0.36),
      14px 0 40px rgba(160, 0, 255, 0.30),
      0 8px 32px rgba(0, 0, 0, 0.42);
    filter: brightness(1.06);
  }}
  .search-input {{
    flex: 1;
    background: transparent;
    border: none;
    outline: none;
    color: #F2F5F4;
    font-size: 18px;
    font-family: inherit;
    padding: 4px 0;
  }}
  .search-input::placeholder {{
    color: #A0AAA7;
  }}
  .search-go {{
    background: transparent;
    border: none;
    color: #E4ECE9;
    cursor: pointer;
    padding: 10px 20px 10px 14px;
    display: inline-flex;
    align-items: center;
    justify-content: center;
    opacity: 0.85;
    transition: opacity 150ms ease, transform 150ms ease;
  }}
  .search-go:hover {{
    opacity: 1;
    transform: scale(1.06);
  }}
  .links {{
    display: flex;
    flex-wrap: wrap;
    justify-content: center;
    gap: 16px 22px;
    animation: fadeRise 580ms 120ms cubic-bezier(0.22, 1, 0.36, 1) both;
  }}
  .link-item {{
    display: inline-flex;
    align-items: center;
    justify-content: center;
    text-decoration: none;
    color: #E8F0ED;
    transition: transform 180ms ease, filter 180ms ease;
  }}
  .link-icon {{
    width: 48px;
    height: 48px;
    border-radius: 50%;
    display: inline-flex;
    align-items: center;
    justify-content: center;
    background: rgba(0, 22, 18, 0.72);
    border: 1px solid rgba(0, 230, 176, 0.22);
    backdrop-filter: blur(10px);
    font-size: 18px;
    font-weight: 500;
    color: #F2F5F4;
    transition: border-color 180ms ease, box-shadow 180ms ease, background 180ms ease;
  }}
  .link-item:nth-child(even) .link-icon {{
    border-color: rgba(160, 0, 255, 0.26);
  }}
  .link-item:hover {{
    transform: translateY(-3px);
  }}
  .link-item:nth-child(odd):hover .link-icon {{
    border-color: rgba(0, 223, 165, 0.75);
    box-shadow: 0 0 18px rgba(0, 223, 165, 0.35);
    background: rgba(0, 34, 28, 0.85);
  }}
  .link-item:nth-child(even):hover .link-icon {{
    border-color: rgba(160, 0, 255, 0.75);
    box-shadow: 0 0 18px rgba(160, 0, 255, 0.32);
    background: rgba(24, 12, 34, 0.82);
  }}
  .footer-bar {{
    position: fixed;
    left: 24px;
    bottom: 24px;
    z-index: 2;
    display: flex;
    align-items: center;
    gap: 14px;
  }}
  .quiet-btn {{
    background: rgba(0, 18, 16, 0.55);
    color: rgba(232, 240, 237, 0.65);
    border: 1px solid rgba(0, 230, 176, 0.16);
    border-radius: 8px;
    padding: 7px 12px;
    font-size: 12px;
    font-family: inherit;
    cursor: pointer;
    opacity: 0.45;
    transition: opacity 180ms ease, color 150ms ease, border-color 150ms ease;
  }}
  .quiet-btn:hover {{
    opacity: 1;
    color: #F2F5F4;
    border-color: rgba(0, 230, 176, 0.42);
  }}
  .aurora-toast {{
    position: fixed;
    right: 28px;
    bottom: 48px;
    width: min(330px, calc(100vw - 40px));
    height: 57px;
    display: flex;
    align-items: center;
    justify-content: space-between;
    padding: 0 18px 0 20px;
    border-radius: 12px;
    background: rgba(0, 18, 16, 0.88);
    border: 1px solid rgba(0, 230, 176, 0.34);
    backdrop-filter: blur(12px);
    box-shadow:
      0 8px 24px rgba(0, 0, 0, 0.42),
      0 4px 18px rgba(0, 230, 176, 0.22),
      inset 0 -1px 0 rgba(0, 255, 195, 0.58);
    z-index: 5;
    animation: toastIn 240ms 180ms cubic-bezier(0.22, 1, 0.36, 1) both;
    transition: opacity 220ms ease, transform 220ms ease;
  }}
  .aurora-toast.dismissed {{
    opacity: 0;
    transform: translateY(8px);
    pointer-events: none;
  }}
  .aurora-toast-text {{
    font-size: 14.5px;
    color: #E8F0ED;
  }}
  .aurora-toast-close {{
    background: transparent;
    border: none;
    color: #8C9995;
    font-size: 17px;
    line-height: 1;
    cursor: pointer;
    padding: 4px;
    transition: color 150ms ease;
  }}
  .aurora-toast-close:hover {{ color: #F2F5F4; }}
  .hidden {{ display: none !important; }}
</style>
</head>
<body>
<canvas id="bg"></canvas>
<main class="stage">
  <div class="inner">
    <div id="clockWrap">
      <div class="clock" id="clock">00:00</div>
      <div class="date" id="date"></div>
    </div>
    <form class="search-form" id="searchForm">
      <input class="search-input" id="searchInput" type="text" placeholder="Поиск в Google или адрес сайта" autocomplete="off" autofocus>
      <button class="search-go" type="submit" aria-label="Поиск">
        <svg width="22" height="22" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round">
          <circle cx="11" cy="11" r="7"></circle>
          <line x1="20" y1="20" x2="16.2" y2="16.2"></line>
        </svg>
      </button>
    </form>
    <nav class="links" id="linksWrap">{links_html}</nav>
  </div>
</main>
<div class="footer-bar">
  <button class="quiet-btn" id="openSettings">Настройки</button>
</div>
<script>
{bg_js}
let SETTINGS = {settings_json};

function applyVisibility() {{
  document.documentElement.style.setProperty('--accent', SETTINGS.accent_color || '#c8a26d');
  document.documentElement.style.setProperty('--aurora1', SETTINGS.aurora_color2 || '#00F5C4');
  document.documentElement.style.setProperty('--aurora3', SETTINGS.aurora_color3 || '#A000FF');
  document.body.classList.toggle('aurora-mode', !!SETTINGS.aurora_enabled);
  document.getElementById('clockWrap').classList.toggle('hidden', !SETTINGS.newtab_clock);
  document.getElementById('searchForm').classList.toggle('hidden', !SETTINGS.newtab_search);
  document.getElementById('linksWrap').classList.toggle('hidden', !SETTINGS.newtab_links);
}}

function updateClock() {{
  const now = new Date();
  const hh = String(now.getHours()).padStart(2, '0');
  const mm = String(now.getMinutes()).padStart(2, '0');
  document.getElementById('clock').textContent = hh + ':' + mm;
  try {{
    const wd = now.toLocaleDateString('ru-RU', {{ weekday: 'long' }});
    const dm = now.toLocaleDateString('ru-RU', {{ day: 'numeric', month: 'long' }});
    const cap = (s) => s ? s.charAt(0).toUpperCase() + s.slice(1) : '';
    const dmParts = dm.split(' ');
    if (dmParts.length === 2) dmParts[1] = cap(dmParts[1]);
    document.getElementById('date').textContent = cap(wd) + ', ' + dmParts.join(' ');
  }} catch (_) {{}}
}}

function post(payload) {{
  if (window.chrome && window.chrome.webview) {{
    window.chrome.webview.postMessage(JSON.stringify(payload));
  }}
}}

window.__rustyxUpdateAppearance = function(next) {{
  SETTINGS = next;
  applyVisibility();
}};

applyVisibility();
updateClock();
setInterval(updateClock, 15000);
createAtmosphereCanvas(document.getElementById('bg'), () => SETTINGS);

document.getElementById('searchForm').addEventListener('submit', (e) => {{
  e.preventDefault();
  const val = document.getElementById('searchInput').value.trim();
  if (!val) return;
  post({{ type: 'navigate', url: val }});
}});

document.querySelectorAll('.link-item').forEach((el) => {{
  el.addEventListener('click', (e) => {{
    e.preventDefault();
    post({{ type: 'navigate', url: el.dataset.url }});
  }});
}});

document.getElementById('openSettings').addEventListener('click', () => {{
  post({{ type: 'open_settings' }});
}});
</script>
</body>
</html>"##,
        accent = html_escape(&settings.accent_color),
        bg = html_escape(&settings.grad_color1),
        links_html = links_html,
        bg_js = BACKGROUND_JS,
        settings_json = settings_json,
    )
}

/// Clean, open-layout Settings page inspired by anti-AI-slop principles:
/// - Asymmetric 2-column layout (quiet nav rail + spacious content column)
/// - NO box-in-box nested borders, NO purple/indigo glow, NO glassmorphism clutter
/// - Hairline horizontal rules & clear typographic hierarchy
/// - Live preview canvas at the top + real-time sync to native chrome and SQLite
pub fn render_settings_html(data: &SettingsPageData<'_>) -> String {
    let settings = data.settings;
    let settings_json = settings.to_json();
    let spaces_json = serde_json::to_string(
        &data
            .profiles
            .iter()
            .map(|p| {
                serde_json::json!({
                    "id": p.id,
                    "name": p.name,
                    "color": p.color,
                    "is_default": p.is_default,
                    "active": p.id == data.active_profile_id
                })
            })
            .collect::<Vec<_>>(),
    )
    .unwrap_or_else(|_| "[]".to_string());
    let notif_json = serde_json::to_string(
        &data
            .notif_perms
            .iter()
            .map(|(d, a)| serde_json::json!({"domain": d, "allowed": a}))
            .collect::<Vec<_>>(),
    )
    .unwrap_or_else(|_| "[]".to_string());
    let dark_ex_json = serde_json::to_string(data.dark_exceptions).unwrap_or_else(|_| "[]".to_string());
    format!(
        r##"<!doctype html>
<html lang="ru">
<head>
<meta charset="utf-8">
<title>Настройки Rustyx</title>
<style>
  :root {{
    --bg: #141413;
    --rail: #111110;
    --surface: #1d1c1a;
    --fg: #eceae3;
    --muted: rgba(236, 234, 227, 0.56);
    --line: rgba(236, 234, 227, 0.09);
    --accent: {accent};
  }}
  * {{ box-sizing: border-box; margin: 0; padding: 0; }}
  html, body {{
    min-height: 100%;
    background: var(--bg);
    color: var(--fg);
    font-family: "Segoe UI Variable", "Segoe UI", system-ui, sans-serif;
    font-size: 14px;
    line-height: 1.5;
  }}
  .layout {{
    display: grid;
    grid-template-columns: 210px 1fr;
    min-height: 100vh;
  }}
  /* Quiet left navigation rail */
  .rail {{
    background: var(--rail);
    border-right: 1px solid var(--line);
    padding: 28px 20px;
    display: flex;
    flex-direction: column;
    position: sticky;
    top: 0;
    height: 100vh;
  }}
  .brand {{
    font-size: 18px;
    font-weight: 600;
    letter-spacing: -0.02em;
    margin-bottom: 4px;
  }}
  .brand-sub {{
    font-size: 12px;
    color: var(--muted);
    margin-bottom: 28px;
  }}
  .nav-list {{
    display: flex;
    flex-direction: column;
    gap: 4px;
  }}
  .nav-link {{
    color: var(--muted);
    text-decoration: none;
    padding: 8px 10px;
    border-radius: 5px;
    font-size: 13px;
    transition: color 120ms ease, background 120ms ease;
  }}
  .nav-link:hover, .nav-link.active {{
    color: var(--fg);
    background: rgba(236, 234, 227, 0.06);
  }}
  .rail-foot {{
    margin-top: auto;
    padding-top: 16px;
    border-top: 1px solid var(--line);
    display: flex;
    flex-direction: column;
    gap: 8px;
  }}
  .btn-flat {{
    background: transparent;
    border: 1px solid var(--line);
    color: var(--fg);
    padding: 8px 12px;
    border-radius: 5px;
    font-size: 12px;
    font-family: inherit;
    cursor: pointer;
    text-align: left;
    transition: border-color 120ms ease, background 120ms ease;
  }}
  .btn-flat:hover {{
    border-color: rgba(236, 234, 227, 0.28);
    background: rgba(236, 234, 227, 0.04);
  }}
  .btn-primary {{
    background: var(--accent);
    color: #141413;
    border: none;
    font-weight: 600;
    padding: 8px 14px;
    border-radius: 5px;
    font-size: 12px;
    font-family: inherit;
    cursor: pointer;
  }}
  .btn-primary:hover {{ filter: brightness(1.06); }}

  /* Spacious open content column (NO box-in-box borders) */
  .content {{
    padding: 36px 52px 72px;
    max-width: 780px;
  }}
  .page-head {{
    display: flex;
    justify-content: space-between;
    align-items: baseline;
    gap: 16px;
    margin-bottom: 22px;
  }}
  h1 {{
    font-size: 28px;
    font-weight: 600;
    letter-spacing: -0.025em;
  }}
  .saved-flag {{
    font-size: 12px;
    color: var(--muted);
    transition: opacity 200ms ease;
  }}
  /* Live preview strip */
  .preview-wrap {{
    position: relative;
    height: 158px;
    border-radius: 8px;
    overflow: hidden;
    margin-bottom: 36px;
  }}
  #previewCanvas {{
    width: 100%;
    height: 100%;
    display: block;
  }}
  .preview-caption {{
    position: absolute;
    left: 20px;
    bottom: 16px;
    pointer-events: none;
  }}
  .preview-time {{
    font-size: 32px;
    font-weight: 300;
    line-height: 1;
    letter-spacing: -0.03em;
    color: #eceae3;
    font-variant-numeric: tabular-nums;
  }}
  .preview-label {{
    font-size: 12px;
    color: rgba(236, 234, 227, 0.65);
    margin-top: 4px;
  }}

  /* Sections separated strictly by whitespace and hairline dividers */
  section {{
    margin-bottom: 38px;
  }}
  h2 {{
    font-size: 15px;
    font-weight: 600;
    margin-bottom: 4px;
  }}
  .sec-desc {{
    font-size: 13px;
    color: var(--muted);
    margin-bottom: 14px;
  }}
  .presets {{
    display: flex;
    flex-wrap: wrap;
    gap: 10px;
    padding-bottom: 12px;
    border-bottom: 1px solid var(--line);
  }}
  .preset-btn {{
    display: inline-flex;
    align-items: center;
    gap: 9px;
    padding: 8px 13px;
    border-radius: 6px;
    border: 1px solid var(--line);
    background: var(--surface);
    color: var(--fg);
    font-size: 13px;
    font-family: inherit;
    cursor: pointer;
    transition: border-color 120ms ease;
  }}
  .preset-btn.active {{
    border-color: var(--accent);
  }}
  .preset-swatch {{
    width: 18px;
    height: 18px;
    border-radius: 50%;
    flex-shrink: 0;
  }}

  .row {{
    display: flex;
    justify-content: space-between;
    align-items: center;
    gap: 24px;
    padding: 13px 0;
    border-bottom: 1px solid var(--line);
  }}
  .row-meta {{
    flex: 1;
    min-width: 0;
  }}
  .row-title {{
    font-size: 14px;
    font-weight: 500;
  }}
  .row-hint {{
    font-size: 12px;
    color: var(--muted);
  }}
  .ctrl {{
    display: flex;
    align-items: center;
    gap: 10px;
    flex-shrink: 0;
  }}
  .val {{
    font-size: 12px;
    color: var(--muted);
    min-width: 38px;
    text-align: right;
    font-variant-numeric: tabular-nums;
  }}

  /* Minimalist toggle switch */
  .switch {{
    position: relative;
    width: 38px;
    height: 21px;
    display: inline-block;
    cursor: pointer;
  }}
  .switch input {{ opacity: 0; width: 0; height: 0; }}
  .track {{
    position: absolute;
    inset: 0;
    background: #2c2b28;
    border-radius: 999px;
    transition: background 140ms ease;
  }}
  .track::after {{
    content: "";
    position: absolute;
    left: 3px;
    top: 3px;
    width: 15px;
    height: 15px;
    background: #b7b5ad;
    border-radius: 50%;
    transition: transform 140ms ease, background 140ms ease;
  }}
  .switch input:checked + .track {{
    background: var(--accent);
  }}
  .switch input:checked + .track::after {{
    transform: translateX(17px);
    background: #141413;
  }}

  /* Clean native-feeling sliders and color inputs */
  input[type="range"] {{
    -webkit-appearance: none;
    width: 148px;
    height: 3px;
    background: #2f2e2b;
    border-radius: 2px;
    outline: none;
  }}
  input[type="range"]::-webkit-slider-thumb {{
    -webkit-appearance: none;
    width: 14px;
    height: 14px;
    border-radius: 50%;
    background: var(--fg);
    cursor: pointer;
  }}
  input[type="color"] {{
    width: 34px;
    height: 24px;
    padding: 0;
    border: 1px solid var(--line);
    border-radius: 4px;
    background: transparent;
    cursor: pointer;
  }}
  .angle-pills {{
    display: flex;
    gap: 4px;
  }}
  .angle-btn {{
    width: 26px;
    height: 24px;
    border: 1px solid var(--line);
    border-radius: 4px;
    background: transparent;
    color: var(--muted);
    cursor: pointer;
    font-size: 12px;
  }}
  .angle-btn:hover, .angle-btn.active {{
    color: var(--fg);
    border-color: var(--accent);
  }}
  .meta-line {{
    font-size: 13px;
    color: var(--muted);
    padding: 10px 0;
    border-bottom: 1px solid var(--line);
    display: flex;
    justify-content: space-between;
  }}
  .meta-val {{ color: var(--fg); font-variant-numeric: tabular-nums; }}
</style>
</head>
<body>
<div class="layout">
  <aside class="rail">
    <div class="brand" style="margin-bottom:24px;">Rustyx</div>
    <nav class="nav-list" id="settingsTabs">
      <a class="nav-link active" href="#" data-tab="adblock">AdBlock</a>
      <a class="nav-link" href="#" data-tab="privacy">Cookies и уведомления</a>
      <a class="nav-link" href="#" data-tab="account">Аккаунт и синхронизация</a>
      <a class="nav-link" href="#" data-tab="tabs">Вкладки и запуск</a>
      <a class="nav-link" href="#" data-tab="shortcuts">Горячие клавиши</a>
      <a class="nav-link" href="#" data-tab="newtab">Новая вкладка</a>
      <a class="nav-link" href="#" data-tab="panel">Панель и градиент</a>
      <a class="nav-link" href="#" data-tab="spaces">Пространства</a>
      <a class="nav-link" href="#" data-tab="web">Сайты и закладки</a>
      <a class="nav-link" href="#" data-tab="themes">Темы и фон</a>
      <a class="nav-link" href="#" data-tab="toast">Уведомления (Toast)</a>
      <a class="nav-link" href="#" data-tab="effects">Эффекты фона</a>
    </nav>
    <div class="rail-foot">
      <button class="btn-primary" id="openNewTab">Открыть новую вкладку</button>
      <button class="btn-flat" id="resetBtn">Сбросить настройки</button>
    </div>
  </aside>

  <main class="content">
    <div class="page-head">
      <h1>Настройки интерфейса</h1>
      <span class="saved-flag" id="savedFlag">Изменения применяются сразу</span>
    </div>
    <div style="margin-bottom:20px;">
      <input type="text" id="settingsSearch" placeholder="Поиск по настройкам (например: снег, cookies, панель, тёмный)..." style="width:100%;background:var(--surface);border:1px solid var(--line);color:var(--fg);padding:9px 14px;border-radius:6px;font-size:13px;outline:none;">
    </div>

    <div class="preview-wrap">
      <canvas id="previewCanvas"></canvas>
      <div class="preview-caption">
        <div class="preview-time" id="previewTime">12:00</div>
        <div class="preview-label">Живое превью фона и верхней панели</div>
      </div>
    </div>

    <section id="presets" data-tab="themes">
      <h2>Готовые темы</h2>
      <p class="sec-desc">Спокойные тёмные палитры без кислотного свечения. Любую можно донастроить ниже.</p>
      <div class="presets" id="presetsWrap"></div>
    </section>

    <section id="gradient" data-tab="panel">
      <h2>Панель и градиент</h2>
      <p class="sec-desc">Расположение панели вкладок, плавный градиент и цвета оболочки.</p>
      <div class="row">
        <div class="row-meta">
          <div class="row-title">Расположение панели</div>
          <div class="row-hint">Сверху, снизу или вертикальная боковая панель</div>
        </div>
        <div class="ctrl">
          <div class="angle-pills">
            <button class="angle-btn pos-btn" data-pos="top" style="width:auto;padding:0 9px;">Сверху</button>
            <button class="angle-btn pos-btn" data-pos="bottom" style="width:auto;padding:0 9px;">Снизу</button>
            <button class="angle-btn pos-btn" data-pos="left" style="width:auto;padding:0 9px;">Слева</button>
            <button class="angle-btn pos-btn" data-pos="right" style="width:auto;padding:0 9px;">Справа</button>
          </div>
        </div>
      </div>
      <div class="row">
        <div class="row-meta">
          <div class="row-title">Вид вкладок</div>
          <div class="row-hint">Показывать только иконки, только надписи или и то и другое</div>
        </div>
        <div class="ctrl">
          <div class="angle-pills">
            <button class="angle-btn tabmode-btn" data-mode="both" style="width:auto;padding:0 9px;">Иконка + текст</button>
            <button class="angle-btn tabmode-btn" data-mode="icon" style="width:auto;padding:0 9px;">Иконки</button>
            <button class="angle-btn tabmode-btn" data-mode="text" style="width:auto;padding:0 9px;">Надписи</button>
          </div>
        </div>
      </div>
      <div class="row">
        <div class="row-meta">
          <div class="row-title">Вид панели закладок</div>
          <div class="row-hint">Отображение закладок под адресной строкой</div>
        </div>
        <div class="ctrl">
          <div class="angle-pills">
            <button class="angle-btn bmmode-btn" data-mode="both" style="width:auto;padding:0 9px;">Иконка + текст</button>
            <button class="angle-btn bmmode-btn" data-mode="icon" style="width:auto;padding:0 9px;">Иконки</button>
            <button class="angle-btn bmmode-btn" data-mode="text" style="width:auto;padding:0 9px;">Надписи</button>
          </div>
        </div>
      </div>
      <div class="row">
        <div class="row-meta">
          <div class="row-title">Включить градиент</div>
          <div class="row-hint">Если выключить, используется один сплошной цвет (Цвет 1)</div>
        </div>
        <label class="switch"><input type="checkbox" id="gradient_enabled"><span class="track"></span></label>
      </div>
      <div class="row">
        <div class="row-meta">
          <div class="row-title">Показывать на панели вкладок</div>
          <div class="row-hint">Градиент, звёзды и снег рисуются и на самой оболочке Rustyx</div>
        </div>
        <label class="switch"><input type="checkbox" id="apply_to_chrome"><span class="track"></span></label>
      </div>
      <div class="row">
        <div class="row-meta">
          <div class="row-title">Цвета градиента</div>
          <div class="row-hint">Начальный, конечный и акцентный цвет интерфейса</div>
        </div>
        <div class="ctrl">
          <input type="color" id="grad_color1" title="Цвет 1">
          <input type="color" id="grad_color2" title="Цвет 2">
          <input type="color" id="accent_color" title="Акцент">
        </div>
      </div>
      <div class="row">
        <div class="row-meta">
          <div class="row-title">Угол наклона</div>
          <div class="row-hint">Направление перехода между цветами</div>
        </div>
        <div class="ctrl">
          <div class="angle-pills">
            <button class="angle-btn" data-angle="90" title="Слева направо">→</button>
            <button class="angle-btn" data-angle="135" title="По диагонали">↘</button>
            <button class="angle-btn" data-angle="180" title="Сверху вниз">↓</button>
            <button class="angle-btn" data-angle="45" title="Вверх вправо">↗</button>
          </div>
          <input type="range" id="grad_angle" min="0" max="359" step="1">
          <span class="val" id="grad_angle_val"></span>
        </div>
      </div>
    </section>

    <section id="stars" data-tab="effects">
      <h2>Маленькие звёздочки</h2>
      <p class="sec-desc">Тонкая россыпь точек на фоне с опциональным мягким мерцанием.</p>
      <div class="row">
        <div class="row-meta">
          <div class="row-title">Включить звёздочки</div>
          <div class="row-hint">Когда выключено, анимация полностью останавливается (0% CPU)</div>
        </div>
        <label class="switch"><input type="checkbox" id="stars_enabled"><span class="track"></span></label>
      </div>
      <div class="row">
        <div class="row-meta">
          <div class="row-title">Мерцание</div>
          <div class="row-hint">Неторопливое изменение яркости отдельных точек</div>
        </div>
        <label class="switch"><input type="checkbox" id="stars_twinkle"><span class="track"></span></label>
      </div>
      <div class="row">
        <div class="row-meta">
          <div class="row-title">Количество</div>
        </div>
        <div class="ctrl">
          <input type="range" id="stars_count" min="10" max="220" step="5">
          <span class="val" id="stars_count_val"></span>
        </div>
      </div>
      <div class="row">
        <div class="row-meta">
          <div class="row-title">Размер</div>
        </div>
        <div class="ctrl">
          <input type="range" id="stars_size" min="0.7" max="3.0" step="0.1">
          <span class="val" id="stars_size_val"></span>
        </div>
      </div>
      <div class="row">
        <div class="row-meta">
          <div class="row-title">Прозрачность и цвет</div>
        </div>
        <div class="ctrl">
          <input type="range" id="stars_opacity" min="0.1" max="1.0" step="0.05">
          <span class="val" id="stars_opacity_val"></span>
          <input type="color" id="stars_color">
        </div>
      </div>
    </section>

    <section id="snow" data-tab="effects">
      <h2>Маленькие снежинки</h2>
      <p class="sec-desc">Лёгкий падающий снег с регулируемой скоростью и боковым дрейфом.</p>
      <div class="row">
        <div class="row-meta">
          <div class="row-title">Включить снежинки</div>
          <div class="row-hint">Работает на новой вкладке и на верхней панели браузера</div>
        </div>
        <label class="switch"><input type="checkbox" id="snow_enabled"><span class="track"></span></label>
      </div>
      <div class="row">
        <div class="row-meta"><div class="row-title">Количество</div></div>
        <div class="ctrl">
          <input type="range" id="snow_count" min="10" max="180" step="4">
          <span class="val" id="snow_count_val"></span>
        </div>
      </div>
      <div class="row">
        <div class="row-meta"><div class="row-title">Размер</div></div>
        <div class="ctrl">
          <input type="range" id="snow_size" min="1.0" max="4.0" step="0.1">
          <span class="val" id="snow_size_val"></span>
        </div>
      </div>
      <div class="row">
        <div class="row-meta"><div class="row-title">Скорость падения</div></div>
        <div class="ctrl">
          <input type="range" id="snow_speed" min="0.15" max="2.5" step="0.05">
          <span class="val" id="snow_speed_val"></span>
        </div>
      </div>
      <div class="row">
        <div class="row-meta"><div class="row-title">Боковой ветер</div></div>
        <div class="ctrl">
          <input type="range" id="snow_drift" min="0.0" max="1.6" step="0.05">
          <span class="val" id="snow_drift_val"></span>
        </div>
      </div>
      <div class="row">
        <div class="row-meta"><div class="row-title">Прозрачность и цвет</div></div>
        <div class="ctrl">
          <input type="range" id="snow_opacity" min="0.1" max="1.0" step="0.05">
          <span class="val" id="snow_opacity_val"></span>
          <input type="color" id="snow_color">
        </div>
      </div>
    </section>

    <section id="newtab" data-tab="newtab">
      <h2>Новая вкладка</h2>
      <p class="sec-desc">Оставьте только то, чем реально пользуетесь при открытии вкладки.</p>
      <div class="row">
        <div class="row-meta"><div class="row-title">Часы и дата</div></div>
        <label class="switch"><input type="checkbox" id="newtab_clock"><span class="track"></span></label>
      </div>
      <div class="row">
        <div class="row-meta"><div class="row-title">Строка поиска</div></div>
        <label class="switch"><input type="checkbox" id="newtab_search"><span class="track"></span></label>
      </div>
      <div class="row">
        <div class="row-meta"><div class="row-title">Быстрые ссылки и закладки</div></div>
        <label class="switch"><input type="checkbox" id="newtab_links"><span class="track"></span></label>
      </div>
    </section>

    <section id="effects_more" data-tab="effects">
      <h2>Дополнительные эффекты фона</h2>
      <p class="sec-desc">Лёгкие атмосферные эффекты с настройкой частоты, размера, скорости, прозрачности и цвета. Когда выключены — 0% нагрузки на процессор.</p>

      <div class="row">
        <div class="row-meta"><div class="row-title">Аврора (северное сияние)</div><div class="row-hint">Мягкие переливающиеся волны на фоне, как в теме «Аврора»</div></div>
        <div class="ctrl">
          <input type="color" id="aurora_color1" title="Основной цвет">
          <input type="color" id="aurora_color2" title="Второй цвет">
          <input type="color" id="aurora_color3" title="Акцентный отлив">
          <label class="switch"><input type="checkbox" id="aurora_enabled"><span class="track"></span></label>
        </div>
      </div>
      <div class="row"><div class="row-meta"><div class="row-hint">Интенсивность сияния</div></div><div class="ctrl">
        <input type="range" id="aurora_intensity" min="0.1" max="1.0" step="0.05" style="width:140px" title="Интенсивность">
        <span class="val" id="aurora_intensity_val"></span>
      </div></div>

      <div class="row">
        <div class="row-meta"><div class="row-title">Мелкий дождь</div><div class="row-hint">Тонкие косые капли на фоне</div></div>
        <div class="ctrl">
          <input type="color" id="rain_color">
          <label class="switch"><input type="checkbox" id="rain_enabled"><span class="track"></span></label>
        </div>
      </div>
      <div class="row"><div class="row-meta"><div class="row-hint">Частота / размер / скорость / прозрачность</div></div><div class="ctrl">
        <input type="range" id="rain_count" min="10" max="180" step="5" style="width:82px" title="Частота">
        <input type="range" id="rain_size" min="0.4" max="3.0" step="0.1" style="width:82px" title="Размер">
        <input type="range" id="rain_speed" min="0.2" max="3.0" step="0.1" style="width:82px" title="Скорость">
        <input type="range" id="rain_opacity" min="0.1" max="1.0" step="0.05" style="width:82px" title="Прозрачность">
      </div></div>

      <div class="row">
        <div class="row-meta"><div class="row-title">Светлячки</div><div class="row-hint">Медленно плывущие мягкие огоньки</div></div>
        <div class="ctrl">
          <input type="color" id="fireflies_color">
          <label class="switch"><input type="checkbox" id="fireflies_enabled"><span class="track"></span></label>
        </div>
      </div>
      <div class="row"><div class="row-meta"><div class="row-hint">Частота / размер / скорость / прозрачность</div></div><div class="ctrl">
        <input type="range" id="fireflies_count" min="6" max="100" step="2" style="width:82px" title="Частота">
        <input type="range" id="fireflies_size" min="0.8" max="4.0" step="0.1" style="width:82px" title="Размер">
        <input type="range" id="fireflies_speed" min="0.2" max="3.0" step="0.1" style="width:82px" title="Скорость">
        <input type="range" id="fireflies_opacity" min="0.1" max="1.0" step="0.05" style="width:82px" title="Прозрачность">
      </div></div>

      <div class="row">
        <div class="row-meta"><div class="row-title">Тёплые угольки</div><div class="row-hint">Поднимающиеся вверх частицы</div></div>
        <div class="ctrl">
          <input type="color" id="embers_color">
          <label class="switch"><input type="checkbox" id="embers_enabled"><span class="track"></span></label>
        </div>
      </div>
      <div class="row"><div class="row-meta"><div class="row-hint">Частота / размер / скорость / прозрачность</div></div><div class="ctrl">
        <input type="range" id="embers_count" min="8" max="120" step="4" style="width:82px" title="Частота">
        <input type="range" id="embers_size" min="0.6" max="4.0" step="0.1" style="width:82px" title="Размер">
        <input type="range" id="embers_speed" min="0.2" max="3.0" step="0.1" style="width:82px" title="Скорость">
        <input type="range" id="embers_opacity" min="0.1" max="1.0" step="0.05" style="width:82px" title="Прозрачность">
      </div></div>

      <div class="row">
        <div class="row-meta"><div class="row-title">Падающие лепестки</div><div class="row-hint">Плавное кружение лепестков</div></div>
        <div class="ctrl">
          <input type="color" id="petals_color">
          <label class="switch"><input type="checkbox" id="petals_enabled"><span class="track"></span></label>
        </div>
      </div>
      <div class="row"><div class="row-meta"><div class="row-hint">Частота / размер / скорость / прозрачность</div></div><div class="ctrl">
        <input type="range" id="petals_count" min="6" max="90" step="2" style="width:82px" title="Частота">
        <input type="range" id="petals_size" min="0.8" max="4.5" step="0.1" style="width:82px" title="Размер">
        <input type="range" id="petals_speed" min="0.2" max="3.0" step="0.1" style="width:82px" title="Скорость">
        <input type="range" id="petals_opacity" min="0.1" max="1.0" step="0.05" style="width:82px" title="Прозрачность">
      </div></div>

      <div class="row">
        <div class="row-meta"><div class="row-title">Искры</div><div class="row-hint">Быстрые мерцающие искры вверх</div></div>
        <div class="ctrl">
          <input type="color" id="sparks_color">
          <label class="switch"><input type="checkbox" id="sparks_enabled"><span class="track"></span></label>
        </div>
      </div>
      <div class="row"><div class="row-meta"><div class="row-hint">Частота / размер / скорость / прозрачность</div></div><div class="ctrl">
        <input type="range" id="sparks_count" min="8" max="120" step="4" style="width:82px" title="Частота">
        <input type="range" id="sparks_size" min="0.6" max="4.0" step="0.1" style="width:82px" title="Размер">
        <input type="range" id="sparks_speed" min="0.2" max="3.0" step="0.1" style="width:82px" title="Скорость">
        <input type="range" id="sparks_opacity" min="0.1" max="1.0" step="0.05" style="width:82px" title="Прозрачность">
      </div></div>
    </section>

    <section id="account" data-tab="account">
      <h2>Аккаунт Google и синхронизация</h2>
      <p class="sec-desc">Вход в аккаунт Google и перенос закладок на панель под строкой поиска.</p>
      <div class="row">
        <div class="row-meta">
          <div class="row-title" id="googleAuthTitle">Вход в аккаунт Google</div>
          <div class="row-hint" id="googleAuthHint">Откроет accounts.google.com в новой вкладке (аккаунт сохраняется в текущем пространстве)</div>
        </div>
        <div class="ctrl">
          <button class="btn-flat" id="googleSignOutBtn" style="display:none;">Выйти</button>
          <button class="btn-primary" id="googleSignInBtn">Войти в Google</button>
        </div>
      </div>
      <div class="row">
        <div class="row-meta">
          <div class="row-title">Принять синхронизацию закладок</div>
          <div class="row-hint">Автоматически переносит закладки из Google Chrome на панель под верхней строкой поиска</div>
        </div>
        <label class="switch"><input type="checkbox" id="google_sync_accepted"><span class="track"></span></label>
      </div>
    </section>

    <section id="shortcuts" data-tab="shortcuts">
      <h2>Горячие клавиши</h2>
      <p class="sec-desc">Основные комбинации, как в Chrome. Нажмите на кнопку, чтобы задать свою комбинацию.</p>
      <div id="shortcutsList"></div>
    </section>

    <section id="spaces" data-tab="spaces">
      <h2>Пространства (Account Spaces)</h2>
      <p class="sec-desc">Независимые профили с отдельными cookies, историей и аккаунтами Google (изоляция WebView2).</p>
      <div id="spacesList"></div>
      <div class="row">
        <div class="row-meta">
          <div class="row-title">Создать пространство</div>
          <div class="row-hint">Быстрые пресеты: Personal, Work, Gaming, School или своё имя</div>
        </div>
        <div class="ctrl">
          <button class="btn-flat" onclick="createSpace('Work','#7da6c9')">+ Work</button>
          <button class="btn-flat" onclick="createSpace('Gaming','#c97d7d')">+ Gaming</button>
          <button class="btn-flat" onclick="createSpace('School','#8ab88e')">+ School</button>
        </div>
      </div>
    </section>

    <section id="performance" data-tab="tabs">
      <h2>Умное усыпление и запуск</h2>
      <p class="sec-desc">Вкладки с аудио, видео или загрузками не усыпляются автоматически.</p>
      <div class="meta-line"><span>Время запуска браузера</span><span class="meta-val">{startup_ms} мс</span></div>
      <div class="row">
        <div class="row-meta"><div class="row-title">Приостанавливать неактивные вкладки (TrySuspend)</div></div>
        <div class="ctrl">
          <input type="range" id="suspend_after_secs" min="30" max="1800" step="30">
          <span class="val" id="suspend_after_secs_val"></span>
        </div>
      </div>
      <div class="row">
        <div class="row-meta"><div class="row-title">Выгружать из ОЗУ (Discard)</div></div>
        <div class="ctrl">
          <input type="range" id="discard_after_secs" min="60" max="3600" step="60">
          <span class="val" id="discard_after_secs_val"></span>
        </div>
      </div>
    </section>

    <section id="web" data-tab="web">
      <h2>Сайты, закладки и стиль Google</h2>
      <p class="sec-desc">Панель закладок, импорт из Google Chrome, тёмный режим сайтов и фирменный стиль поиска.</p>
      <div class="row">
        <div class="row-meta"><div class="row-title">Панель закладок</div><div class="row-hint">Показывать сохранённые закладки под адресной строкой</div></div>
        <label class="switch"><input type="checkbox" id="bookmarks_bar_enabled"><span class="track"></span></label>
      </div>
      <div class="row">
        <div class="row-meta"><div class="row-title">Перенести закладки из Google Chrome</div><div class="row-hint">Импортирует закладки из локального профиля Chrome в текущее пространство</div></div>
        <button class="btn-flat" id="importChromeBtn">Импортировать</button>
      </div>
      <div class="row">
        <div class="row-meta"><div class="row-title">Стиль Rustyx для поиска Google</div><div class="row-hint">Спокойная тёмная палитра выдачи, сохраняя поиск и аккаунт Google</div></div>
        <label class="switch"><input type="checkbox" id="google_rustyx_style"><span class="track"></span></label>
      </div>
      <div class="row">
        <div class="row-meta"><div class="row-title">Глобальный тёмный режим сайтов</div><div class="row-hint">Инвертирует светлые сайты, не ломая изображения и видео</div></div>
        <label class="switch"><input type="checkbox" id="dark_pages_enabled"><span class="track"></span></label>
      </div>
      <div id="darkExceptionsList"></div>
    </section>

    <section id="privacy" data-tab="privacy">
      <h2>Уведомления и Cookie Manager</h2>
      <p class="sec-desc">Управление разрешениями на уведомления и просмотр/удаление cookies.</p>
      <div class="row">
        <div class="row-meta">
          <div class="row-title">Блокировать все уведомления сайтов</div>
          <div class="row-hint">Автоматически отклонять запросы уведомлений (кроме разрешённых)</div>
        </div>
        <label class="switch"><input type="checkbox" id="notif_block_all"><span class="track"></span></label>
      </div>
      <div class="row">
        <div class="row-meta"><div class="row-title">Временная пауза уведомлений (1 час)</div></div>
        <button class="btn-flat" id="pauseNotifBtn">Отключить на 1 ч</button>
      </div>
      <div id="notifPermsList"></div>

      <div class="row" style="margin-top:14px;">
        <div class="row-meta">
          <div class="row-title">Cookie Manager</div>
          <div class="row-hint">Поиск по домену, удаление отдельных cookies или полная очистка</div>
        </div>
        <div class="ctrl">
          <input type="text" id="cookieFilter" placeholder="Домен (напр. google.com)" style="background:var(--surface);border:1px solid var(--line);color:var(--fg);padding:6px 10px;border-radius:5px;font-size:12px;">
          <button class="btn-flat" id="loadCookiesBtn">Показать</button>
          <button class="btn-flat" id="clearAllCookiesBtn">Очистить все</button>
        </div>
      </div>
      <div id="cookiesList" style="max-height:240px;overflow:auto;"></div>
    </section>

    <section id="toast" data-tab="toast">
      <h2>Всплывающие уведомления (Toast)</h2>
      <p class="sec-desc">Минималистичная полупрозрачная плашка с текстом и тонкой неоновой линией снизу. Не перехватывает клики.</p>
      <div class="row">
        <div class="row-meta">
          <div class="row-title">Включить Toast-уведомления</div>
          <div class="row-hint">Показываются поверх страницы без иконок и заголовков</div>
        </div>
        <div class="ctrl">
          <button class="btn-flat" id="testToastBtn">Показать тест</button>
          <label class="switch"><input type="checkbox" id="toast_enabled"><span class="track"></span></label>
        </div>
      </div>
      <div class="row">
        <div class="row-meta">
          <div class="row-title">Расположение</div>
        </div>
        <div class="ctrl">
          <div class="angle-pills">
            <button class="angle-btn toastpos-btn" data-tpos="bottom_right" style="width:auto;padding:0 8px;">Низ-право</button>
            <button class="angle-btn toastpos-btn" data-tpos="bottom_left" style="width:auto;padding:0 8px;">Низ-лево</button>
            <button class="angle-btn toastpos-btn" data-tpos="top_right" style="width:auto;padding:0 8px;">Верх-право</button>
            <button class="angle-btn toastpos-btn" data-tpos="top_left" style="width:auto;padding:0 8px;">Верх-лево</button>
          </div>
        </div>
      </div>
      <div class="row">
        <div class="row-meta">
          <div class="row-title">Фон и прозрачность</div>
          <div class="row-hint">По умолчанию тёмный #080B12</div>
        </div>
        <div class="ctrl">
          <input type="color" id="toast_bg_color">
          <input type="range" id="toast_opacity" min="0.35" max="1.0" step="0.05" style="width:120px;">
          <span class="val" id="toast_opacity_val"></span>
        </div>
      </div>
      <div class="row">
        <div class="row-meta">
          <div class="row-title">Неоновая линия снизу</div>
          <div class="row-hint">Градиент #00E5FF → #00FF85 и мягкое свечение</div>
        </div>
        <div class="ctrl">
          <input type="color" id="toast_neon_color1" title="Левый цвет">
          <input type="color" id="toast_neon_color2" title="Правый цвет">
          <label class="switch"><input type="checkbox" id="toast_neon_enabled"><span class="track"></span></label>
        </div>
      </div>
      <div class="row">
        <div class="row-meta"><div class="row-title">Длительность показа</div></div>
        <div class="ctrl">
          <input type="range" id="toast_duration_ms" min="800" max="8000" step="100" style="width:130px;">
          <span class="val" id="toast_duration_ms_val"></span>
        </div>
      </div>
      <div class="row">
        <div class="row-meta"><div class="row-title">Появление / исчезновение</div></div>
        <div class="ctrl">
          <input type="range" id="toast_fade_in_ms" min="60" max="600" step="20" style="width:90px;" title="Появление (мс)">
          <span class="val" id="toast_fade_in_ms_val"></span>
          <input type="range" id="toast_fade_out_ms" min="80" max="800" step="20" style="width:90px;" title="Исчезновение (мс)">
          <span class="val" id="toast_fade_out_ms_val"></span>
        </div>
      </div>
      <div class="row">
        <div class="row-meta"><div class="row-title">Скругление углов</div></div>
        <div class="ctrl">
          <input type="range" id="toast_radius" min="0" max="18" step="1" style="width:130px;">
          <span class="val" id="toast_radius_val"></span>
        </div>
      </div>
    </section>

    <section id="adblock" data-tab="adblock">
      <h2>Встроенный AdBlock</h2>
      <p class="sec-desc">Фильтрация рекламы и трекеров на движке Rust (EasyList, EasyPrivacy, Peter Lowe).</p>
      <div class="meta-line"><span>Активных правил</span><span class="meta-val">{rule_count}</span></div>
      <div class="meta-line"><span>Заблокировано запросов за сессию</span><span class="meta-val">{blocked_total}</span></div>
      <div class="row">
        <div class="row-meta">
          <div class="row-title">Обновить списки фильтров</div>
          <div class="row-hint">Загрузить свежие версии EasyList и EasyPrivacy в локальный кэш</div>
        </div>
        <button class="btn-flat" id="updateFiltersBtn">Обновить сейчас</button>
      </div>
    </section>
  </main>
</div>

<script>
{bg_js}

const PRESETS = [
  {{
    id: 'aurora', name: 'Аврора',
    gradient_enabled: true, grad_color1: '#00130F', grad_color2: '#002A22', grad_angle: 145,
    aurora_enabled: true, aurora_color1: '#00E6B0', aurora_color2: '#00FFC3', aurora_color3: '#A000FF', aurora_intensity: 0.56,
    stars_enabled: true, stars_count: 95, stars_size: 1.1, stars_twinkle: true, stars_opacity: 0.80, stars_color: '#00FFC3',
    snow_enabled: false, accent_color: '#00E6B0', snow_color: '#e6f7f5',
    toast_bg_color: '#001210', toast_opacity: 0.88, toast_neon_enabled: true, toast_neon_color1: '#00E6B0', toast_neon_color2: '#00FFC3', toast_radius: 12
  }},
  {{
    id: 'graphite', name: 'Графит',
    gradient_enabled: true, grad_color1: '#161614', grad_color2: '#232425', grad_angle: 135,
    aurora_enabled: false,
    stars_enabled: false, snow_enabled: false, accent_color: '#c8a26d',
    stars_color: '#f2efe6', snow_color: '#eaf2f8'
  }},
  {{
    id: 'polar', name: 'Полярная ночь',
    gradient_enabled: true, grad_color1: '#0e171f', grad_color2: '#1b2d38', grad_angle: 150,
    aurora_enabled: false,
    stars_enabled: true, stars_count: 85, stars_size: 1.4, stars_twinkle: true, stars_opacity: 0.78,
    snow_enabled: true, snow_count: 36, snow_size: 1.8, snow_speed: 0.45, snow_drift: 0.3, snow_opacity: 0.55,
    accent_color: '#8ab4c9', stars_color: '#eef4f7', snow_color: '#e6f0f7'
  }},
  {{
    id: 'forest', name: 'Хвоя',
    gradient_enabled: true, grad_color1: '#121916', grad_color2: '#1f2b25', grad_angle: 135,
    aurora_enabled: false,
    stars_enabled: true, stars_count: 45, stars_size: 1.2, stars_twinkle: true, stars_opacity: 0.5,
    snow_enabled: false, accent_color: '#8eb195', stars_color: '#e8eee6', snow_color: '#eaf2f8'
  }},
  {{
    id: 'espresso', name: 'Эспрессо',
    gradient_enabled: true, grad_color1: '#191411', grad_color2: '#2c221d', grad_angle: 135,
    aurora_enabled: false,
    stars_enabled: false, snow_enabled: false, accent_color: '#d1a074',
    stars_color: '#f3eadb', snow_color: '#f2ece4'
  }},
  {{
    id: 'winter', name: 'Зимний вечер',
    gradient_enabled: true, grad_color1: '#141920', grad_color2: '#262f3b', grad_angle: 180,
    aurora_enabled: false,
    stars_enabled: false,
    snow_enabled: true, snow_count: 72, snow_size: 2.2, snow_speed: 0.72, snow_drift: 0.48, snow_opacity: 0.72,
    accent_color: '#a3bfd9', stars_color: '#eef3f8', snow_color: '#eef4fb'
  }}
];

let SETTINGS = {settings_json};
let SPACES = {spaces_json};
let NOTIF_PERMS = {notif_json};
let DARK_EXCEPTIONS = {dark_ex_json};
let saveTimer = null;

function post(payload) {{
  if (window.chrome && window.chrome.webview) {{
    window.chrome.webview.postMessage(JSON.stringify(payload));
  }}
}}

function flashSaved() {{
  const el = document.getElementById('savedFlag');
  el.textContent = 'Сохранено';
  clearTimeout(flashSaved._t);
  flashSaved._t = setTimeout(() => {{ el.textContent = 'Изменения применяются сразу'; }}, 1200);
}}

function saveNow() {{
  clearTimeout(saveTimer);
  document.documentElement.style.setProperty('--accent', SETTINGS.accent_color || '#c8a26d');
  post({{ type: 'set_appearance', settings: SETTINGS }});
  flashSaved();
}}

function scheduleSave() {{
  document.documentElement.style.setProperty('--accent', SETTINGS.accent_color || '#c8a26d');
  clearTimeout(saveTimer);
  saveTimer = setTimeout(() => {{
    post({{ type: 'set_appearance', settings: SETTINGS }});
    flashSaved();
  }}, 30);
}}

window.addEventListener('beforeunload', () => {{
  if (saveTimer) {{
    clearTimeout(saveTimer);
    post({{ type: 'set_appearance', settings: SETTINGS }});
  }}
}});

const BOOL_IDS = [
  'gradient_enabled', 'apply_to_chrome',
  'stars_enabled', 'stars_twinkle',
  'snow_enabled',
  'aurora_enabled',
  'rain_enabled', 'fireflies_enabled', 'embers_enabled', 'petals_enabled', 'sparks_enabled',
  'bookmarks_bar_enabled', 'google_rustyx_style', 'dark_pages_enabled',
  'toast_enabled', 'toast_neon_enabled',
  'newtab_clock', 'newtab_search', 'newtab_links'
];
const COLOR_IDS = [
  'grad_color1', 'grad_color2', 'accent_color', 'stars_color', 'snow_color',
  'aurora_color1', 'aurora_color2', 'aurora_color3',
  'rain_color', 'fireflies_color', 'embers_color', 'petals_color', 'sparks_color',
  'toast_bg_color', 'toast_neon_color1', 'toast_neon_color2'
];
const RANGE_IDS = [
  ['grad_angle', v => v + '°', true],
  ['stars_count', v => String(v), true],
  ['stars_size', v => Number(v).toFixed(1) + 'px', false],
  ['stars_opacity', v => Math.round(v * 100) + '%', false],
  ['snow_count', v => String(v), true],
  ['snow_size', v => Number(v).toFixed(1) + 'px', false],
  ['snow_speed', v => Number(v).toFixed(2) + 'x', false],
  ['snow_drift', v => Number(v).toFixed(2), false],
  ['snow_opacity', v => Math.round(v * 100) + '%', false],
  ['aurora_intensity', v => Math.round(v * 100) + '%', false],
  ['rain_count', v => String(v), true],
  ['rain_size', v => Number(v).toFixed(1), false],
  ['rain_speed', v => Number(v).toFixed(1) + 'x', false],
  ['rain_opacity', v => Math.round(v * 100) + '%', false],
  ['fireflies_count', v => String(v), true],
  ['fireflies_size', v => Number(v).toFixed(1), false],
  ['fireflies_speed', v => Number(v).toFixed(1) + 'x', false],
  ['fireflies_opacity', v => Math.round(v * 100) + '%', false],
  ['embers_count', v => String(v), true],
  ['embers_size', v => Number(v).toFixed(1), false],
  ['embers_speed', v => Number(v).toFixed(1) + 'x', false],
  ['embers_opacity', v => Math.round(v * 100) + '%', false],
  ['petals_count', v => String(v), true],
  ['petals_size', v => Number(v).toFixed(1), false],
  ['petals_speed', v => Number(v).toFixed(1) + 'x', false],
  ['petals_opacity', v => Math.round(v * 100) + '%', false],
  ['sparks_count', v => String(v), true],
  ['sparks_size', v => Number(v).toFixed(1), false],
  ['sparks_speed', v => Number(v).toFixed(1) + 'x', false],
  ['sparks_opacity', v => Math.round(v * 100) + '%', false],
  ['suspend_after_secs', v => Math.round(v / 60 * 10) / 10 + ' м', true],
  ['discard_after_secs', v => Math.round(v / 60) + ' м', true],
  ['toast_opacity', v => Math.round(v * 100) + '%', false],
  ['toast_duration_ms', v => (v / 1000).toFixed(1) + ' с', true],
  ['toast_fade_in_ms', v => v + ' мс', true],
  ['toast_fade_out_ms', v => v + ' мс', true],
  ['toast_radius', v => v + ' px', true],
];

function syncControlsFromState() {{
  document.documentElement.style.setProperty('--accent', SETTINGS.accent_color || '#c8a26d');
  for (const id of BOOL_IDS) {{
    const el = document.getElementById(id);
    if (el) el.checked = !!SETTINGS[id];
  }}
  for (const id of COLOR_IDS) {{
    const el = document.getElementById(id);
    if (el && SETTINGS[id]) el.value = SETTINGS[id];
  }}
  for (const [id, fmt] of RANGE_IDS) {{
    const el = document.getElementById(id);
    const val = document.getElementById(id + '_val');
    if (el) el.value = SETTINGS[id];
    if (val) val.textContent = fmt(SETTINGS[id]);
  }}
  document.querySelectorAll('.preset-btn').forEach((b) => {{
    b.classList.toggle('active', b.dataset.preset === SETTINGS.preset_name);
  }});
  document.querySelectorAll('.angle-btn:not(.pos-btn)').forEach((b) => {{
    b.classList.toggle('active', Number(b.dataset.angle) === Number(SETTINGS.grad_angle));
  }});
  document.querySelectorAll('.pos-btn').forEach((b) => {{
    b.classList.toggle('active', b.dataset.pos === (SETTINGS.toolbar_position || 'top'));
  }});
  document.querySelectorAll('.tabmode-btn').forEach((b) => {{
    b.classList.toggle('active', b.dataset.mode === (SETTINGS.tab_display_mode || 'both'));
  }});
  document.querySelectorAll('.bmmode-btn').forEach((b) => {{
    b.classList.toggle('active', b.dataset.mode === (SETTINGS.bookmarks_display_mode || 'icon'));
  }});
  document.querySelectorAll('.toastpos-btn').forEach((b) => {{
    b.classList.toggle('active', b.dataset.tpos === (SETTINGS.toast_position || 'bottom_right'));
  }});
  syncGoogleAuthUI();
  const nbo = document.getElementById('notif_block_all');
  if (nbo) nbo.checked = (SETTINGS.notifications_mode || 'block_all') === 'block_all';
  const gsa = document.getElementById('google_sync_accepted');
  if (gsa) gsa.checked = !!SETTINGS.google_sync_accepted;
}}

function renderSpaces() {{
  const el = document.getElementById('spacesList');
  if (!el) return;
  el.innerHTML = '';
  for (const sp of SPACES) {{
    const row = document.createElement('div');
    row.className = 'row';
    row.innerHTML = `<div class="row-meta"><div class="row-title" style="display:flex;align-items:center;gap:8px;"><span style="width:10px;height:10px;border-radius:50%;background:${{sp.color}}"></span>${{sp.name}} ${{sp.active ? '<span style="font-size:11px;color:var(--accent)">(активно)</span>' : ''}}</div></div>`;
    const ctrl = document.createElement('div');
    ctrl.className = 'ctrl';
    if (!sp.active) {{
      const swBtn = document.createElement('button');
      swBtn.className = 'btn-flat';
      swBtn.textContent = 'Переключить';
      swBtn.onclick = () => post({{ type: 'switch_space', id: sp.id }});
      ctrl.appendChild(swBtn);
    }}
    const renBtn = document.createElement('button');
    renBtn.className = 'btn-flat';
    renBtn.textContent = 'Переименовать';
    renBtn.onclick = () => {{
      const n = prompt('Новое имя пространства:', sp.name);
      if (n && n.trim()) {{ post({{ type: 'rename_space', id: sp.id, name: n.trim() }}); sp.name = n.trim(); renderSpaces(); }}
    }};
    ctrl.appendChild(renBtn);
    if (!sp.is_default) {{
      const delBtn = document.createElement('button');
      delBtn.className = 'btn-flat';
      delBtn.textContent = 'Удалить';
      delBtn.onclick = () => {{ post({{ type: 'delete_space', id: sp.id }}); SPACES = SPACES.filter(x => x.id !== sp.id); renderSpaces(); }};
      ctrl.appendChild(delBtn);
    }}
    row.appendChild(ctrl);
    el.appendChild(row);
  }}
}}

window.createSpace = function(name, color) {{
  post({{ type: 'create_space', name, color }});
}};

function renderNotifPerms() {{
  const el = document.getElementById('notifPermsList');
  if (!el) return;
  el.innerHTML = '';
  for (const p of NOTIF_PERMS) {{
    const row = document.createElement('div');
    row.className = 'meta-line';
    row.innerHTML = `<span>${{p.domain}} — ${{p.allowed ? 'Разрешено' : 'Запрещено'}}</span>`;
    const btn = document.createElement('button');
    btn.className = 'btn-flat';
    btn.textContent = 'Удалить';
    btn.onclick = () => {{ post({{ type: 'remove_notif_perm', domain: p.domain }}); NOTIF_PERMS = NOTIF_PERMS.filter(x => x.domain !== p.domain); renderNotifPerms(); }};
    row.appendChild(btn);
    el.appendChild(row);
  }}
}}

function renderDarkExceptions() {{
  const el = document.getElementById('darkExceptionsList');
  if (!el) return;
  el.innerHTML = '';
  for (const d of DARK_EXCEPTIONS) {{
    const row = document.createElement('div');
    row.className = 'meta-line';
    row.innerHTML = `<span>Исключение тёмного режима: ${{d}}</span>`;
    const btn = document.createElement('button');
    btn.className = 'btn-flat';
    btn.textContent = 'Убрать';
    btn.onclick = () => {{ post({{ type: 'remove_dark_exception', domain: d }}); DARK_EXCEPTIONS = DARK_EXCEPTIONS.filter(x => x !== d); renderDarkExceptions(); }};
    row.appendChild(btn);
    el.appendChild(row);
  }}
}}

window.__rustyxCookiesLoaded = function(list) {{
  const el = document.getElementById('cookiesList');
  if (!el) return;
  if (!list || list.length === 0) {{
    el.innerHTML = '<div class="meta-line"><span>Cookies не найдены</span></div>';
    return;
  }}
  el.innerHTML = '';
  for (const c of list.slice(0, 80)) {{
    const row = document.createElement('div');
    row.className = 'meta-line';
    const span = document.createElement('span');
    span.textContent = `${{c.domain}} • ${{c.name}}`;
    const btn = document.createElement('button');
    btn.className = 'btn-flat';
    btn.textContent = 'Удалить';
    btn.onclick = () => {{
      post({{ type: 'delete_cookie', name: c.name, domain: c.domain, path: c.path }});
      row.remove();
    }};
    row.appendChild(span);
    row.appendChild(btn);
    el.appendChild(row);
  }}
}};

function renderPresets() {{
  const wrap = document.getElementById('presetsWrap');
  wrap.innerHTML = '';
  for (const p of PRESETS) {{
    const btn = document.createElement('button');
    btn.className = 'preset-btn';
    btn.dataset.preset = p.id;
    const sw = document.createElement('span');
    sw.className = 'preset-swatch';
    sw.style.background = `linear-gradient(${{p.grad_angle}}deg, ${{p.grad_color1}}, ${{p.grad_color2}})`;
    btn.appendChild(sw);
    btn.appendChild(document.createTextNode(p.name));
    btn.addEventListener('click', () => {{
      SETTINGS = Object.assign({{}}, SETTINGS, p, {{ preset_name: p.id }});
      syncControlsFromState();
      saveNow();
    }});
    wrap.appendChild(btn);
  }}
}}

for (const id of BOOL_IDS) {{
  const el = document.getElementById(id);
  if (!el) continue;
  el.addEventListener('change', (e) => {{
    SETTINGS[id] = e.target.checked;
    SETTINGS.preset_name = 'custom';
    syncControlsFromState();
    saveNow();
  }});
}}
for (const id of COLOR_IDS) {{
  const el = document.getElementById(id);
  if (!el) continue;
  el.addEventListener('input', (e) => {{
    SETTINGS[id] = e.target.value;
    SETTINGS.preset_name = 'custom';
    syncControlsFromState();
    scheduleSave();
  }});
}}
for (const [id, fmt, isInt] of RANGE_IDS) {{
  const el = document.getElementById(id);
  if (!el) continue;
  el.addEventListener('input', (e) => {{
    SETTINGS[id] = isInt ? parseInt(e.target.value, 10) : parseFloat(e.target.value);
    SETTINGS.preset_name = 'custom';
    const valEl = document.getElementById(id + '_val');
    if (valEl) valEl.textContent = fmt(SETTINGS[id]);
    document.querySelectorAll('.preset-btn').forEach(b => b.classList.remove('active'));
    document.querySelectorAll('.angle-btn').forEach(b => b.classList.toggle('active', Number(b.dataset.angle) === Number(SETTINGS.grad_angle)));
    scheduleSave();
  }});
}}
document.querySelectorAll('.angle-btn:not(.pos-btn)').forEach((b) => {{
  b.addEventListener('click', () => {{
    SETTINGS.grad_angle = Number(b.dataset.angle);
    SETTINGS.preset_name = 'custom';
    syncControlsFromState();
    scheduleSave();
  }});
}});
document.querySelectorAll('.pos-btn').forEach((b) => {{
  b.addEventListener('click', () => {{
    SETTINGS.toolbar_position = b.dataset.pos;
    syncControlsFromState();
    scheduleSave();
  }});
}});
document.querySelectorAll('.tabmode-btn').forEach((b) => {{
  b.addEventListener('click', () => {{
    SETTINGS.tab_display_mode = b.dataset.mode;
    syncControlsFromState();
    saveNow();
  }});
}});
document.querySelectorAll('.bmmode-btn').forEach((b) => {{
  b.addEventListener('click', () => {{
    SETTINGS.bookmarks_display_mode = b.dataset.mode;
    syncControlsFromState();
    saveNow();
  }});
}});
document.querySelectorAll('.toastpos-btn').forEach((b) => {{
  b.addEventListener('click', () => {{
    SETTINGS.toast_position = b.dataset.tpos;
    syncControlsFromState();
    saveNow();
  }});
}});
document.getElementById('testToastBtn').addEventListener('click', () => {{
  post({{ type: 'test_toast' }});
}});

function syncGoogleAuthUI() {{
  const signedIn = !!SETTINGS.google_signed_in;
  const title = document.getElementById('googleAuthTitle');
  const hint = document.getElementById('googleAuthHint');
  const btn = document.getElementById('googleSignInBtn');
  const outBtn = document.getElementById('googleSignOutBtn');
  if (title) title.textContent = signedIn ? 'Аккаунт Google подключён' : 'Вход в аккаунт Google';
  if (hint) hint.textContent = signedIn
    ? 'Откроет myaccount.google.com для управления профилем и безопасностью'
    : 'Откроет accounts.google.com в новой вкладке (аккаунт сохраняется в текущем пространстве)';
  if (btn) btn.textContent = signedIn ? 'Управление аккаунтом' : 'Войти в Google';
  if (outBtn) outBtn.style.display = signedIn ? '' : 'none';
}}
window.__rustyxUpdateAuth = function(signedIn) {{
  SETTINGS.google_signed_in = !!signedIn;
  syncGoogleAuthUI();
}};

document.getElementById('openNewTab').addEventListener('click', () => {{
  post({{ type: 'open_newtab' }});
}});
document.getElementById('updateFiltersBtn').addEventListener('click', () => {{
  post({{ type: 'update_filters' }});
}});
document.getElementById('importChromeBtn').addEventListener('click', () => {{
  post({{ type: 'import_chrome_bookmarks' }});
}});
document.getElementById('googleSignInBtn').addEventListener('click', () => {{
  if (SETTINGS.google_signed_in) {{
    post({{ type: 'open_google_manage' }});
  }} else {{
    post({{ type: 'open_google_signin' }});
  }}
}});
document.getElementById('googleSignOutBtn').addEventListener('click', () => {{
  post({{ type: 'open_google_signout' }});
}});
document.getElementById('google_sync_accepted').addEventListener('change', (e) => {{
  SETTINGS.google_sync_accepted = e.target.checked;
  if (e.target.checked) {{
    SETTINGS.bookmarks_bar_enabled = true;
    syncControlsFromState();
    post({{ type: 'accept_google_sync' }});
    flashSaved();
  }} else {{
    scheduleSave();
  }}
}});

const SHORTCUT_LABELS = [
  ['new_tab', 'Новая вкладка'],
  ['close_tab', 'Закрыть вкладку'],
  ['focus_omnibox', 'Адресная строка'],
  ['reload', 'Обновить страницу'],
  ['bookmark', 'Добавить в закладки'],
  ['next_tab', 'Следующая вкладка'],
  ['devtools', 'Инструменты разработчика'],
  ['settings', 'Открыть настройки'],
];

function renderShortcuts() {{
  const el = document.getElementById('shortcutsList');
  if (!el) return;
  el.innerHTML = '';
  const map = SETTINGS.shortcuts || {{}};
  for (const [key, label] of SHORTCUT_LABELS) {{
    const row = document.createElement('div');
    row.className = 'row';
    row.innerHTML = `<div class="row-meta"><div class="row-title">${{label}}</div></div>`;
    const btn = document.createElement('button');
    btn.className = 'btn-flat';
    btn.style.minWidth = '110px';
    btn.style.textAlign = 'center';
    btn.textContent = map[key] || '—';
    btn.onclick = () => {{
      btn.textContent = 'Нажмите клавиши...';
      const onKey = (ev) => {{
        ev.preventDefault();
        if (['Control', 'Shift', 'Alt', 'Meta'].includes(ev.key)) return;
        const parts = [];
        if (ev.ctrlKey) parts.push('Ctrl');
        if (ev.altKey) parts.push('Alt');
        if (ev.shiftKey) parts.push('Shift');
        let k = ev.key.length === 1 ? ev.key.toUpperCase() : ev.key;
        if (k === ' ') k = 'Space';
        parts.push(k);
        const combo = parts.join('+');
        SETTINGS.shortcuts = Object.assign({{}}, SETTINGS.shortcuts, {{ [key]: combo }});
        btn.textContent = combo;
        window.removeEventListener('keydown', onKey, true);
        scheduleSave();
      }};
      window.addEventListener('keydown', onKey, true);
    }};
    row.appendChild(btn);
    el.appendChild(row);
  }}
}}
document.getElementById('notif_block_all').addEventListener('change', (e) => {{
  SETTINGS.notifications_mode = e.target.checked ? 'block_all' : 'ask';
  scheduleSave();
}});
document.getElementById('pauseNotifBtn').addEventListener('click', () => {{
  post({{ type: 'pause_notifications_1h' }});
  flashSaved();
}});
document.getElementById('loadCookiesBtn').addEventListener('click', () => {{
  const f = document.getElementById('cookieFilter').value.trim();
  post({{ type: 'list_cookies', domain: f }});
}});
document.getElementById('clearAllCookiesBtn').addEventListener('click', () => {{
  post({{ type: 'delete_all_cookies' }});
  document.getElementById('cookiesList').innerHTML = '<div class="meta-line"><span>Все cookies очищены</span></div>';
}});
document.getElementById('resetBtn').addEventListener('click', () => {{
  const def = Object.assign({{}}, PRESETS[0], {{
    preset_name: 'graphite',
    apply_to_chrome: true,
    newtab_clock: true,
    newtab_search: true,
    newtab_links: true
  }});
  SETTINGS = def;
  syncControlsFromState();
  scheduleSave();
}});

// Tabbed navigation & live search in Settings (each tab has its own URL rustyx://settings/<tab>)
let activeSettingsTab = '{initial_tab}';
function applySettingsTab(tabId, notifyHost) {{
  activeSettingsTab = tabId;
  document.querySelectorAll('#settingsTabs .nav-link').forEach((a) => {{
    a.classList.toggle('active', a.dataset.tab === tabId);
  }});
  document.querySelectorAll('main.content section[data-tab]').forEach((sec) => {{
    sec.style.display = sec.dataset.tab === tabId ? '' : 'none';
  }});
  document.querySelectorAll('main.content section .row').forEach((r) => {{
    r.style.display = '';
  }});
  const pw = document.querySelector('.preview-wrap');
  if (pw) pw.style.display = (tabId === 'themes' || tabId === 'panel' || tabId === 'effects') ? '' : 'none';
  if (notifyHost) {{
    post({{ type: 'settings_tab_changed', tab: tabId }});
  }}
}}

document.querySelectorAll('#settingsTabs .nav-link').forEach((a) => {{
  a.addEventListener('click', (e) => {{
    e.preventDefault();
    const s = document.getElementById('settingsSearch');
    if (s) s.value = '';
    applySettingsTab(a.dataset.tab, true);
  }});
}});

document.getElementById('settingsSearch').addEventListener('input', (e) => {{
  const q = e.target.value.trim().toLowerCase();
  if (!q) {{
    applySettingsTab(activeSettingsTab, false);
    return;
  }}
  const pw = document.querySelector('.preview-wrap');
  if (pw) pw.style.display = 'none';
  document.querySelectorAll('main.content section[data-tab]').forEach((sec) => {{
    const secText = (sec.querySelector('h2')?.textContent || '') + ' ' + (sec.querySelector('.sec-desc')?.textContent || '');
    const secMatch = secText.toLowerCase().includes(q);
    let anyRowMatch = false;
    sec.querySelectorAll('.row').forEach((row) => {{
      const match = secMatch || row.textContent.toLowerCase().includes(q);
      row.style.display = match ? '' : 'none';
      if (match) anyRowMatch = true;
    }});
    sec.style.display = (secMatch || anyRowMatch) ? '' : 'none';
  }});
}});

applySettingsTab(activeSettingsTab, false);

const now = new Date();
document.getElementById('previewTime').textContent =
  String(now.getHours()).padStart(2, '0') + ':' + String(now.getMinutes()).padStart(2, '0');

renderPresets();
renderSpaces();
renderNotifPerms();
renderDarkExceptions();
renderShortcuts();
syncControlsFromState();
createAtmosphereCanvas(document.getElementById('previewCanvas'), () => SETTINGS);
</script>
</body>
</html>"##,
        accent = html_escape(&settings.accent_color),
        bg_js = BACKGROUND_JS,
        settings_json = settings_json,
        spaces_json = spaces_json,
        notif_json = notif_json,
        dark_ex_json = dark_ex_json,
        startup_ms = data.startup_ms,
        rule_count = data.rule_count,
        blocked_total = data.blocked_total,
        initial_tab = data.initial_tab,
    )
}

fn site_icon_svg(url: &str, title: &str) -> String {
    let h = crate::adblock_engine::extract_host(url);
    if h.contains("youtube") {
        return r##"<svg width="22" height="22" viewBox="0 0 24 24" fill="currentColor"><path d="M21.6 7.2a2.5 2.5 0 0 0-1.8-1.8C18.2 5 12 5 12 5s-6.2 0-7.8.4a2.5 2.5 0 0 0-1.8 1.8C2 8.8 2 12 2 12s0 3.2.4 4.8a2.5 2.5 0 0 0 1.8 1.8c1.6.4 7.8.4 7.8.4s6.2 0 7.8-.4a2.5 2.5 0 0 0 1.8-1.8c.4-1.6.4-4.8.4-4.8s0-3.2-.4-4.8zM10 15V9l5.2 3L10 15z"/></svg>"##.to_string();
    }
    if h.contains("github") {
        return r##"<svg width="22" height="22" viewBox="0 0 24 24" fill="currentColor"><path d="M12 2C6.48 2 2 6.58 2 12.23c0 4.52 2.87 8.35 6.84 9.7.5.1.68-.22.68-.49v-1.7c-2.78.62-3.37-1.38-3.37-1.38-.45-1.18-1.11-1.49-1.11-1.49-.91-.64.07-.62.07-.62 1 .07 1.53 1.05 1.53 1.05.9 1.56 2.35 1.11 2.92.85.09-.66.35-1.11.63-1.37-2.22-.26-4.56-1.14-4.56-5.07 0-1.12.39-2.03 1.03-2.75-.1-.26-.45-1.3.1-2.71 0 0 .84-.27 2.75 1.05a9.4 9.4 0 0 1 5 0c1.91-1.32 2.75-1.05 2.75-1.05.55 1.41.2 2.45.1 2.71.64.72 1.03 1.63 1.03 2.75 0 3.94-2.34 4.81-4.57 5.06.36.32.68.94.68 1.9v2.81c0 .27.18.6.69.49A10.22 10.22 0 0 0 22 12.23C22 6.58 17.52 2 12 2z"/></svg>"##.to_string();
    }
    if h.contains("mail.google") {
        return r##"<svg width="21" height="21" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><rect x="3" y="5" width="18" height="14" rx="2"/><polyline points="3 7 12 13 21 7"/></svg>"##.to_string();
    }
    if h.contains("telegram") {
        return r##"<svg width="21" height="21" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><path d="M21 5 3 12l6.5 2.5L19 7l-6.5 9.5L15 20l6-15z"/></svg>"##.to_string();
    }
    if h.contains("google.") {
        return r##"<svg width="20" height="20" viewBox="0 0 24 24" fill="currentColor"><path d="M21.35 11.1h-9.18v2.73h6.51c-.33 3.81-3.5 5.44-6.5 5.44C8.36 19.27 5 16.25 5 12c0-4.1 3.2-7.27 7.2-7.27 3.09 0 4.9 1.97 4.9 1.97L19 4.72S16.56 2 12.1 2C6.42 2 2.03 6.8 2.03 12c0 5.05 4.13 10 10.22 10 5.35 0 9.25-3.67 9.25-9.09 0-1.15-.15-1.81-.15-1.81z"/></svg>"##.to_string();
    }
    let ch = title
        .chars()
        .next()
        .map(|c| c.to_uppercase().to_string())
        .unwrap_or_else(|| "•".to_string());
    html_escape(&ch)
}

fn html_escape(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&#39;")
}
