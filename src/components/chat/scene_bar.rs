//! Live Scene & HUD strip derived directly from persisted + streaming Prop calls.
//! Because it is derived purely from the message history, editing an earlier
//! message or regenerating automatically rolls back the displayed scene & stats.
//!
//! Mobile-first layout: the collapsed bar is strictly a single non-wrapping line
//! (`flex-nowrap`) so Status chips never drop onto a second line on narrow phones.
//! Tapping the bar reveals the full untruncated Scene & Status details drawer.

use crate::components::chat::prop_card::prop_icon;
use crate::models::message::Message;
use crate::models::prop::PropCall;
use leptos::prelude::*;

#[derive(Clone, Default, PartialEq)]
struct SceneState {
    location: String,
    time_of_day: Option<String>,
    weather: Option<String>,
    mood: Option<String>,
}

#[derive(Clone, Default, PartialEq)]
struct StatusState {
    subject: String,
    mood: Option<String>,
    health: Option<f64>,
    affinity: Option<f64>,
    objective: Option<String>,
    items: Vec<String>,
}

fn str_arg(call: &PropCall, key: &str) -> Option<String> {
    call.arguments
        .get(key)
        .and_then(|v| v.as_str())
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
}

fn derive_hud(
    messages: &[Message],
    streaming_props: &[PropCall],
) -> (Option<SceneState>, Option<StatusState>) {
    let mut scene = None;
    let mut status = None;

    let all_calls = messages
        .iter()
        .flat_map(|m| m.prop_calls.iter())
        .chain(streaming_props.iter());

    for call in all_calls {
        match call.prop_slug.as_str() {
            "set_scene" => {
                if let Some(location) = str_arg(call, "location") {
                    scene = Some(SceneState {
                        location,
                        time_of_day: str_arg(call, "time_of_day"),
                        weather: str_arg(call, "weather"),
                        mood: str_arg(call, "mood"),
                    });
                }
            }
            "update_status" => {
                let mut next: StatusState = status.unwrap_or_default();
                if let Some(s) = str_arg(call, "subject") {
                    next.subject = s;
                }
                if let Some(m) = str_arg(call, "mood") {
                    next.mood = Some(m);
                }
                if let Some(h) = call.arguments.get("health").and_then(|v| v.as_f64()) {
                    next.health = Some(h.clamp(0.0, 100.0));
                }
                if let Some(a) = call.arguments.get("affinity").and_then(|v| v.as_f64()) {
                    next.affinity = Some(a.clamp(0.0, 100.0));
                }
                if let Some(obj) = str_arg(call, "objective") {
                    next.objective = Some(obj);
                }
                if let Some(arr) = call.arguments.get("items").and_then(|v| v.as_array()) {
                    next.items = arr
                        .iter()
                        .filter_map(|v| v.as_str().map(str::trim))
                        .filter(|s| !s.is_empty())
                        .map(str::to_string)
                        .collect();
                }
                status = Some(next);
            }
            _ => {}
        }
    }

    (scene, status)
}

fn mood_tint(mood: Option<&str>) -> &'static str {
    match mood.unwrap_or_default().to_lowercase().as_str() {
        "combat" | "tense" => "border-rose-500/25 bg-rose-500/[0.05]",
        "eerie" | "mysterious" => "border-violet-500/25 bg-violet-500/[0.05]",
        "warm" | "triumphant" => "border-amber-500/25 bg-amber-500/[0.05]",
        _ => "border-cyan-500/25 bg-cyan-500/[0.05]",
    }
}

#[component]
pub fn SceneBar(
    messages: Signal<Vec<Message>>,
    streaming_props: Signal<Vec<PropCall>>,
) -> impl IntoView {
    let expanded = RwSignal::new(false);
    let hud = Memo::new(move |_| {
        messages.with(|list| streaming_props.with(|live| derive_hud(list, live)))
    });

    view! {
        <Show when=move || {
            let (s, st) = hud.get();
            s.is_some() || st.is_some()
        }>
            {move || {
                let (scene, status) = hud.get();
                let tint = mood_tint(scene.as_ref().and_then(|s| s.mood.as_deref()));
                let has_drawer = scene.is_some() || status.is_some();

                let scene_for_bar = scene.clone();
                let status_for_bar = status.clone();
                let scene_for_drawer = scene.clone();
                let status_for_drawer = status.clone();

                view! {
                    <div class=format!("shrink-0 border-b px-2.5 py-1 text-xs transition-colors sm:px-4 sm:py-1.5 {}", tint)>
                        <div class="mx-auto max-w-3xl">
                            // Strictly single-line non-wrapping bar so status never drops onto a 2nd line on mobile.
                            <button
                                type="button"
                                class="flex min-h-8! w-full flex-nowrap items-center justify-between gap-2 rounded-lg px-1 py-0.5 text-left transition-colors hover:bg-background/40 focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring"
                                aria-expanded=move || expanded.get().to_string()
                                aria-label="Toggle scene and status details"
                                on:click=move |_| {
                                    if has_drawer {
                                        expanded.update(|v| *v = !*v);
                                    }
                                }
                            >
                                // Left: Scene location (or Status subject fallback), always truncated cleanly on 1 line.
                                <div class="flex min-w-0 flex-1 flex-nowrap items-center gap-1.5 overflow-hidden">
                                    {match scene_for_bar {
                                        Some(s) => view! {
                                            <span class="shrink-0 text-primary">{prop_icon("map", 13)}</span>
                                            <span class="min-w-0 truncate font-semibold text-foreground">{s.location}</span>
                                            {s.time_of_day.map(|t| view! {
                                                <span class="hidden shrink-0 text-muted-foreground sm:inline">{format!("· {t}")}</span>
                                            })}
                                            {s.weather.map(|w| view! {
                                                <span class="hidden shrink-0 text-muted-foreground md:inline">{format!("· {w}")}</span>
                                            })}
                                            {s.mood.map(|m| view! {
                                                <span class="hidden shrink-0 rounded-full border border-border/70 bg-background/75 px-1.5 py-0.5 text-[10px] font-semibold capitalize text-foreground/85 sm:inline-flex">{m}</span>
                                            })}
                                        }.into_any(),
                                        None => {
                                            let label = status_for_bar
                                                .as_ref()
                                                .map(|st| st.subject.clone())
                                                .filter(|s| !s.is_empty())
                                                .unwrap_or_else(|| "Status".to_string());
                                            view! {
                                                <span class="shrink-0 text-emerald-600 dark:text-emerald-400">{prop_icon("heart", 13)}</span>
                                                <span class="min-w-0 truncate font-semibold text-foreground">{label}</span>
                                            }.into_any()
                                        }
                                    }}
                                </div>

                                // Right: Compact non-wrapping Status pill + chevron.
                                <div class="flex shrink-0 flex-nowrap items-center gap-1.5 whitespace-nowrap">
                                    {status_for_bar.map(|st| {
                                        let has_chips = st.health.is_some() || st.affinity.is_some() || st.mood.is_some();
                                        has_chips.then(|| view! {
                                            <span class="inline-flex shrink-0 items-center gap-1.5 rounded-md border border-border/70 bg-background/80 px-1.5 py-0.5 text-[11px] font-medium text-foreground">
                                                {st.health.map(|h| view! {
                                                    <span class="font-mono font-semibold text-emerald-600 dark:text-emerald-400">
                                                        {format!("HP {}", h.round() as i64)}
                                                        <span class="hidden sm:inline">"%"</span>
                                                    </span>
                                                })}
                                                {st.affinity.map(|a| view! {
                                                    <span class="font-mono font-semibold text-rose-600 dark:text-rose-400">
                                                        {format!("♥ {}", a.round() as i64)}
                                                        <span class="hidden sm:inline">"%"</span>
                                                    </span>
                                                })}
                                                {st.mood.map(|m| view! {
                                                    <span class="hidden max-w-24 truncate text-muted-foreground sm:inline">{m}</span>
                                                })}
                                            </span>
                                        })
                                    })}
                                    <svg
                                        xmlns="http://www.w3.org/2000/svg"
                                        width="13"
                                        height="13"
                                        viewBox="0 0 24 24"
                                        fill="none"
                                        stroke="currentColor"
                                        stroke-width="2"
                                        stroke-linecap="round"
                                        stroke-linejoin="round"
                                        class=move || format!("shrink-0 text-muted-foreground transition-transform {}", if expanded.get() { "rotate-180" } else { "" })
                                        aria-hidden="true"
                                    >
                                        <path d="m6 9 6 6 6-6"/>
                                    </svg>
                                </div>
                            </button>

                            // Expanded details drawer (full untruncated scene + status bars + items).
                            <Show when=move || expanded.get()>
                                <div class="mt-1.5 space-y-2 border-t border-border/50 px-1 pb-1 pt-2 text-[11px] animate-fade-in">
                                    {scene_for_drawer.clone().map(|s| view! {
                                        <div class="space-y-1">
                                            <p class="font-semibold text-foreground">{s.location}</p>
                                            {(s.time_of_day.is_some() || s.weather.is_some() || s.mood.is_some()).then(|| view! {
                                                <div class="flex flex-wrap items-center gap-1">
                                                    {s.time_of_day.map(|t| view! {
                                                        <span class="rounded-full border border-border/70 bg-background/80 px-2 py-0.5 text-[10px] font-medium text-foreground/90">{t}</span>
                                                    })}
                                                    {s.weather.map(|w| view! {
                                                        <span class="rounded-full border border-border/70 bg-background/80 px-2 py-0.5 text-[10px] font-medium text-foreground/90">{w}</span>
                                                    })}
                                                    {s.mood.map(|m| view! {
                                                        <span class="rounded-full border border-primary/30 bg-primary/10 px-2 py-0.5 text-[10px] font-semibold capitalize text-primary">{m}</span>
                                                    })}
                                                </div>
                                            })}
                                        </div>
                                    })}

                                    {status_for_drawer.clone().map(|st| view! {
                                        <div class="space-y-1.5">
                                            <div class="flex flex-wrap items-center justify-between gap-1.5">
                                                {(!st.subject.is_empty()).then(|| view! {
                                                    <span class="font-semibold text-foreground">{st.subject}</span>
                                                })}
                                                {st.mood.map(|m| view! {
                                                    <span class="rounded-full border border-border/70 bg-background/80 px-2 py-0.5 text-[10px] font-medium text-muted-foreground">{m}</span>
                                                })}
                                            </div>
                                            {(st.health.is_some() || st.affinity.is_some()).then(|| view! {
                                                <div class="grid grid-cols-2 gap-2.5">
                                                    {st.health.map(|h| view! {
                                                        <div>
                                                            <div class="mb-0.5 flex justify-between text-[10px]">
                                                                <span class="text-muted-foreground">"Health"</span>
                                                                <span class="font-mono font-semibold text-emerald-600 dark:text-emerald-400">{format!("{}%", h.round() as i64)}</span>
                                                            </div>
                                                            <div class="h-1.5 w-full overflow-hidden rounded-full bg-background/80">
                                                                <div class="h-full rounded-full bg-emerald-500 transition-all" style=format!("width: {}%", h.round()) />
                                                            </div>
                                                        </div>
                                                    })}
                                                    {st.affinity.map(|a| view! {
                                                        <div>
                                                            <div class="mb-0.5 flex justify-between text-[10px]">
                                                                <span class="text-muted-foreground">"Affinity"</span>
                                                                <span class="font-mono font-semibold text-rose-600 dark:text-rose-400">{format!("{}%", a.round() as i64)}</span>
                                                            </div>
                                                            <div class="h-1.5 w-full overflow-hidden rounded-full bg-background/80">
                                                                <div class="h-full rounded-full bg-rose-500 transition-all" style=format!("width: {}%", a.round()) />
                                                            </div>
                                                        </div>
                                                    })}
                                                </div>
                                            })}
                                            {st.objective.map(|obj| view! {
                                                <p class="break-words text-muted-foreground">
                                                    <span class="font-semibold text-foreground/85">"Objective: "</span>
                                                    {obj}
                                                </p>
                                            })}
                                            {(!st.items.is_empty()).then(|| view! {
                                                <div class="flex flex-wrap gap-1">
                                                    {st.items.into_iter().map(|item| view! {
                                                        <span class="rounded-md border border-border/70 bg-background/80 px-1.5 py-0.5 text-[10px] font-medium text-foreground/90">{item}</span>
                                                    }).collect_view()}
                                                </div>
                                            })}
                                        </div>
                                    })}
                                </div>
                            </Show>
                        </div>
                    </div>
                }
            }}
        </Show>
    }
}
