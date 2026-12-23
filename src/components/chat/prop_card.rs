//! Rich, XSS-safe visual renderers for model-invoked Props inside the chat
//! window (and for live previews inside `/props`).

use crate::components::chat::stage_effects::{
    effect_label, normalize_effect, normalize_intensity, use_stage_effects,
};
use crate::components::chat::svg_canvas::{SvgCanvasCard, SAMPLE_CANVAS_SVG};
use crate::models::prop::{
    PropAccent, PropCall, PropParam, PropParamKind, PropStyle, PropTemplate,
};
use leptos::callback::Callable;
use leptos::prelude::*;
use uuid::Uuid;

pub struct AccentClasses {
    pub border: &'static str,
    pub bg: &'static str,
    pub badge: &'static str,
    pub text: &'static str,
    pub bar: &'static str,
    pub glow: &'static str,
    pub gradient: &'static str,
    pub stripe: &'static str,
}

pub fn accent_classes(accent: PropAccent) -> AccentClasses {
    match accent {
        PropAccent::Cyan => AccentClasses {
            border: "border-cyan-500/25",
            bg: "bg-card",
            badge: "bg-cyan-500/12 text-cyan-700 dark:text-cyan-300 border-cyan-500/25",
            text: "text-cyan-700 dark:text-cyan-300",
            bar: "bg-gradient-to-r from-cyan-500 to-sky-400",
            glow: "from-cyan-500/14 via-cyan-500/[0.03] to-transparent",
            gradient: "from-cyan-500 to-blue-600",
            stripe: "bg-gradient-to-r from-cyan-500 via-sky-400 to-blue-500",
        },
        PropAccent::Amber => AccentClasses {
            border: "border-amber-500/25",
            bg: "bg-card",
            badge: "bg-amber-500/12 text-amber-800 dark:text-amber-300 border-amber-500/25",
            text: "text-amber-700 dark:text-amber-300",
            bar: "bg-gradient-to-r from-amber-500 to-yellow-400",
            glow: "from-amber-500/14 via-amber-500/[0.03] to-transparent",
            gradient: "from-amber-500 to-orange-600",
            stripe: "bg-gradient-to-r from-amber-500 via-orange-400 to-yellow-500",
        },
        PropAccent::Emerald => AccentClasses {
            border: "border-emerald-500/25",
            bg: "bg-card",
            badge: "bg-emerald-500/12 text-emerald-800 dark:text-emerald-300 border-emerald-500/25",
            text: "text-emerald-700 dark:text-emerald-300",
            bar: "bg-gradient-to-r from-emerald-500 to-teal-400",
            glow: "from-emerald-500/14 via-emerald-500/[0.03] to-transparent",
            gradient: "from-emerald-500 to-teal-600",
            stripe: "bg-gradient-to-r from-emerald-500 via-teal-400 to-cyan-500",
        },
        PropAccent::Rose => AccentClasses {
            border: "border-rose-500/25",
            bg: "bg-card",
            badge: "bg-rose-500/12 text-rose-800 dark:text-rose-300 border-rose-500/25",
            text: "text-rose-700 dark:text-rose-300",
            bar: "bg-gradient-to-r from-rose-500 to-pink-400",
            glow: "from-rose-500/14 via-rose-500/[0.03] to-transparent",
            gradient: "from-rose-500 to-pink-600",
            stripe: "bg-gradient-to-r from-rose-500 via-pink-500 to-fuchsia-500",
        },
        PropAccent::Violet => AccentClasses {
            border: "border-violet-500/25",
            bg: "bg-card",
            badge: "bg-violet-500/12 text-violet-800 dark:text-violet-300 border-violet-500/25",
            text: "text-violet-700 dark:text-violet-300",
            bar: "bg-gradient-to-r from-violet-500 to-purple-400",
            glow: "from-violet-500/14 via-violet-500/[0.03] to-transparent",
            gradient: "from-violet-500 to-indigo-600",
            stripe: "bg-gradient-to-r from-violet-500 via-purple-500 to-indigo-500",
        },
        PropAccent::Slate => AccentClasses {
            border: "border-border",
            bg: "bg-card",
            badge: "bg-muted text-foreground border-border",
            text: "text-foreground",
            bar: "bg-foreground/75",
            glow: "from-foreground/6 via-transparent to-transparent",
            gradient: "from-slate-500 to-slate-700",
            stripe: "bg-gradient-to-r from-slate-400 via-slate-500 to-slate-600",
        },
    }
}

/// Curated crisp inline SVG icons for Props.
pub fn prop_icon(icon: &str, size: u32) -> AnyView {
    let s = size.to_string();
    match icon {
        "map" => view! {
            <svg xmlns="http://www.w3.org/2000/svg" width=s.clone() height=s viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
                <polygon points="3 6 9 3 15 6 21 3 21 18 15 21 9 18 3 21"/>
                <line x1="9" x2="9" y1="3" y2="18"/>
                <line x1="15" x2="15" y1="6" y2="21"/>
            </svg>
        }.into_any(),
        "dice" => view! {
            <svg xmlns="http://www.w3.org/2000/svg" width=s.clone() height=s viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
                <rect width="18" height="18" x="3" y="3" rx="3" ry="3"/>
                <path d="M16 8h.01"/><path d="M12 12h.01"/><path d="M8 16h.01"/>
                <path d="M8 8h.01"/><path d="M16 16h.01"/>
            </svg>
        }.into_any(),
        "heart" => view! {
            <svg xmlns="http://www.w3.org/2000/svg" width=s.clone() height=s viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
                <path d="M19 14c1.49-1.46 3-3.21 3-5.5A5.5 5.5 0 0 0 16.5 3c-1.76 0-3 .5-4.5 2-1.5-1.5-2.74-2-4.5-2A5.5 5.5 0 0 0 2 8.5c0 2.3 1.5 4.05 3 5.5l7 7Z"/>
            </svg>
        }.into_any(),
        "compass" => view! {
            <svg xmlns="http://www.w3.org/2000/svg" width=s.clone() height=s viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
                <circle cx="12" cy="12" r="10"/>
                <polygon points="16.24 7.76 14.12 14.12 7.76 16.24 9.88 9.88 16.24 7.76"/>
            </svg>
        }.into_any(),
        "scroll" => view! {
            <svg xmlns="http://www.w3.org/2000/svg" width=s.clone() height=s viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
                <path d="M8 21h12a2 2 0 0 0 2-2v-2H10v2a2 2 0 1 1-4 0V5a2 2 0 1 0-4 0v3h4"/>
                <path d="M19 17V5a2 2 0 0 0-2-2H4"/>
            </svg>
        }.into_any(),
        "terminal" => view! {
            <svg xmlns="http://www.w3.org/2000/svg" width=s.clone() height=s viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
                <polyline points="4 17 10 11 4 5"/>
                <line x1="12" x2="20" y1="19" y2="19"/>
            </svg>
        }.into_any(),
        "shield" => view! {
            <svg xmlns="http://www.w3.org/2000/svg" width=s.clone() height=s viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
                <path d="M20 13c0 5-3.5 7.5-7.66 8.95a1 1 0 0 1-.67-.01C7.5 20.5 4 18 4 13V6a1 1 0 0 1 1-1c2 0 4.5-1.2 6.24-2.72a1.17 1.17 0 0 1 1.52 0C14.51 3.81 17 5 19 5a1 1 0 0 1 1 1z"/>
            </svg>
        }.into_any(),
        "flame" => view! {
            <svg xmlns="http://www.w3.org/2000/svg" width=s.clone() height=s viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
                <path d="M8.5 14.5A2.5 2.5 0 0 0 11 12c0-1.38-.5-2-1-3-1.072-2.143-.224-4.054 2-6 .5 2.5 2 4.9 4 6.5 2 1.6 3 3.5 3 5.5a7 7 0 1 1-14 0c0-1.153.433-2.294 1-3a2.5 2.5 0 0 0 2.5 2.5z"/>
            </svg>
        }.into_any(),
        "star" => view! {
            <svg xmlns="http://www.w3.org/2000/svg" width=s.clone() height=s viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
                <polygon points="12 2 15.09 8.26 22 9.27 17 14.14 18.18 21.02 12 17.77 5.82 21.02 7 14.14 2 9.27 8.91 8.26 12 2"/>
            </svg>
        }.into_any(),
        "gem" => view! {
            <svg xmlns="http://www.w3.org/2000/svg" width=s.clone() height=s viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
                <path d="M6 3h12l4 6-10 13L2 9Z"/>
                <path d="M11 3 8 9l4 13 4-13-3-6"/>
                <path d="M2 9h20"/>
            </svg>
        }.into_any(),
        "eye" => view! {
            <svg xmlns="http://www.w3.org/2000/svg" width=s.clone() height=s viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
                <path d="M2 12s3-7 10-7 10 7 10 7-3 7-10 7-10-7-10-7Z"/>
                <circle cx="12" cy="12" r="3"/>
            </svg>
        }.into_any(),
        "zap" => view! {
            <svg xmlns="http://www.w3.org/2000/svg" width=s.clone() height=s viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
                <polygon points="13 2 3 14 12 14 11 22 21 10 12 10 13 2"/>
            </svg>
        }.into_any(),
        "palette" => view! {
            <svg xmlns="http://www.w3.org/2000/svg" width=s.clone() height=s viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
                <circle cx="13.5" cy="6.5" r=".5" fill="currentColor"/>
                <circle cx="17.5" cy="10.5" r=".5" fill="currentColor"/>
                <circle cx="8.5" cy="7.5" r=".5" fill="currentColor"/>
                <circle cx="6.5" cy="12.5" r=".5" fill="currentColor"/>
                <path d="M12 2C6.5 2 2 6.5 2 12s4.5 10 10 10c.926 0 1.648-.746 1.648-1.688 0-.437-.18-.835-.437-1.125-.29-.289-.438-.652-.438-1.125a1.64 1.64 0 0 1 1.668-1.668h1.996c3.051 0 5.555-2.503 5.555-5.554C21.965 6.012 17.461 2 12 2z"/>
            </svg>
        }.into_any(),
        _ => view! {
            <svg xmlns="http://www.w3.org/2000/svg" width=s.clone() height=s viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
                <path d="m12 3-1.912 5.813a2 2 0 0 1-1.275 1.275L3 12l5.813 1.912a2 2 0 0 1 1.275 1.275L12 21l1.912-5.813a2 2 0 0 1 1.275-1.275L21 12l-5.813-1.912a2 2 0 0 1-1.275-1.275L12 3Z"/>
            </svg>
        }.into_any(),
    }
}

fn str_field(val: &serde_json::Value, key: &str) -> Option<String> {
    val.get(key)
        .and_then(|v| v.as_str())
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
}

fn num_field(val: &serde_json::Value, key: &str) -> Option<f64> {
    val.get(key).and_then(|v| v.as_f64())
}

fn list_field(val: &serde_json::Value, key: &str) -> Vec<String> {
    val.get(key)
        .and_then(|v| v.as_array())
        .map(|arr| {
            arr.iter()
                .filter_map(|item| item.as_str().map(str::trim))
                .filter(|s| !s.is_empty())
                .map(str::to_string)
                .collect()
        })
        .unwrap_or_default()
}

fn humanize_key(key: &str) -> String {
    let mut chars = key.replace('_', " ").chars().collect::<Vec<_>>();
    if let Some(first) = chars.first_mut() {
        *first = first.to_ascii_uppercase();
    }
    chars.into_iter().collect()
}

#[component]
pub fn PropCard(
    call: PropCall,
    /// When true and `on_select_choice` is provided, `Choices` buttons are
    /// clickable and send the chosen option as the user's next turn.
    #[prop(optional, into)]
    interactive: Signal<bool>,
    #[prop(default = None)] on_select_choice: Option<Callback<String>>,
) -> impl IntoView {
    match call.style.template {
        PropTemplate::Scene => render_scene(&call),
        PropTemplate::Dice => render_dice(&call),
        PropTemplate::Status => render_status(&call),
        PropTemplate::Choices => render_choices(&call, interactive, on_select_choice),
        PropTemplate::Artifact => render_artifact(&call),
        PropTemplate::Effect => render_effect(&call),
        PropTemplate::Canvas => render_canvas(&call),
        PropTemplate::Banner => render_banner(&call),
        PropTemplate::Terminal => render_terminal(&call),
        PropTemplate::Meters => render_meters(&call),
        PropTemplate::Card => render_generic_card(&call),
    }
}

fn render_scene(call: &PropCall) -> AnyView {
    let acc = accent_classes(call.style.accent);
    let location = str_field(&call.arguments, "location").unwrap_or_else(|| call.prop_name.clone());
    let time = str_field(&call.arguments, "time_of_day");
    let weather = str_field(&call.arguments, "weather");
    let mood = str_field(&call.arguments, "mood");
    let summary = str_field(&call.arguments, "summary");

    let meta_parts: Vec<String> = [time, weather].into_iter().flatten().collect();
    let meta_line = (!meta_parts.is_empty()).then(|| meta_parts.join(" · "));

    view! {
        <div class=format!(
            "relative overflow-hidden rounded-2xl border {} {} shadow-sm animate-fade-in",
            acc.border, acc.bg
        )>
            <div class=format!("h-1 w-full {}", acc.stripe) />
            <div class=format!("bg-gradient-to-br {} px-3.5 py-3 sm:px-4 sm:py-3.5", acc.glow)>
                <div class="flex items-start justify-between gap-3">
                    <div class="flex min-w-0 items-center gap-3">
                        <span class=format!(
                            "inline-flex h-9 w-9 shrink-0 items-center justify-center rounded-xl bg-gradient-to-br {} text-white shadow-xs",
                            acc.gradient
                        )>
                            {prop_icon(&call.style.icon, 16)}
                        </span>
                        <div class="min-w-0">
                            <p class="text-[10px] font-semibold uppercase tracking-[0.14em] text-muted-foreground">
                                "Scene"
                            </p>
                            <p class="break-words text-sm font-bold leading-snug tracking-tight text-foreground sm:text-[15px]">
                                {location}
                            </p>
                            {meta_line.map(|meta| view! {
                                <p class="mt-0.5 text-[11px] font-medium text-muted-foreground">{meta}</p>
                            })}
                        </div>
                    </div>
                    {mood.map(|m| view! {
                        <span class=format!(
                            "shrink-0 rounded-full border px-2.5 py-0.5 text-[10px] font-semibold capitalize tracking-wide {}",
                            acc.badge
                        )>
                            {m}
                        </span>
                    })}
                </div>
                {summary.map(|s| view! {
                    <p class="mt-3 border-l-2 border-primary/40 pl-3 text-xs italic leading-relaxed text-muted-foreground">
                        {s}
                    </p>
                })}
            </div>
        </div>
    }
    .into_any()
}

fn render_dice(call: &PropCall) -> AnyView {
    let acc = accent_classes(call.style.accent);
    let reason = str_field(&call.arguments, "reason").unwrap_or_else(|| "Dice Check".to_string());
    let expression = str_field(&call.result, "expression")
        .or_else(|| str_field(&call.arguments, "expression"))
        .unwrap_or_else(|| "1d20".to_string());
    let total = call
        .result
        .get("total")
        .and_then(|v| v.as_i64())
        .unwrap_or(0);
    let modifier = call
        .result
        .get("modifier")
        .and_then(|v| v.as_i64())
        .unwrap_or(0);
    let dc = call
        .result
        .get("dc")
        .and_then(|v| v.as_i64())
        .or_else(|| call.arguments.get("dc").and_then(|v| v.as_i64()));
    let success = call.result.get("success").and_then(|v| v.as_bool());
    let nat20 = call
        .result
        .get("natural_20")
        .and_then(|v| v.as_bool())
        .unwrap_or(false);
    let nat1 = call
        .result
        .get("natural_1")
        .and_then(|v| v.as_bool())
        .unwrap_or(false);
    let rolls: Vec<i64> = call
        .result
        .get("rolls")
        .and_then(|v| v.as_array())
        .map(|arr| arr.iter().filter_map(|n| n.as_i64()).collect())
        .unwrap_or_default();

    let (outcome_badge, total_ring) = if nat20 {
        (
            Some((
                "NAT 20!",
                "bg-amber-500/18 text-amber-700 dark:text-amber-300 border-amber-500/40",
            )),
            "border-amber-500/50 bg-amber-500/10 text-amber-700 dark:text-amber-300 ring-2 ring-amber-400/25",
        )
    } else if nat1 {
        (
            Some((
                "NAT 1",
                "bg-rose-500/18 text-rose-700 dark:text-rose-300 border-rose-500/40",
            )),
            "border-rose-500/50 bg-rose-500/10 text-rose-700 dark:text-rose-300 ring-2 ring-rose-500/25",
        )
    } else {
        match success {
            Some(true) => (
                Some((
                    "SUCCESS",
                    "bg-emerald-500/15 text-emerald-700 dark:text-emerald-300 border-emerald-500/35",
                )),
                "border-emerald-500/40 bg-emerald-500/10 text-emerald-700 dark:text-emerald-300",
            ),
            Some(false) => (
                Some((
                    "FAILED",
                    "bg-rose-500/15 text-rose-700 dark:text-rose-300 border-rose-500/35",
                )),
                "border-rose-500/40 bg-rose-500/10 text-rose-700 dark:text-rose-300",
            ),
            None => (None, "border-amber-500/35 bg-background text-foreground"),
        }
    };

    view! {
        <div class=format!(
            "overflow-hidden rounded-2xl border {} {} shadow-sm animate-scale-in",
            acc.border, acc.bg
        )>
            <div class=format!("bg-gradient-to-r {} px-3.5 py-3 sm:px-4", acc.glow)>
                <div class="flex items-center justify-between gap-3">
                    <div class="flex min-w-0 flex-1 items-center gap-3">
                        <span class=format!(
                            "inline-flex h-9 w-9 shrink-0 items-center justify-center rounded-xl bg-gradient-to-br {} text-white shadow-xs",
                            acc.gradient
                        )>
                            {prop_icon(&call.style.icon, 17)}
                        </span>
                        <div class="min-w-0">
                            <div class="flex flex-wrap items-center gap-1.5">
                                <p class="break-words text-sm font-bold leading-snug text-foreground">{reason}</p>
                                {outcome_badge.map(|(label, cls)| view! {
                                    <span class=format!("rounded-full border px-2 py-0.5 text-[10px] font-bold tracking-wider {}", cls)>
                                        {label}
                                    </span>
                                })}
                            </div>
                            <div class="mt-1 flex flex-wrap items-center gap-1.5 text-[11px] text-muted-foreground">
                                <span class="rounded-md bg-muted/70 px-1.5 py-0.5 font-mono text-[10px] font-semibold text-foreground/85">
                                    {expression}
                                </span>
                                {(!rolls.is_empty()).then(|| view! {
                                    <span class="inline-flex flex-wrap items-center gap-1">
                                        {rolls.into_iter().map(|r| view! {
                                            <span class="inline-flex min-w-5 items-center justify-center rounded-md border border-border bg-background px-1.5 py-0.5 font-mono text-[11px] font-bold text-foreground shadow-2xs">
                                                {r}
                                            </span>
                                        }).collect_view()}
                                        {(modifier != 0).then(|| view! {
                                            <span class="font-mono font-semibold text-foreground/80">
                                                {if modifier > 0 { format!("+{modifier}") } else { modifier.to_string() }}
                                            </span>
                                        })}
                                    </span>
                                })}
                                {dc.map(|target| view! {
                                    <span class="text-[11px] text-muted-foreground">{format!("· DC {target}")}</span>
                                })}
                            </div>
                        </div>
                    </div>

                    <div class=format!(
                        "flex h-12 min-w-12 shrink-0 flex-col items-center justify-center rounded-xl border px-2.5 shadow-xs {}",
                        total_ring
                    )>
                        <span class="font-mono text-xl font-extrabold leading-none tabular-nums">{total}</span>
                        <span class="mt-0.5 text-[9px] font-semibold uppercase tracking-widest opacity-70">"Roll"</span>
                    </div>
                </div>
            </div>
        </div>
    }
    .into_any()
}

fn render_status(call: &PropCall) -> AnyView {
    let acc = accent_classes(call.style.accent);
    let subject = str_field(&call.arguments, "subject").unwrap_or_else(|| call.prop_name.clone());
    let mood = str_field(&call.arguments, "mood");
    let health = num_field(&call.arguments, "health").map(|v| v.clamp(0.0, 100.0));
    let affinity = num_field(&call.arguments, "affinity").map(|v| v.clamp(0.0, 100.0));
    let objective = str_field(&call.arguments, "objective");
    let items = list_field(&call.arguments, "items");

    view! {
        <div class=format!(
            "overflow-hidden rounded-2xl border {} {} shadow-sm animate-fade-in",
            acc.border, acc.bg
        )>
            <div class=format!("bg-gradient-to-r {} px-3.5 py-3 sm:px-4", acc.glow)>
                <div class="flex items-center justify-between gap-2">
                    <div class="flex min-w-0 items-center gap-2.5">
                        <span class=format!(
                            "inline-flex h-7 w-7 shrink-0 items-center justify-center rounded-lg bg-gradient-to-br {} text-white shadow-2xs",
                            acc.gradient
                        )>
                            {prop_icon(&call.style.icon, 14)}
                        </span>
                        <span class="truncate text-xs font-bold uppercase tracking-wider text-foreground">
                            {subject}
                        </span>
                    </div>
                    {mood.map(|m| view! {
                        <span class=format!("shrink-0 rounded-full border px-2.5 py-0.5 text-[11px] font-semibold {}", acc.badge)>
                            {m}
                        </span>
                    })}
                </div>

                {(health.is_some() || affinity.is_some()).then(|| view! {
                    <div class="mt-3 grid grid-cols-2 gap-3">
                        {health.map(|h| view! {
                            <div class="rounded-xl border border-border/70 bg-background/70 px-2.5 py-2">
                                <div class="mb-1.5 flex items-center justify-between text-[11px]">
                                    <span class="font-medium text-muted-foreground">"Health"</span>
                                    <span class="font-mono font-bold text-emerald-600 dark:text-emerald-400 tabular-nums">
                                        {format!("{}%", h.round() as i64)}
                                    </span>
                                </div>
                                <div class="h-2 w-full overflow-hidden rounded-full bg-muted">
                                    <div
                                        class="h-full rounded-full bg-gradient-to-r from-emerald-500 to-teal-400 transition-all"
                                        style=format!("width: {}%", h.round())
                                    />
                                </div>
                            </div>
                        })}
                        {affinity.map(|a| view! {
                            <div class="rounded-xl border border-border/70 bg-background/70 px-2.5 py-2">
                                <div class="mb-1.5 flex items-center justify-between text-[11px]">
                                    <span class="font-medium text-muted-foreground">"Affinity"</span>
                                    <span class="font-mono font-bold text-rose-600 dark:text-rose-400 tabular-nums">
                                        {format!("{}%", a.round() as i64)}
                                    </span>
                                </div>
                                <div class="h-2 w-full overflow-hidden rounded-full bg-muted">
                                    <div
                                        class="h-full rounded-full bg-gradient-to-r from-rose-500 to-pink-400 transition-all"
                                        style=format!("width: {}%", a.round())
                                    />
                                </div>
                            </div>
                        })}
                    </div>
                })}

                {objective.map(|obj| view! {
                    <div class="mt-2.5 rounded-xl border border-border/60 bg-background/60 px-3 py-2 text-xs text-foreground/90">
                        <span class="text-[10px] font-bold uppercase tracking-wider text-muted-foreground">"Objective"</span>
                        <p class="mt-0.5 break-words leading-relaxed">{obj}</p>
                    </div>
                })}

                {(!items.is_empty()).then(|| view! {
                    <div class="mt-2.5 flex flex-wrap gap-1.5">
                        {items.into_iter().map(|item| view! {
                            <span class="inline-flex items-center rounded-lg border border-border/80 bg-background px-2 py-0.5 text-[11px] font-medium text-foreground/90 shadow-2xs">
                                {item}
                            </span>
                        }).collect_view()}
                    </div>
                })}
            </div>
        </div>
    }
    .into_any()
}

fn render_choices(
    call: &PropCall,
    interactive: Signal<bool>,
    on_select_choice: Option<Callback<String>>,
) -> AnyView {
    let acc = accent_classes(call.style.accent);
    let prompt = str_field(&call.arguments, "prompt").unwrap_or_else(|| "What do you do?".into());
    let choices = list_field(&call.arguments, "choices");

    view! {
        <div class=format!(
            "overflow-hidden rounded-2xl border {} {} shadow-sm animate-fade-in",
            acc.border, acc.bg
        )>
            <div class=format!("bg-gradient-to-r {} px-3.5 py-3 sm:px-4", acc.glow)>
                <div class="mb-2.5 flex items-center gap-2">
                    <span class=format!(
                        "inline-flex h-6 w-6 shrink-0 items-center justify-center rounded-lg bg-gradient-to-br {} text-white shadow-2xs",
                        acc.gradient
                    )>
                        {prop_icon(&call.style.icon, 13)}
                    </span>
                    <p class="text-xs font-bold tracking-tight text-foreground">{prompt}</p>
                </div>
                <div class="flex flex-col gap-1.5">
                    {choices.into_iter().enumerate().map(|(idx, choice)| {
                        let text_for_click = choice.clone();
                        let can_click = move || interactive.get() && on_select_choice.is_some();
                        view! {
                            <button
                                type="button"
                                disabled=move || !can_click()
                                class=move || {
                                    if can_click() {
                                        "group/choice flex min-h-10 w-full items-center justify-between gap-2.5 rounded-xl border border-border/90 bg-background/90 px-3 py-2 text-left text-xs font-medium text-foreground shadow-2xs transition-all hover:border-primary/50 hover:bg-primary/[0.08] hover:text-primary active:scale-[0.99] focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring"
                                    } else {
                                        "flex min-h-9 w-full items-center justify-between gap-2.5 rounded-xl border border-border/50 bg-muted/35 px-3 py-2 text-left text-xs text-muted-foreground cursor-default"
                                    }
                                }
                                on:click=move |_| {
                                    if can_click() {
                                        if let Some(cb) = on_select_choice {
                                            cb.run(text_for_click.clone());
                                        }
                                    }
                                }
                            >
                                <span class="flex min-w-0 items-center gap-2.5">
                                    <span class="inline-flex h-5 w-5 shrink-0 items-center justify-center rounded-md border border-border/80 bg-muted/60 font-mono text-[10px] font-bold text-muted-foreground group-hover/choice:border-primary/40 group-hover/choice:bg-primary/15 group-hover/choice:text-primary">
                                        {idx + 1}
                                    </span>
                                    <span class="break-words leading-snug">{choice}</span>
                                </span>
                                <svg xmlns="http://www.w3.org/2000/svg" width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" class="shrink-0 opacity-50 transition-transform group-hover/choice:translate-x-0.5 group-hover/choice:opacity-100" aria-hidden="true">
                                    <path d="M5 12h14"/><path d="m12 5 7 7-7 7"/>
                                </svg>
                            </button>
                        }
                    }).collect_view()}
                </div>
            </div>
        </div>
    }
    .into_any()
}

fn render_artifact(call: &PropCall) -> AnyView {
    let title = str_field(&call.arguments, "title").unwrap_or_else(|| call.prop_name.clone());
    let kind = str_field(&call.arguments, "kind")
        .unwrap_or_else(|| "note".to_string())
        .to_lowercase();
    let body = str_field(&call.arguments, "body").unwrap_or_default();
    let author = str_field(&call.arguments, "author");

    match kind.as_str() {
        "terminal" => view! {
            <div class="overflow-hidden rounded-2xl border border-cyan-500/35 bg-[#070d17] text-cyan-100 shadow-md animate-fade-in">
                <div class="flex items-center justify-between gap-2 border-b border-cyan-500/20 bg-cyan-500/10 px-3.5 py-2">
                    <div class="flex min-w-0 items-center gap-2">
                        <span class="flex items-center gap-1" aria-hidden="true">
                            <span class="h-2 w-2 rounded-full bg-rose-400/80" />
                            <span class="h-2 w-2 rounded-full bg-amber-400/80" />
                            <span class="h-2 w-2 rounded-full bg-emerald-400/90" />
                        </span>
                        <span class="truncate font-mono text-xs font-semibold tracking-wide text-cyan-200">{title}</span>
                    </div>
                    {author.map(|a| view! {
                        <span class="shrink-0 font-mono text-[10px] text-cyan-300/70">{a}</span>
                    })}
                </div>
                <pre class="whitespace-pre-wrap break-words px-4 py-3 font-mono text-xs leading-relaxed text-cyan-100/95">{body}</pre>
            </div>
        }
        .into_any(),
        "dossier" => view! {
            <div class="overflow-hidden rounded-2xl border border-amber-500/35 bg-card shadow-sm animate-fade-in">
                <div class="h-1 w-full bg-gradient-to-r from-rose-600 via-amber-500 to-rose-600" />
                <div class="bg-amber-500/[0.05] px-4 py-3.5">
                    <div class="flex items-center justify-between gap-2 border-b border-amber-500/25 pb-2.5">
                        <div class="flex min-w-0 items-center gap-2">
                            <span class="text-amber-600 dark:text-amber-400">{prop_icon("eye", 15)}</span>
                            <span class="truncate font-mono text-xs font-bold uppercase tracking-wider text-foreground">{title}</span>
                        </div>
                        <span class="shrink-0 rounded border border-rose-500/45 bg-rose-500/12 px-2 py-0.5 font-mono text-[10px] font-bold uppercase tracking-widest text-rose-600 dark:text-rose-400">
                            "Dossier"
                        </span>
                    </div>
                    <p class="mt-3 whitespace-pre-wrap break-words text-xs leading-relaxed text-foreground/90">{body}</p>
                    {author.map(|a| view! {
                        <p class="mt-2.5 text-right font-mono text-[11px] text-muted-foreground">{format!("— {a}")}</p>
                    })}
                </div>
            </div>
        }
        .into_any(),
        "item" => {
            let acc = accent_classes(call.style.accent);
            view! {
                <div class=format!("overflow-hidden rounded-2xl border {} {} shadow-sm animate-fade-in", acc.border, acc.bg)>
                    <div class=format!("bg-gradient-to-br {} px-4 py-3.5", acc.glow)>
                        <div class="flex items-start gap-3">
                            <span class=format!("inline-flex h-11 w-11 shrink-0 items-center justify-center rounded-xl bg-gradient-to-br {} text-white shadow-sm", acc.gradient)>
                                {prop_icon("gem", 20)}
                            </span>
                            <div class="min-w-0 flex-1">
                                <p class="text-[10px] font-bold uppercase tracking-[0.14em] text-muted-foreground">"Key Item"</p>
                                <p class="text-sm font-bold text-foreground">{title}</p>
                                <p class="mt-1 whitespace-pre-wrap break-words text-xs leading-relaxed text-foreground/85">{body}</p>
                                {author.map(|a| view! {
                                    <p class="mt-1.5 text-[11px] italic text-muted-foreground">{a}</p>
                                })}
                            </div>
                        </div>
                    </div>
                </div>
            }
            .into_any()
        }
        _ => view! {
            <div class="overflow-hidden rounded-2xl border border-amber-500/30 bg-[#fbf6ea] text-amber-950 shadow-sm dark:bg-[#231c12] dark:text-amber-100 animate-fade-in">
                <div class="h-1 w-full bg-gradient-to-r from-amber-600/60 via-amber-400/70 to-amber-600/60" />
                <div class="px-4 py-3.5">
                    <div class="flex items-center gap-2 border-b border-amber-500/20 pb-2">
                        <span class="text-amber-700 dark:text-amber-400">{prop_icon(&call.style.icon, 15)}</span>
                        <p class="font-serif text-sm font-bold tracking-tight">{title}</p>
                    </div>
                    <p class="mt-2.5 whitespace-pre-wrap break-words font-serif text-[13.5px] leading-relaxed opacity-90">{body}</p>
                    {author.map(|a| view! {
                        <p class="mt-3 text-right font-serif text-xs italic opacity-75">{format!("— {a}")}</p>
                    })}
                </div>
            </div>
        }
        .into_any(),
    }
}

fn render_effect(call: &PropCall) -> AnyView {
    let raw_effect = str_field(&call.arguments, "effect")
        .or_else(|| str_field(&call.result, "effect"))
        .unwrap_or_else(|| "confetti".to_string());
    let effect = normalize_effect(&raw_effect);
    let intensity = normalize_intensity(
        &str_field(&call.arguments, "intensity")
            .or_else(|| str_field(&call.result, "intensity"))
            .unwrap_or_else(|| "medium".to_string()),
    );
    let default_vibrate = matches!(effect.as_str(), "vibrate" | "bloodbath" | "shake");
    let vibrate = call
        .arguments
        .get("vibrate")
        .and_then(|v| v.as_bool())
        .or_else(|| call.result.get("vibrate").and_then(|v| v.as_bool()))
        .unwrap_or(default_vibrate);
    let caption = str_field(&call.arguments, "caption");

    let effect_accent = match effect.as_str() {
        "hearts" | "bloodbath" => PropAccent::Rose,
        "sparks" | "shake" => PropAccent::Amber,
        "flash" | "rain" | "snow" | "vibrate" => PropAccent::Cyan,
        "confetti" => PropAccent::Violet,
        _ => call.style.accent,
    };
    let acc = accent_classes(effect_accent);
    let icon_key = match effect.as_str() {
        "hearts" => "heart",
        "bloodbath" | "sparks" => "flame",
        "confetti" => "sparkles",
        "flash" | "shake" | "vibrate" => "zap",
        _ => call.style.icon.as_str(),
    };
    let label = effect_label(&effect);

    let bus = use_stage_effects();
    let fx_for_replay = effect.clone();
    let int_for_replay = intensity.clone();

    view! {
        <div class=format!(
            "overflow-hidden rounded-2xl border {} {} shadow-sm animate-scale-in",
            acc.border, acc.bg
        )>
            <div class=format!("bg-gradient-to-r {} px-3.5 py-2.5 sm:px-4", acc.glow)>
                <div class="flex items-center justify-between gap-2.5">
                    <div class="flex min-w-0 flex-1 items-center gap-3">
                        <span class=format!(
                            "inline-flex h-9 w-9 shrink-0 items-center justify-center rounded-xl bg-gradient-to-br {} text-white shadow-xs",
                            acc.gradient
                        )>
                            {prop_icon(icon_key, 16)}
                        </span>
                        <div class="min-w-0">
                            <div class="flex flex-wrap items-center gap-1.5">
                                <span class="text-xs font-bold tracking-tight text-foreground">{label}</span>
                                <span class=format!("rounded-full border px-2 py-0.5 text-[10px] font-semibold capitalize {}", acc.badge)>
                                    {intensity.clone()}
                                </span>
                                {vibrate.then(|| view! {
                                    <span
                                        class="inline-flex items-center rounded-full border border-border/70 bg-background/80 px-2 py-0.5 text-[10px] font-medium text-muted-foreground"
                                        title="Includes device vibration on supported phones"
                                    >
                                        "Haptic"
                                    </span>
                                })}
                            </div>
                            {caption.map(|c| view! {
                                <p class="mt-0.5 break-words text-xs italic text-muted-foreground">{c}</p>
                            })}
                        </div>
                    </div>
                    <button
                        type="button"
                        class="inline-flex min-h-8! h-8 shrink-0 items-center gap-1.5 rounded-xl border border-border/80 bg-background px-3 text-[11px] font-semibold text-foreground shadow-2xs transition-all hover:border-primary/45 hover:bg-primary/10 hover:text-primary active:scale-[0.97] focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring"
                        title="Replay on-screen effect"
                        on:click=move |_| {
                            if let Some(bus) = bus {
                                bus.trigger(&fx_for_replay, &int_for_replay, vibrate);
                            }
                        }
                    >
                        <svg xmlns="http://www.w3.org/2000/svg" width="11" height="11" viewBox="0 0 24 24" fill="currentColor" aria-hidden="true">
                            <polygon points="6 3 20 12 6 21 6 3"/>
                        </svg>
                        "Play"
                    </button>
                </div>
            </div>
        </div>
    }
    .into_any()
}

fn render_canvas(call: &PropCall) -> AnyView {
    let title = str_field(&call.arguments, "title").unwrap_or_else(|| call.prop_name.clone());
    let svg = str_field(&call.arguments, "svg")
        .or_else(|| str_field(&call.arguments, "markup"))
        .or_else(|| str_field(&call.arguments, "code"))
        .unwrap_or_default();
    let background = str_field(&call.arguments, "background").unwrap_or_else(|| "dark".to_string());
    let animation = str_field(&call.arguments, "animation").unwrap_or_else(|| "reveal".to_string());
    let caption = str_field(&call.arguments, "caption");

    view! {
        <SvgCanvasCard
            title=title
            svg=svg
            background=background
            animation=animation
            caption=caption
            icon=call.style.icon.clone()
        />
    }
    .into_any()
}

fn render_banner(call: &PropCall) -> AnyView {
    let acc = accent_classes(call.style.accent);
    let entries = ordered_entries(&call.arguments);
    let headline = entries
        .first()
        .map(|(_, v)| format_value_inline(v))
        .unwrap_or_else(|| call.prop_name.clone());
    let rest: Vec<_> = entries.into_iter().skip(1).collect();

    view! {
        <div class=format!(
            "overflow-hidden rounded-2xl border {} {} shadow-sm animate-fade-in",
            acc.border, acc.bg
        )>
            <div class=format!("h-1 w-full {}", acc.stripe) />
            <div class=format!("bg-gradient-to-r {} px-4 py-3", acc.glow)>
                <div class="flex items-center gap-3">
                    <span class=format!("inline-flex h-8 w-8 shrink-0 items-center justify-center rounded-xl bg-gradient-to-br {} text-white shadow-xs", acc.gradient)>
                        {prop_icon(&call.style.icon, 15)}
                    </span>
                    <div class="min-w-0">
                        <p class="text-[10px] font-bold uppercase tracking-[0.14em] text-muted-foreground">{call.prop_name.clone()}</p>
                        <p class="break-words text-sm font-bold text-foreground">{headline}</p>
                    </div>
                </div>
                {(!rest.is_empty()).then(|| view! {
                    <div class="mt-2.5 flex flex-wrap gap-1.5 border-t border-border/50 pt-2.5">
                        {rest.into_iter().map(|(k, v)| view! {
                            <span class="rounded-lg border border-border/70 bg-background/80 px-2 py-0.5 text-[11px]">
                                <span class="font-medium text-muted-foreground">{format!("{}: ", humanize_key(&k))}</span>
                                <span class="text-foreground">{format_value_inline(&v)}</span>
                            </span>
                        }).collect_view()}
                    </div>
                })}
            </div>
        </div>
    }
    .into_any()
}

fn render_terminal(call: &PropCall) -> AnyView {
    let entries = ordered_entries(&call.arguments);
    view! {
        <div class="overflow-hidden rounded-2xl border border-cyan-500/35 bg-[#070d17] text-cyan-100 shadow-md animate-fade-in">
            <div class="flex items-center gap-2 border-b border-cyan-500/20 bg-cyan-500/10 px-3.5 py-2">
                <span class="text-cyan-300">{prop_icon(&call.style.icon, 13)}</span>
                <span class="font-mono text-xs font-semibold uppercase tracking-wider text-cyan-200">{call.prop_name.clone()}</span>
            </div>
            <div class="space-y-1.5 px-4 py-3 font-mono text-xs">
                {entries.into_iter().map(|(k, v)| view! {
                    <div class="flex flex-wrap gap-x-2">
                        <span class="text-cyan-400/80">{format!("{}:", k)}</span>
                        <span class="whitespace-pre-wrap break-words text-cyan-100">{format_value_inline(&v)}</span>
                    </div>
                }).collect_view()}
            </div>
        </div>
    }
    .into_any()
}

fn render_meters(call: &PropCall) -> AnyView {
    let acc = accent_classes(call.style.accent);
    let entries = ordered_entries(&call.arguments);

    view! {
        <div class=format!("overflow-hidden rounded-2xl border {} {} shadow-sm animate-fade-in", acc.border, acc.bg)>
            <div class=format!("bg-gradient-to-r {} px-4 py-3", acc.glow)>
                <div class="mb-2.5 flex items-center gap-2">
                    <span class=format!("inline-flex h-6 w-6 shrink-0 items-center justify-center rounded-lg bg-gradient-to-br {} text-white shadow-2xs", acc.gradient)>
                        {prop_icon(&call.style.icon, 13)}
                    </span>
                    <p class="text-xs font-bold uppercase tracking-wider text-foreground">{call.prop_name.clone()}</p>
                </div>
                <div class="space-y-2.5">
                    {entries.into_iter().map(|(k, v)| {
                        if let Some(num) = v.as_f64() {
                            let pct = num.clamp(0.0, 100.0);
                            view! {
                                <div>
                                    <div class="mb-1 flex justify-between text-[11px]">
                                        <span class="font-medium text-muted-foreground">{humanize_key(&k)}</span>
                                        <span class="font-mono font-bold text-foreground tabular-nums">{format!("{num}")}</span>
                                    </div>
                                    <div class="h-2 w-full overflow-hidden rounded-full bg-muted">
                                        <div class=format!("h-full rounded-full {} transition-all", acc.bar) style=format!("width: {}%", pct.round()) />
                                    </div>
                                </div>
                            }.into_any()
                        } else {
                            view! {
                                <div class="text-xs">
                                    <span class="font-medium text-muted-foreground">{format!("{}: ", humanize_key(&k))}</span>
                                    <span class="break-words text-foreground">{format_value_inline(&v)}</span>
                                </div>
                            }.into_any()
                        }
                    }).collect_view()}
                </div>
            </div>
        </div>
    }
    .into_any()
}

fn render_generic_card(call: &PropCall) -> AnyView {
    let acc = accent_classes(call.style.accent);
    let entries = ordered_entries(&call.arguments);

    view! {
        <div class=format!("overflow-hidden rounded-2xl border {} {} shadow-sm animate-fade-in", acc.border, acc.bg)>
            <div class=format!("bg-gradient-to-r {} px-4 py-3", acc.glow)>
                <div class="mb-2 flex items-center gap-2">
                    <span class=format!("inline-flex h-6 w-6 shrink-0 items-center justify-center rounded-lg bg-gradient-to-br {} text-white shadow-2xs", acc.gradient)>
                        {prop_icon(&call.style.icon, 13)}
                    </span>
                    <p class="text-xs font-bold uppercase tracking-wider text-foreground">{call.prop_name.clone()}</p>
                </div>
                <div class="space-y-1.5">
                    {entries.into_iter().map(|(k, v)| {
                        if let Some(arr) = v.as_array() {
                            let chips: Vec<String> = arr.iter().map(format_value_inline).filter(|s| !s.is_empty()).collect();
                            view! {
                                <div>
                                    <p class="text-[11px] font-medium text-muted-foreground">{humanize_key(&k)}</p>
                                    <div class="mt-1 flex flex-wrap gap-1">
                                        {chips.into_iter().map(|chip| view! {
                                            <span class="rounded-lg border border-border/80 bg-background px-2 py-0.5 text-[11px] text-foreground">{chip}</span>
                                        }).collect_view()}
                                    </div>
                                </div>
                            }.into_any()
                        } else {
                            view! {
                                <div class="text-xs leading-relaxed">
                                    <span class="font-medium text-muted-foreground">{format!("{}: ", humanize_key(&k))}</span>
                                    <span class="whitespace-pre-wrap break-words text-foreground/95">{format_value_inline(&v)}</span>
                                </div>
                            }.into_any()
                        }
                    }).collect_view()}
                </div>
            </div>
        </div>
    }
    .into_any()
}

fn ordered_entries(value: &serde_json::Value) -> Vec<(String, serde_json::Value)> {
    value
        .as_object()
        .map(|map| {
            map.iter()
                .filter(|(_, v)| !v.is_null())
                .map(|(k, v)| (k.clone(), v.clone()))
                .collect()
        })
        .unwrap_or_default()
}

fn format_value_inline(val: &serde_json::Value) -> String {
    match val {
        serde_json::Value::String(s) => s.clone(),
        serde_json::Value::Bool(b) => if *b { "Yes" } else { "No" }.to_string(),
        serde_json::Value::Number(n) => n.to_string(),
        serde_json::Value::Array(arr) => arr
            .iter()
            .map(format_value_inline)
            .filter(|s| !s.is_empty())
            .collect::<Vec<_>>()
            .join(", "),
        serde_json::Value::Null => String::new(),
        other => other.to_string(),
    }
}

/// Build a realistic live-preview `PropCall` for the `/props` showcase & builder modal.
pub fn sample_prop_call(
    name: &str,
    slug: &str,
    style: PropStyle,
    parameters: &[PropParam],
) -> PropCall {
    let mut args = serde_json::Map::new();
    for param in parameters {
        if param.name.trim().is_empty() {
            continue;
        }
        let sample = match param.kind {
            PropParamKind::Text => match param.name.as_str() {
                "location" => serde_json::json!("The Sunken Lantern Tavern"),
                "time_of_day" => serde_json::json!("Midnight"),
                "weather" => serde_json::json!("Heavy Rain"),
                "summary" => serde_json::json!(
                    "Lanterns sway over creaking floorboards as a hooded stranger watches from the corner."
                ),
                "reason" => serde_json::json!("Persuasion Check"),
                "expression" => serde_json::json!("1d20+3"),
                "subject" => serde_json::json!("Aria Vance"),
                "objective" => serde_json::json!("Recover the encrypted star-chart before dawn."),
                "prompt" => serde_json::json!("How do you respond?"),
                "title" => serde_json::json!("Sealed Letter from the Archivist"),
                "body" => serde_json::json!(
                    "Meet me beneath the clocktower when the third bell rings. Trust no one carrying a brass key."
                ),
                "author" => serde_json::json!("Master Corvus"),
                "caption" => serde_json::json!("The room erupts in a dazzling burst!"),
                _ => serde_json::json!(format!(
                    "Sample {}",
                    if param.label.is_empty() {
                        &param.name
                    } else {
                        &param.label
                    }
                )),
            },
            PropParamKind::Number => match param.name.as_str() {
                "health" => serde_json::json!(86),
                "affinity" => serde_json::json!(68),
                "dc" => serde_json::json!(15),
                _ => serde_json::json!(75),
            },
            PropParamKind::Boolean => serde_json::json!(true),
            PropParamKind::Enum => serde_json::json!(param
                .options
                .first()
                .cloned()
                .unwrap_or_else(|| "calm".into())),
            PropParamKind::List => match param.name.as_str() {
                "choices" => serde_json::json!([
                    "Slide into the booth and ask about the brass key",
                    "Order a drink and watch them from the mirror",
                    "Slip out the back alley before they notice"
                ]),
                "items" => serde_json::json!(["Brass Key", "Star-Chart", "Silver Locket"]),
                _ => serde_json::json!(["First option", "Second option"]),
            },
        };
        args.insert(param.name.clone(), sample);
    }

    let result = if style.template == PropTemplate::Dice {
        serde_json::json!({
            "expression": "1d20+3",
            "rolls": [17],
            "modifier": 3,
            "total": 20,
            "dc": 15,
            "success": true,
            "natural_20": false,
            "natural_1": false
        })
    } else if style.template == PropTemplate::Effect {
        args.entry("effect".to_string())
            .or_insert_with(|| serde_json::json!("confetti"));
        args.entry("intensity".to_string())
            .or_insert_with(|| serde_json::json!("medium"));
        args.entry("vibrate".to_string())
            .or_insert_with(|| serde_json::json!(true));
        args.entry("caption".to_string())
            .or_insert_with(|| serde_json::json!("Tap Play to preview this stage effect!"));
        serde_json::json!({
            "ok": true,
            "effect": args.get("effect").cloned().unwrap_or_else(|| serde_json::json!("confetti")),
            "intensity": args.get("intensity").cloned().unwrap_or_else(|| serde_json::json!("medium")),
            "vibrate": true
        })
    } else if style.template == PropTemplate::Canvas {
        args.insert(
            "title".to_string(),
            serde_json::json!(if name.trim().is_empty() {
                "Astral Compass".to_string()
            } else {
                name.trim().to_string()
            }),
        );
        args.insert("svg".to_string(), serde_json::json!(SAMPLE_CANVAS_SVG));
        args.insert("background".to_string(), serde_json::json!("dark"));
        args.insert("animation".to_string(), serde_json::json!("shimmer"));
        args.insert(
            "caption".to_string(),
            serde_json::json!("Self-contained SVG animated onto an HTML5 canvas."),
        );
        serde_json::json!({ "ok": true, "rendered": true })
    } else {
        serde_json::json!({ "ok": true })
    };

    PropCall {
        id: Uuid::nil(),
        message_id: Uuid::nil(),
        prop_slug: slug.to_string(),
        prop_name: if name.trim().is_empty() {
            "Preview Prop".to_string()
        } else {
            name.trim().to_string()
        },
        style,
        arguments: serde_json::Value::Object(args),
        result,
        created_at: chrono::Utc::now(),
    }
}
