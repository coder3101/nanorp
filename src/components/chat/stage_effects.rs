//! Full-screen non-blocking visual & haptic Stage Effects triggered by
//! `PropTemplate::Effect` tool calls (confetti, hearts, bloodbath, shake,
//! lightning flash, sparks, snow, rain, and device vibration).

use leptos::prelude::*;

/// An active visual/haptic effect currently playing on screen.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ActiveEffect {
    pub seq: u64,
    pub effect: String,
    pub intensity: String,
    pub vibrate: bool,
}

/// App-wide context bus so `ChatPage` live streams, `PropCard` Replay buttons,
/// and the `/props` Live Preview can all trigger on-screen effects & haptics.
#[derive(Clone, Copy)]
pub struct StageEffectBus {
    active: RwSignal<Option<ActiveEffect>>,
    seq: RwSignal<u64>,
}

impl Default for StageEffectBus {
    fn default() -> Self {
        Self::new()
    }
}

impl StageEffectBus {
    pub fn new() -> Self {
        Self {
            active: RwSignal::new(None),
            seq: RwSignal::new(0),
        }
    }

    pub fn trigger(&self, effect: &str, intensity: &str, vibrate: bool) {
        let effect = normalize_effect(effect);
        let intensity = normalize_intensity(intensity);
        let should_vibrate = vibrate || effect == "vibrate";

        let next_seq = self.seq.try_get_untracked().unwrap_or(0).wrapping_add(1);
        let _ = self.seq.try_set(next_seq);
        let _ = self.active.try_set(Some(ActiveEffect {
            seq: next_seq,
            effect: effect.clone(),
            intensity: intensity.clone(),
            vibrate: should_vibrate,
        }));

        #[cfg(feature = "hydrate")]
        {
            if should_vibrate {
                trigger_device_vibration(&effect, &intensity);
            }
            if matches!(effect.as_str(), "shake" | "bloodbath")
                || (effect == "flash" && intensity == "dramatic")
            {
                let heavy =
                    intensity == "dramatic" || (effect == "bloodbath" && intensity != "subtle");
                trigger_body_shake(heavy);
            }
            let duration_ms = effect_duration_ms(&effect, &intensity);
            let active = self.active;
            schedule_clear(duration_ms, move || {
                let _ = active.try_update(|slot| {
                    if slot.as_ref().is_some_and(|e| e.seq == next_seq) {
                        *slot = None;
                    }
                });
            });
        }
        #[cfg(not(feature = "hydrate"))]
        let _ = (effect, intensity, should_vibrate, next_seq);
    }
}

pub fn use_stage_effects() -> Option<StageEffectBus> {
    use_context::<StageEffectBus>()
}

pub fn normalize_effect(raw: &str) -> String {
    match raw.trim().to_lowercase().as_str() {
        "confetti" | "celebrate" | "party" => "confetti".into(),
        "hearts" | "heart" | "love" | "romance" => "hearts".into(),
        "bloodbath" | "blood" | "gore" | "slash" | "crimson" => "bloodbath".into(),
        "shake" | "quake" | "earthquake" | "impact" => "shake".into(),
        "flash" | "lightning" | "thunder" => "flash".into(),
        "sparks" | "embers" | "fire" | "magic" => "sparks".into(),
        "snow" | "blizzard" | "frost" => "snow".into(),
        "rain" | "storm" | "downpour" => "rain".into(),
        "vibrate" | "haptic" | "buzz" | "pulse" => "vibrate".into(),
        _ => "confetti".into(),
    }
}

pub fn normalize_intensity(raw: &str) -> String {
    match raw.trim().to_lowercase().as_str() {
        "subtle" | "low" | "light" => "subtle".into(),
        "dramatic" | "high" | "intense" | "heavy" => "dramatic".into(),
        _ => "medium".into(),
    }
}

pub fn effect_label(effect: &str) -> &'static str {
    match normalize_effect(effect).as_str() {
        "confetti" => "Confetti",
        "hearts" => "Floating Hearts",
        "bloodbath" => "Bloodbath",
        "shake" => "Screen Shake",
        "flash" => "Lightning Flash",
        "sparks" => "Glowing Sparks",
        "snow" => "Snowfall",
        "rain" => "Storm Rain",
        "vibrate" => "Haptic Pulse",
        _ => "Stage Effect",
    }
}

#[cfg(feature = "hydrate")]
fn effect_duration_ms(effect: &str, intensity: &str) -> i32 {
    let base = match effect {
        "flash" => 1350,
        "shake" => 1000,
        "vibrate" => 1500,
        "rain" => 3200,
        "bloodbath" => 3400,
        "snow" => 4000,
        _ => 3600,
    };
    if intensity == "dramatic" {
        base + 450
    } else {
        base
    }
}

/// Safely invoke `navigator.vibrate(pattern)` when supported by the browser/device.
/// iOS Safari and desktop browsers without a vibration motor quietly no-op.
#[cfg(feature = "hydrate")]
fn trigger_device_vibration(effect: &str, intensity: &str) {
    use wasm_bindgen::JsCast;

    let Some(window) = web_sys::window() else {
        return;
    };
    let nav = window.navigator();
    let Ok(vibrate_val) = js_sys::Reflect::get(&nav, &wasm_bindgen::JsValue::from_str("vibrate"))
    else {
        return;
    };
    let Ok(vibrate_fn) = vibrate_val.dyn_into::<js_sys::Function>() else {
        return;
    };

    let pattern: &[u32] = match (effect, intensity) {
        ("confetti", "subtle") => &[30, 40, 40],
        ("confetti", "dramatic") => &[40, 35, 40, 35, 50, 35, 110],
        ("confetti", _) => &[35, 40, 35, 40, 90],

        ("hearts", "subtle") => &[45, 90, 65],
        ("hearts", "dramatic") => &[70, 80, 110, 200, 70, 80, 110],
        ("hearts", _) => &[55, 85, 85, 220, 55, 85, 85],

        ("bloodbath", "subtle") => &[90, 50, 120],
        ("bloodbath", "dramatic") => &[160, 45, 240, 60, 140, 50, 90],
        ("bloodbath", _) => &[130, 50, 200, 60, 90],

        ("shake", "subtle") => &[60, 35, 70],
        ("shake", "dramatic") => &[120, 35, 150, 35, 180, 40, 90],
        ("shake", _) => &[90, 35, 110, 35, 130, 40, 70],

        ("flash", _) => &[35, 110, 160],
        ("sparks", _) => &[25, 30, 25, 40, 55],
        ("snow", _) => &[25],
        ("rain", _) => &[20, 40, 20, 40, 30],

        ("vibrate", "subtle") => &[45],
        ("vibrate", "dramatic") => &[120, 55, 180, 55, 120],
        _ => &[75, 50, 115],
    };

    let arr = js_sys::Array::new();
    for &ms in pattern {
        arr.push(&wasm_bindgen::JsValue::from_f64(ms as f64));
    }
    let _ = vibrate_fn.call1(&nav, &arr);
}

/// Apply a brief CSS impact shake class on `<body>` so even devices without
/// `navigator.vibrate` (iOS Safari, desktop) get a visceral tactile kick.
#[cfg(feature = "hydrate")]
fn trigger_body_shake(heavy: bool) {
    let Some(window) = web_sys::window() else {
        return;
    };
    let Some(body) = window.document().and_then(|d| d.body()) else {
        return;
    };
    let list = body.class_list();
    let _ = list.remove_2("fx-shake", "fx-shake-heavy");
    // Force layout reflow so consecutive shakes restart cleanly.
    let _ = body.offset_width();
    let cls = if heavy { "fx-shake-heavy" } else { "fx-shake" };
    let _ = list.add_1(cls);

    schedule_clear(700, move || {
        if let Some(body) = web_sys::window()
            .and_then(|w| w.document())
            .and_then(|d| d.body())
        {
            let _ = body.class_list().remove_2("fx-shake", "fx-shake-heavy");
        }
    });
}

#[cfg(feature = "hydrate")]
fn schedule_clear(ms: i32, f: impl FnOnce() + 'static) {
    use wasm_bindgen::JsCast;
    let Some(window) = web_sys::window() else {
        return;
    };
    let cb = wasm_bindgen::closure::Closure::once_into_js(f);
    let _ = window.set_timeout_with_callback_and_timeout_and_arguments_0(cb.unchecked_ref(), ms);
}

/// Deterministic pseudo-random helper in `[0.0, 1.0)` so SSR/hydrate rendering
/// stays consistent and particle layouts look organic without extra RNG crates.
fn unit_hash(seed: u64, idx: usize, salt: u64) -> f64 {
    let mut x = seed
        .wrapping_mul(0x9E37_79B9_7F4A_7C15)
        .wrapping_add((idx as u64).wrapping_mul(0xBF58_476D_1CE4_E5B9))
        .wrapping_add(salt.wrapping_mul(0x94D0_49BB_1331_11EB));
    x ^= x >> 30;
    x = x.wrapping_mul(0xBF58_476D_1CE4_E5B9);
    x ^= x >> 27;
    x = x.wrapping_mul(0x94D0_49BB_1331_11EB);
    x ^= x >> 31;
    ((x >> 11) as f64) / ((1u64 << 53) as f64)
}

fn particle_count(intensity: &str, subtle: usize, medium: usize, dramatic: usize) -> usize {
    match intensity {
        "subtle" => subtle,
        "dramatic" => dramatic,
        _ => medium,
    }
}

/// Mounted once at the app shell level (`MainLayout`) so any chat or `/props`
/// preview can play full-screen non-blocking effects without shifting layout.
#[component]
pub fn StageEffects() -> impl IntoView {
    let bus = use_stage_effects();

    view! {
        {move || {
            let active = bus.and_then(|b| b.active.get());
            active.map(|fx| {
                let inner = match fx.effect.as_str() {
                    "confetti" => render_confetti(fx.seq, &fx.intensity),
                    "hearts" => render_hearts(fx.seq, &fx.intensity),
                    "bloodbath" => render_bloodbath(fx.seq, &fx.intensity),
                    "shake" => render_shake_pulse(&fx.intensity),
                    "flash" => render_flash(&fx.intensity),
                    "sparks" => render_sparks(fx.seq, &fx.intensity),
                    "snow" => render_snow(fx.seq, &fx.intensity),
                    "rain" => render_rain(fx.seq, &fx.intensity),
                    "vibrate" => render_vibrate_rings(&fx.intensity),
                    _ => render_confetti(fx.seq, &fx.intensity),
                };
                view! {
                    <div
                        class="pointer-events-none fixed inset-0 z-[90] overflow-hidden select-none"
                        aria-hidden="true"
                        data-fx-seq=fx.seq
                    >
                        {inner}
                    </div>
                }
            })
        }}
    }
}

fn render_confetti(seq: u64, intensity: &str) -> AnyView {
    const COLORS: &[&str] = &[
        "#22d3ee", "#f43f5e", "#f59e0b", "#10b981", "#a855f7", "#3b82f6", "#fb7185",
    ];
    let count = particle_count(intensity, 26, 44, 68);
    let items = (0..count)
        .map(|i| {
            let left = unit_hash(seq, i, 1) * 98.0 + 1.0;
            let delay = unit_hash(seq, i, 2) * 0.75;
            let dur = 2.1 + unit_hash(seq, i, 3) * 1.45;
            let drift = (unit_hash(seq, i, 4) - 0.5) * 140.0;
            let rot = 280.0 + unit_hash(seq, i, 5) * 620.0;
            let w = 6.0 + unit_hash(seq, i, 6) * 6.0;
            let h = if i % 3 == 0 { w } else { w * 1.65 };
            let radius = if i % 4 == 0 { "9999px" } else { "2px" };
            let color = COLORS[i % COLORS.len()];
            let style = format!(
                "left:{left:.1}%;top:-12px;width:{w:.1}px;height:{h:.1}px;\
                 background:{color};border-radius:{radius};\
                 --fx-delay:{delay:.2}s;--fx-dur:{dur:.2}s;\
                 --fx-drift:{drift:.0}px;--fx-rot:{rot:.0}deg;"
            );
            view! {
                <span class="fx-confetti absolute block shadow-2xs" style=style />
            }
        })
        .collect_view();

    view! { <>{items}</> }.into_any()
}

fn render_hearts(seq: u64, intensity: &str) -> AnyView {
    const COLORS: &[&str] = &["#f43f5e", "#fb7185", "#ec4899", "#e11d48", "#fda4af"];
    let count = particle_count(intensity, 14, 24, 38);
    let items = (0..count)
        .map(|i| {
            let left = unit_hash(seq, i, 11) * 92.0 + 4.0;
            let delay = unit_hash(seq, i, 12) * 1.1;
            let dur = 2.4 + unit_hash(seq, i, 13) * 1.4;
            let drift = (unit_hash(seq, i, 14) - 0.5) * 90.0;
            let size = 16.0 + unit_hash(seq, i, 15) * 20.0;
            let color = COLORS[i % COLORS.len()];
            let style = format!(
                "left:{left:.1}%;bottom:-24px;width:{size:.0}px;height:{size:.0}px;\
                 color:{color};filter:drop-shadow(0 0 8px {color}66);\
                 --fx-delay:{delay:.2}s;--fx-dur:{dur:.2}s;--fx-drift:{drift:.0}px;"
            );
            view! {
                <svg
                    class="fx-heart absolute"
                    style=style
                    viewBox="0 0 24 24"
                    fill="currentColor"
                >
                    <path d="M12 21.35l-1.45-1.32C5.4 15.36 2 12.28 2 8.5 2 5.42 4.42 3 7.5 3c1.74 0 3.41.81 4.5 2.09C13.09 3.81 14.76 3 16.5 3 19.58 3 22 5.42 22 8.5c0 3.78-3.4 6.86-8.55 11.54L12 21.35z"/>
                </svg>
            }
        })
        .collect_view();

    view! {
        <div
            class="fx-blood-vignette absolute inset-0"
            style="background:radial-gradient(ellipse at 50% 100%, rgba(244,63,94,0.22) 0%, transparent 62%);"
        />
        {items}
    }
    .into_any()
}

fn render_bloodbath(seq: u64, intensity: &str) -> AnyView {
    let drip_count = particle_count(intensity, 10, 18, 28);
    let splat_count = particle_count(intensity, 4, 8, 13);
    let vignette_alpha = match intensity {
        "subtle" => 0.42,
        "dramatic" => 0.78,
        _ => 0.60,
    };

    let drips = (0..drip_count)
        .map(|i| {
            let left = unit_hash(seq, i, 21) * 96.0 + 2.0;
            let delay = unit_hash(seq, i, 22) * 0.45;
            let dur = 2.0 + unit_hash(seq, i, 23) * 1.4;
            let w = 4.0 + unit_hash(seq, i, 24) * 9.0;
            let h = 48.0 + unit_hash(seq, i, 25) * 130.0;
            let style = format!(
                "left:{left:.1}%;top:-10px;width:{w:.1}px;height:{h:.0}px;\
                 border-radius:0 0 9999px 9999px;\
                 background:linear-gradient(180deg, rgba(127,29,29,0.95) 0%, rgba(185,28,28,0.9) 65%, rgba(220,38,38,0.95) 100%);\
                 box-shadow:0 4px 12px rgba(153,27,27,0.45);\
                 --fx-delay:{delay:.2}s;--fx-dur:{dur:.2}s;"
            );
            view! {
                <span class="fx-blood-drip absolute block" style=style />
            }
        })
        .collect_view();

    // Organic splatter blobs biased toward the outer edges so prose stays readable.
    let splats = (0..splat_count)
        .map(|i| {
            let edge_pick = i % 4;
            let (left, top) = match edge_pick {
                0 => (unit_hash(seq, i, 31) * 24.0, unit_hash(seq, i, 32) * 84.0 + 4.0),
                1 => (
                    74.0 + unit_hash(seq, i, 31) * 24.0,
                    unit_hash(seq, i, 32) * 84.0 + 4.0,
                ),
                2 => (unit_hash(seq, i, 31) * 90.0 + 4.0, unit_hash(seq, i, 32) * 22.0),
                _ => (
                    unit_hash(seq, i, 31) * 90.0 + 4.0,
                    76.0 + unit_hash(seq, i, 32) * 20.0,
                ),
            };
            let size = 34.0 + unit_hash(seq, i, 33) * 58.0;
            let delay = unit_hash(seq, i, 34) * 0.25;
            let dur = 2.6 + unit_hash(seq, i, 35) * 0.9;
            let style = format!(
                "left:{left:.1}%;top:{top:.1}%;width:{size:.0}px;height:{size:.0}px;\
                 color:rgba(153,27,27,0.85);\
                 filter:drop-shadow(0 2px 10px rgba(127,29,29,0.5));\
                 --fx-delay:{delay:.2}s;--fx-dur:{dur:.2}s;"
            );
            view! {
                <svg class="fx-blood-splat absolute" style=style viewBox="0 0 100 100" fill="currentColor">
                    <path d="M50 18c8 0 14 7 18 13 6 2 15 4 16 11 1 7-6 12-9 17 2 7 5 16-1 20-6 4-13-2-19-3-6 2-12 10-19 7-7-3-7-12-10-18-5-5-13-9-11-16 2-7 11-8 16-12 5-6 11-19 19-19z"/>
                    <circle cx="84" cy="24" r="6"/>
                    <circle cx="18" cy="76" r="5"/>
                    <circle cx="76" cy="84" r="4"/>
                </svg>
            }
        })
        .collect_view();

    let vignette_style = format!(
        "background:radial-gradient(ellipse at center, transparent 34%, rgba(127,29,29,{vignette_alpha:.2}) 84%, rgba(69,10,10,0.92) 100%);"
    );

    view! {
        <div class="fx-blood-vignette absolute inset-0" style=vignette_style />
        {drips}
        {splats}
    }
    .into_any()
}

fn render_shake_pulse(intensity: &str) -> AnyView {
    let alpha = match intensity {
        "subtle" => 0.14,
        "dramatic" => 0.34,
        _ => 0.22,
    };
    let style = format!("box-shadow: inset 0 0 60px rgba(245,158,11,{alpha:.2});--fx-dur:0.9s;");
    view! {
        <div class="fx-blood-vignette absolute inset-0" style=style />
    }
    .into_any()
}

fn render_flash(intensity: &str) -> AnyView {
    let show_bolt = intensity != "subtle";
    view! {
        <div
            class="fx-flash absolute inset-0"
            style="background:radial-gradient(circle at 50% 20%, rgba(255,255,255,0.92) 0%, rgba(186,230,253,0.55) 45%, rgba(14,165,233,0.18) 100%);"
        />
        {show_bolt.then(|| view! {
            <svg
                class="fx-flash absolute left-1/2 top-0 h-[55vh] w-48 -translate-x-1/2 text-white drop-shadow-[0_0_24px_rgba(56,189,248,0.95)]"
                viewBox="0 0 120 300"
                fill="none"
                stroke="currentColor"
                stroke-width="4"
                stroke-linecap="round"
                stroke-linejoin="round"
            >
                <polyline points="68,0 44,88 72,96 36,192 62,198 28,295" />
            </svg>
        })}
    }
    .into_any()
}

fn render_sparks(seq: u64, intensity: &str) -> AnyView {
    const COLORS: &[&str] = &["#fbbf24", "#f59e0b", "#fb923c", "#fde68a", "#ef4444"];
    let count = particle_count(intensity, 20, 36, 56);
    let items = (0..count)
        .map(|i| {
            let left = unit_hash(seq, i, 41) * 96.0 + 2.0;
            let delay = unit_hash(seq, i, 42) * 0.9;
            let dur = 1.6 + unit_hash(seq, i, 43) * 1.4;
            let drift = (unit_hash(seq, i, 44) - 0.5) * 120.0;
            let size = 3.0 + unit_hash(seq, i, 45) * 5.0;
            let color = COLORS[i % COLORS.len()];
            let style = format!(
                "left:{left:.1}%;bottom:-8px;width:{size:.1}px;height:{size:.1}px;\
                 border-radius:9999px;background:{color};\
                 box-shadow:0 0 10px 2px {color};\
                 --fx-delay:{delay:.2}s;--fx-dur:{dur:.2}s;--fx-drift:{drift:.0}px;"
            );
            view! {
                <span class="fx-spark absolute block" style=style />
            }
        })
        .collect_view();

    view! {
        <div
            class="fx-blood-vignette absolute inset-0"
            style="background:radial-gradient(ellipse at 50% 100%, rgba(245,158,11,0.24) 0%, transparent 58%);"
        />
        {items}
    }
    .into_any()
}

fn render_snow(seq: u64, intensity: &str) -> AnyView {
    let count = particle_count(intensity, 22, 38, 60);
    let items = (0..count)
        .map(|i| {
            let left = unit_hash(seq, i, 51) * 98.0 + 1.0;
            let delay = unit_hash(seq, i, 52) * 1.2;
            let dur = 2.6 + unit_hash(seq, i, 53) * 1.5;
            let drift = (unit_hash(seq, i, 54) - 0.35) * 100.0;
            let size = 4.0 + unit_hash(seq, i, 55) * 7.0;
            let blur = if i % 3 == 0 {
                "filter:blur(1.5px);"
            } else {
                ""
            };
            let style = format!(
                "left:{left:.1}%;top:-12px;width:{size:.1}px;height:{size:.1}px;\
                 border-radius:9999px;background:rgba(241,245,249,0.92);\
                 box-shadow:0 0 8px rgba(186,230,253,0.85);{blur}\
                 --fx-delay:{delay:.2}s;--fx-dur:{dur:.2}s;--fx-drift:{drift:.0}px;"
            );
            view! {
                <span class="fx-snow absolute block" style=style />
            }
        })
        .collect_view();

    view! {
        <div
            class="fx-blood-vignette absolute inset-0"
            style="background:radial-gradient(ellipse at center, transparent 48%, rgba(186,230,253,0.22) 100%);--fx-dur:3.8s;"
        />
        {items}
    }
    .into_any()
}

fn render_rain(seq: u64, intensity: &str) -> AnyView {
    let count = particle_count(intensity, 26, 46, 72);
    let items = (0..count)
        .map(|i| {
            let left = unit_hash(seq, i, 61) * 112.0;
            let delay = unit_hash(seq, i, 62) * 0.9;
            let dur = 0.65 + unit_hash(seq, i, 63) * 0.45;
            let h = 24.0 + unit_hash(seq, i, 64) * 32.0;
            let style = format!(
                "left:{left:.1}%;top:-40px;width:1.5px;height:{h:.0}px;\
                 background:linear-gradient(180deg, transparent 0%, rgba(125,211,252,0.75) 100%);\
                 --fx-delay:{delay:.2}s;--fx-dur:{dur:.2}s;"
            );
            view! {
                <span class="fx-rain absolute block" style=style />
            }
        })
        .collect_view();

    view! {
        <div
            class="fx-blood-vignette absolute inset-0"
            style="background:linear-gradient(180deg, rgba(15,23,42,0.28) 0%, rgba(30,58,138,0.16) 100%);--fx-dur:3.2s;"
        />
        {items}
    }
    .into_any()
}

fn render_vibrate_rings(intensity: &str) -> AnyView {
    let rings = particle_count(intensity, 2, 3, 4);
    let items = (0..rings)
        .map(|i| {
            let delay = (i as f64) * 0.18;
            let style = format!("--fx-delay:{delay:.2}s;");
            view! {
                <span
                    class="fx-vibrate-ring absolute left-1/2 top-1/2 h-24 w-24 -translate-x-1/2 -translate-y-1/2 rounded-full border-2 border-primary/70 shadow-[0_0_24px_hsl(var(--primary)/0.35)]"
                    style=style
                />
            }
        })
        .collect_view();

    view! { <>{items}</> }.into_any()
}
