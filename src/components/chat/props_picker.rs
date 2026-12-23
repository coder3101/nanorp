//! Per-chat Props toggle & selector pill mounted inside `ChatInput`'s composer toolbar.
//! Props are optional per conversation so users can keep them off for models
//! that don't support native tool calling.

use crate::components::chat::prop_card::prop_icon;
use crate::components::ui::modal::Modal;
use crate::components::ui::toast::use_toast;
use crate::models::prop::Prop;
use crate::server::prop::{list_props, set_session_props};
use leptos::prelude::*;
use uuid::Uuid;

#[component]
pub fn PropsPicker(session_id: Uuid, enabled_prop_ids: RwSignal<Vec<Uuid>>) -> impl IntoView {
    let toast = use_toast();
    let navigate = leptos_router::hooks::use_navigate();
    let open = RwSignal::new(false);
    let saving = RwSignal::new(false);

    let all_props = LocalResource::new(move || async move { list_props().await });
    let props_list =
        Signal::derive(move || all_props.get().and_then(|res| res.ok()).unwrap_or_default());
    let active_count = Signal::derive(move || enabled_prop_ids.with(|ids| ids.len()));

    let persist_ids = {
        let toast = toast.clone();
        Callback::new(move |next_ids: Vec<Uuid>| {
            let prev = enabled_prop_ids.get_untracked();
            enabled_prop_ids.set(next_ids.clone());
            saving.set(true);
            let toast = toast.clone();
            leptos::task::spawn_local(async move {
                match set_session_props(session_id, next_ids).await {
                    Ok(saved) => {
                        let _ = enabled_prop_ids.try_set(saved);
                    }
                    Err(e) => {
                        let _ = enabled_prop_ids.try_set(prev);
                        toast.error(format!("Couldn't update Props: {e}"));
                    }
                }
                let _ = saving.try_set(false);
            });
        })
    };

    let toggle_one = Callback::new(move |id: Uuid| {
        let mut ids = enabled_prop_ids.get_untracked();
        if let Some(pos) = ids.iter().position(|existing| *existing == id) {
            ids.remove(pos);
        } else {
            ids.push(id);
        }
        persist_ids.run(ids);
    });

    let enable_builtins = Callback::new(move |_: ()| {
        let ids: Vec<Uuid> = props_list
            .get_untracked()
            .into_iter()
            .filter(|p| p.is_builtin)
            .map(|p| p.id)
            .collect();
        persist_ids.run(ids);
    });

    let disable_all = Callback::new(move |_: ()| {
        persist_ids.run(Vec::new());
    });

    view! {
        <button
            type="button"
            class=move || {
                let active = active_count.get() > 0;
                if active {
                    "inline-flex h-8 shrink-0 items-center gap-1.5 rounded-full border border-primary/30 \
                     bg-primary/10 px-2.5 text-xs font-semibold text-primary transition-all \
                     hover:border-primary/45 hover:bg-primary/15 focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring"
                } else {
                    "inline-flex h-8 shrink-0 items-center gap-1.5 rounded-full border border-transparent \
                     bg-transparent px-2.5 text-xs font-medium text-muted-foreground transition-all \
                     hover:bg-accent hover:text-foreground focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring"
                }
            }
            title="Toggle visual Props for this chat (requires a tool-calling model)"
            aria-label="Configure Props for this chat"
            on:click=move |_| open.set(true)
        >
            {prop_icon("sparkles", 14)}
            <span>"Props"</span>
            <Show when=move || active_count.get() != 0>
                <span class="inline-flex h-4 min-w-4 items-center justify-center rounded-full bg-primary px-1 text-[10px] font-bold text-primary-foreground">
                    {move || active_count.get()}
                </span>
            </Show>
        </button>

        <Modal
            open=open
            label="Chat Props"
            class="max-w-md p-5"
            compact=true
        >
            <div class="flex items-start justify-between gap-3">
                <div class="flex items-start gap-3">
                    <span class="mt-0.5 inline-flex h-9 w-9 shrink-0 items-center justify-center rounded-xl bg-gradient-to-br from-cyan-500 to-sky-600 text-white shadow-xs">
                        {prop_icon("sparkles", 16)}
                    </span>
                    <div>
                        <h2 class="text-base font-bold tracking-tight">"Props for this chat"</h2>
                        <p class="mt-0.5 text-xs leading-relaxed text-muted-foreground">
                            "Visual tools the model can call for scenes, dice rolls, effects, and live animated sketches."
                        </p>
                    </div>
                </div>
                <button
                    type="button"
                    class="-mr-1.5 -mt-1.5 inline-flex h-8 w-8 shrink-0 items-center justify-center rounded-xl text-muted-foreground transition-colors hover:bg-accent hover:text-foreground"
                    aria-label="Close"
                    on:click=move |_| open.set(false)
                >
                    <svg xmlns="http://www.w3.org/2000/svg" width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M18 6 6 18"/><path d="m6 6 12 12"/></svg>
                </button>
            </div>

            <div class="mt-3.5 flex items-center justify-between gap-2 border-y border-border/70 py-2">
                <span class="text-xs font-medium text-muted-foreground">
                    {move || {
                        let count = active_count.get();
                        if count == 0 {
                            "Off for this chat".to_string()
                        } else if count == 1 {
                            "1 prop enabled".to_string()
                        } else {
                            format!("{count} props enabled")
                        }
                    }}
                </span>
                <div class="flex items-center gap-1.5">
                    <button
                        type="button"
                        class="rounded-lg border border-input bg-background px-2.5 py-1 text-[11px] font-medium text-foreground transition-colors hover:bg-accent disabled:opacity-50"
                        disabled=move || saving.get()
                        on:click=move |_| enable_builtins.run(())
                    >
                        "All built-ins"
                    </button>
                    <button
                        type="button"
                        class="rounded-lg border border-input bg-background px-2.5 py-1 text-[11px] font-medium text-muted-foreground transition-colors hover:bg-accent hover:text-foreground disabled:opacity-50"
                        disabled=move || saving.get() || active_count.get() == 0
                        on:click=move |_| disable_all.run(())
                    >
                        "Turn off"
                    </button>
                </div>
            </div>

            <div class="mt-3 max-h-[48dvh] space-y-1.5 overflow-y-auto scroll-area pr-0.5">
                <For
                    each=move || props_list.get()
                    key=|prop: &Prop| prop.id
                    let:prop
                >
                    {
                        let pid = prop.id;
                        let is_enabled = Signal::derive(move || {
                            enabled_prop_ids.with(|ids| ids.contains(&pid))
                        });
                        view! {
                            <button
                                type="button"
                                role="switch"
                                aria-checked=move || is_enabled.get().to_string()
                                class=move || format!(
                                    "flex w-full items-start justify-between gap-3 rounded-xl border px-3 py-2.5 text-left transition-colors {}",
                                    if is_enabled.get() {
                                        "border-primary/40 bg-primary/[0.06]"
                                    } else {
                                        "border-border/75 bg-card hover:bg-accent/60"
                                    }
                                )
                                on:click=move |_| toggle_one.run(pid)
                            >
                                <div class="flex min-w-0 items-start gap-2.5">
                                    <span class=move || format!(
                                        "mt-0.5 inline-flex h-7 w-7 shrink-0 items-center justify-center rounded-lg border {}",
                                        if is_enabled.get() {
                                            "border-primary/35 bg-primary/15 text-primary"
                                        } else {
                                            "border-border bg-muted/60 text-muted-foreground"
                                        }
                                    )>
                                        {prop_icon(&prop.style.icon, 14)}
                                    </span>
                                    <div class="min-w-0">
                                        <div class="flex items-center gap-1.5">
                                            <span class="truncate text-xs font-semibold text-foreground">{prop.name.clone()}</span>
                                            {(!prop.is_builtin).then(|| view! {
                                                <span class="rounded bg-muted px-1 py-0.5 text-[9px] font-semibold uppercase tracking-wide text-muted-foreground">"Custom"</span>
                                            })}
                                        </div>
                                        <p class="mt-0.5 line-clamp-2 text-[11px] leading-snug text-muted-foreground">
                                            {prop.description.clone()}
                                        </p>
                                    </div>
                                </div>
                                <span
                                    class=move || format!(
                                        "mt-1 inline-flex h-5 w-9 shrink-0 items-center rounded-full p-0.5 transition-colors {}",
                                        if is_enabled.get() { "bg-primary" } else { "bg-muted-foreground/30" }
                                    )
                                    aria-hidden="true"
                                >
                                    <span class=move || format!(
                                        "h-4 w-4 rounded-full bg-white shadow-xs transition-transform {}",
                                        if is_enabled.get() { "translate-x-4" } else { "translate-x-0" }
                                    ) />
                                </span>
                            </button>
                        }
                    }
                </For>
            </div>

            <div class="mt-4 flex items-center justify-between gap-2 border-t border-border/70 pt-3">
                <button
                    type="button"
                    class="text-xs font-medium text-primary hover:underline"
                    on:click={
                        let navigate = navigate.clone();
                        move |_| {
                            open.set(false);
                            navigate("/props", Default::default());
                        }
                    }
                >
                    "Manage & create Props →"
                </button>
                <button
                    type="button"
                    class="inline-flex h-9 items-center rounded-xl bg-primary px-4 text-xs font-semibold text-primary-foreground transition-colors hover:bg-primary/90"
                    on:click=move |_| open.set(false)
                >
                    "Done"
                </button>
            </div>
        </Modal>
    }
}
