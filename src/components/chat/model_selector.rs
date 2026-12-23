use crate::components::ui::dropdown_menu::{
    DropdownAlign, DropdownMenu, DropdownMenuContent, DropdownMenuItem, DropdownMenuTrigger,
};
use crate::models::provider::{ModelInfo, ProviderDto};
use crate::server::provider::{list_provider_models, list_providers};
use leptos::prelude::*;
use uuid::Uuid;

#[derive(Clone)]
struct ProviderModels {
    provider: ProviderDto,
    models: Result<Vec<ModelInfo>, String>,
}

#[derive(Clone)]
struct ProviderCatalog {
    providers: Result<Vec<ProviderModels>, String>,
    saved_provider: Option<Uuid>,
    saved_model: Option<String>,
}

/// Returns the concise trailing model name for slash-namespaced IDs like
/// `anthropic/claude-3.5-sonnet` or `meta-llama/llama-3.3-70b-instruct`.
fn short_model_name(model_id: &str) -> &str {
    model_id
        .rsplit('/')
        .next()
        .filter(|s| !s.is_empty())
        .unwrap_or(model_id)
}

async fn load_providers_with_models(loading: RwSignal<bool>) -> ProviderCatalog {
    let _ = loading.try_set(true);
    let (providers, settings) =
        futures::join!(list_providers(), crate::server::settings::get_settings());
    let (saved_provider, saved_model) = settings
        .ok()
        .map(|s| (s.default_provider_id, s.default_model))
        .unwrap_or((None, None));

    let providers = match providers {
        Ok(providers) => {
            let models =
                futures::future::join_all(providers.into_iter().map(|provider| async move {
                    let result = list_provider_models(provider.id)
                        .await
                        .map_err(|e| e.to_string());
                    ProviderModels {
                        provider,
                        models: result,
                    }
                }))
                .await;
            Ok(models)
        }
        Err(e) => Err(e.to_string()),
    };
    let _ = loading.try_set(false);
    ProviderCatalog {
        providers,
        saved_provider,
        saved_model,
    }
}

fn remember_choice(provider_id: Uuid, model: String) {
    leptos::task::spawn_local(async move {
        if let Ok(mut settings) = crate::server::settings::get_settings().await {
            if settings.default_model.as_deref() != Some(model.as_str())
                || settings.default_provider_id != Some(provider_id)
            {
                settings.default_model = Some(model);
                settings.default_provider_id = Some(provider_id);
                let _ = crate::server::settings::update_settings(settings).await;
            }
        }
    });
}

#[component]
pub fn ModelSelector(
    selected_provider: RwSignal<Option<Uuid>>,
    selected_model: RwSignal<Option<String>>,
    /// Optional preferred model id from settings (used when no pair is restored).
    #[prop(optional, into)]
    preferred_model: MaybeProp<String>,
    /// Optional signal populated once the initial provider catalog check completes,
    /// indicating whether at least one provider is configured.
    #[prop(optional)]
    has_any_provider: Option<RwSignal<Option<bool>>>,
) -> impl IntoView {
    let menu_open = RwSignal::new(false);
    let loading = RwSignal::new(false);
    let data = LocalResource::new(move || load_providers_with_models(loading));
    let initialized = RwSignal::new(false);
    let search_query = RwSignal::new(String::new());
    let manual_open = RwSignal::new(false);
    let manual_provider = RwSignal::new(Option::<Uuid>::None);
    let manual_model = RwSignal::new(String::new());
    let manual_error = RwSignal::new(Option::<String>::None);

    // Clear transient filter/custom drawer state whenever the popover closes.
    Effect::new(move |_| {
        if !menu_open.get() {
            search_query.set(String::new());
            manual_open.set(false);
            manual_error.set(None);
        }
    });

    // Restore the saved provider and model together. If discovery succeeds and
    // proves the saved ID is stale, select a real model from that same provider.
    // If discovery fails/returns nothing, retaining the pair is a valid manual
    // fallback and is preferable to mixing a saved model with another provider.
    Effect::new(move |_| {
        let Some(catalog) = data.get() else { return };
        let Ok(list) = &catalog.providers else {
            if let Some(sig) = has_any_provider {
                sig.set(None);
            }
            return;
        };
        if let Some(sig) = has_any_provider {
            sig.set(Some(!list.is_empty()));
        }
        if list.is_empty() {
            return;
        }

        // Always keep manual_provider pointing at a valid provider so the
        // fallback <select> matches its visual default option.
        if manual_provider.get_untracked().is_none() {
            manual_provider.set(
                selected_provider
                    .get_untracked()
                    .or_else(|| list.first().map(|e| e.provider.id)),
            );
        }

        if initialized.get() {
            return;
        }
        initialized.set(true);

        if selected_provider.get_untracked().is_some() && selected_model.get_untracked().is_some() {
            manual_provider.set(selected_provider.get_untracked());
            return;
        }

        let saved_entry = catalog.saved_provider.and_then(|id| {
            list.iter()
                .find(|entry| entry.provider.id == id)
                .map(|entry| (id, entry))
        });
        let preferred = preferred_model.get_untracked();
        let mut choice: Option<(Uuid, Option<String>)> = None;

        if let Some((provider_id, entry)) = saved_entry {
            let model = match (&entry.models, catalog.saved_model.clone()) {
                (Ok(models), Some(saved)) if !models.is_empty() => {
                    if models.iter().any(|m| m.id == saved) {
                        Some(saved)
                    } else {
                        Some(models[0].id.clone())
                    }
                }
                (Ok(models), None) if !models.is_empty() => Some(models[0].id.clone()),
                (_, saved) => saved,
            };
            choice = Some((provider_id, model));
        } else {
            let preferred_provider = list
                .iter()
                .find(|entry| entry.provider.is_default)
                .or_else(|| list.first());
            if let Some(entry) = preferred_provider {
                let model = entry.models.as_ref().ok().and_then(|models| {
                    if models.is_empty() {
                        None
                    } else {
                        Some(
                            preferred
                                .as_ref()
                                .filter(|id| models.iter().any(|m| &m.id == *id))
                                .cloned()
                                .unwrap_or_else(|| models[0].id.clone()),
                        )
                    }
                });
                choice = Some((entry.provider.id, model));
            }

            if choice.as_ref().is_some_and(|(_, model)| model.is_none()) {
                if let Some((pid, first_model)) = list.iter().find_map(|entry| {
                    entry
                        .models
                        .as_ref()
                        .ok()
                        .and_then(|models| models.first())
                        .map(|m| (entry.provider.id, m.id.clone()))
                }) {
                    choice = Some((pid, Some(first_model)));
                }
            }
        }

        if let Some((provider_id, model)) = choice {
            selected_provider.set(Some(provider_id));
            manual_provider.set(Some(provider_id));
            selected_model.set(model);
        }
    });

    let active_provider_name = Signal::derive(move || {
        let pid = selected_provider.get()?;
        let catalog = data.get()?;
        let list = catalog.providers.ok()?;
        list.into_iter()
            .find(|e| e.provider.id == pid)
            .map(|e| e.provider.name)
    });

    let display_text = move || {
        if let Some(model) = selected_model.get() {
            short_model_name(&model).to_string()
        } else if loading.get() && data.get_untracked().is_none() {
            "Loading…".to_string()
        } else {
            "Select model".to_string()
        }
    };

    let trigger_title = move || match (selected_model.get(), active_provider_name.get()) {
        (Some(model), Some(prov)) => format!("{prov} · {model}"),
        (Some(model), None) => model,
        _ => "Choose a model".to_string(),
    };

    let has_model = Signal::derive(move || selected_model.get().is_some());
    let has_providers = Signal::derive(move || {
        data.get()
            .and_then(|c| c.providers.ok())
            .is_some_and(|l| !l.is_empty())
    });

    let apply_custom_model = Callback::new(move |model_input: String| {
        let model = model_input.trim().to_string();
        let provider_id = manual_provider
            .get_untracked()
            .or_else(|| selected_provider.get_untracked())
            .or_else(|| {
                data.get_untracked()
                    .and_then(|c| c.providers.ok())
                    .and_then(|l| l.first().map(|e| e.provider.id))
            });
        if model.is_empty() {
            manual_error.set(Some("Enter an exact model ID.".to_string()));
            return;
        }
        let Some(provider_id) = provider_id else {
            manual_error.set(Some("Choose a provider first.".to_string()));
            return;
        };
        selected_provider.set(Some(provider_id));
        selected_model.set(Some(model.clone()));
        manual_error.set(None);
        manual_model.set(String::new());
        menu_open.set(false);
        remember_choice(provider_id, model);
    });

    let navigate = leptos_router::hooks::use_navigate();
    let go_settings = Callback::new(move |_| {
        navigate("/settings", Default::default());
    });

    let model_list = move || {
        let catalog = data.get();
        let raw_query = search_query.get();
        let query = raw_query.trim().to_lowercase();
        let mut items: Vec<AnyView> = Vec::new();

        match catalog {
            None => {
                items.push(
                    view! {
                        <div class="space-y-1.5 px-2 py-2" role="status">
                            <div class="h-3 w-20 animate-pulse rounded bg-muted" />
                            <div class="h-8 w-full animate-pulse rounded-xl bg-muted/70" />
                            <div class="h-8 w-5/6 animate-pulse rounded-xl bg-muted/50" />
                        </div>
                    }
                    .into_any(),
                );
            }
            Some(catalog) => match catalog.providers {
                Err(error) => {
                    items.push(
                        view! {
                            <div class="space-y-2 rounded-xl border border-destructive/25 bg-destructive/5 p-3 text-xs text-destructive" role="alert">
                                <p class="break-words font-medium">"Could not load providers"</p>
                                <p class="break-words text-[11px] opacity-90">{error}</p>
                                <button
                                    type="button"
                                    class="rounded-lg border border-border bg-background px-2.5 py-1 text-[11px] font-medium text-foreground transition-colors hover:bg-accent"
                                    on:click=move |_| data.refetch()
                                >
                                    "Retry"
                                </button>
                            </div>
                        }
                        .into_any(),
                    );
                }
                Ok(list) if list.is_empty() => {
                    items.push(
                        view! {
                            <div class="px-3 py-5 text-center">
                                <p class="text-xs font-medium text-foreground">"No providers configured"</p>
                                <p class="mt-1 text-[11px] text-muted-foreground">
                                    "Add Ollama or an OpenAI-compatible API in Settings."
                                </p>
                            </div>
                        }
                        .into_any(),
                    );
                }
                Ok(list) => {
                    let mut total_matches = 0usize;
                    let multi_provider = list.len() > 1;

                    for (idx, entry) in list.into_iter().enumerate() {
                        let provider = entry.provider;
                        let provider_id = provider.id;
                        let provider_name = provider.name.clone();
                        let provider_matches_query =
                            !query.is_empty() && provider_name.to_lowercase().contains(&query);

                        match entry.models {
                            Ok(models) => {
                                let total_count = models.len();
                                let filtered: Vec<ModelInfo> =
                                    if query.is_empty() || provider_matches_query {
                                        models
                                    } else {
                                        models
                                            .into_iter()
                                            .filter(|m| {
                                                m.id.to_lowercase().contains(&query)
                                                    || m.name.to_lowercase().contains(&query)
                                            })
                                            .collect()
                                    };

                                if !query.is_empty() && filtered.is_empty() {
                                    continue;
                                }

                                total_matches += filtered.len();

                                items.push(
                                    view! {
                                        <div class=format!(
                                            "flex items-center justify-between gap-2 px-2.5 pb-1 {}",
                                            if idx == 0 { "pt-1" } else { "pt-2.5" }
                                        )>
                                            <span class="truncate text-[10px] font-semibold uppercase tracking-wider text-muted-foreground/90">
                                                {provider_name.clone()}
                                            </span>
                                            <span class="rounded-full bg-muted/80 px-1.5 py-0.5 font-mono text-[10px] font-medium text-muted-foreground">
                                                {if query.is_empty() {
                                                    total_count.to_string()
                                                } else {
                                                    format!("{}/{total_count}", filtered.len())
                                                }}
                                            </span>
                                        </div>
                                    }
                                    .into_any(),
                                );

                                if filtered.is_empty() {
                                    items.push(
                                        view! {
                                            <div class="px-2.5 py-1.5 text-[11px] text-muted-foreground">
                                                "No models discovered — use a custom model ID below."
                                            </div>
                                        }
                                        .into_any(),
                                    );
                                } else {
                                    for model in filtered {
                                        let model_id = model.id.clone();
                                        let model_name = model.name.clone();
                                        let display_short =
                                            short_model_name(&model_name).to_string();
                                        let show_subtitle = model_id != display_short;
                                        let sel_model = selected_model;
                                        let sel_provider = selected_provider;
                                        let is_selected = Signal::derive(move || {
                                            sel_provider.get() == Some(provider_id)
                                                && sel_model.get().as_deref()
                                                    == Some(model_id.as_str())
                                        });
                                        let pick_id = model.id.clone();
                                        let full_id_for_sub = model.id.clone();

                                        items.push(
                                            view! {
                                                <DropdownMenuItem
                                                    class=Signal::derive(move || {
                                                        if is_selected.get() {
                                                            "rounded-xl bg-primary/10 px-2.5 py-2 text-primary hover:bg-primary/15 focus:bg-primary/15".to_string()
                                                        } else {
                                                            "rounded-xl px-2.5 py-2".to_string()
                                                        }
                                                    })
                                                    on_select=Callback::new(move |_| {
                                                        selected_provider.set(Some(provider_id));
                                                        selected_model.set(Some(pick_id.clone()));
                                                        manual_provider.set(Some(provider_id));
                                                        remember_choice(provider_id, pick_id.clone());
                                                    })
                                                >
                                                    <span class="flex w-full min-w-0 items-center justify-between gap-2.5">
                                                        <span class="min-w-0 flex-1">
                                                            <span class="block truncate text-xs font-medium leading-tight">
                                                                {display_short}
                                                            </span>
                                                            {show_subtitle.then(|| view! {
                                                                <span class="mt-0.5 block truncate font-mono text-[10px] text-muted-foreground/80">
                                                                    {full_id_for_sub}
                                                                </span>
                                                            })}
                                                        </span>
                                                        <Show when=move || is_selected.get()>
                                                            <span class="flex h-5 w-5 shrink-0 items-center justify-center rounded-full bg-primary/15 text-primary">
                                                                <svg xmlns="http://www.w3.org/2000/svg" width="12" height="12" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.6" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M20 6 9 17l-5-5"/></svg>
                                                            </span>
                                                        </Show>
                                                    </span>
                                                </DropdownMenuItem>
                                            }
                                            .into_any(),
                                        );
                                    }
                                }
                            }
                            Err(error) => {
                                if !query.is_empty() && !provider_matches_query {
                                    continue;
                                }
                                items.push(
                                    view! {
                                        <div class=format!(
                                            "flex items-center justify-between gap-2 px-2.5 pb-1 {}",
                                            if idx == 0 { "pt-1" } else { "pt-2.5" }
                                        )>
                                            <span class="truncate text-[10px] font-semibold uppercase tracking-wider text-muted-foreground/90">
                                                {provider_name}
                                            </span>
                                            <span class="rounded-full bg-destructive/12 px-1.5 py-0.5 text-[10px] font-semibold text-destructive">
                                                "Offline"
                                            </span>
                                        </div>
                                        <div class="mx-1 mb-1 space-y-1.5 rounded-xl border border-destructive/20 bg-destructive/5 px-2.5 py-2 text-[11px] text-destructive" role="alert">
                                            <p class="break-words">{error}</p>
                                            <button
                                                type="button"
                                                class="rounded-lg border border-border bg-background px-2 py-0.5 text-[11px] font-medium text-foreground transition-colors hover:bg-accent"
                                                on:click=move |_| data.refetch()
                                            >
                                                "Retry discovery"
                                            </button>
                                        </div>
                                    }
                                    .into_any(),
                                );
                            }
                        }

                        if multi_provider && query.is_empty() {
                            // Subtle breathing room between provider groups
                        }
                    }

                    if !query.is_empty() && total_matches == 0 {
                        let typed = raw_query.trim().to_string();
                        let typed_for_btn = typed.clone();
                        items.push(
                            view! {
                                <div class="px-3 py-4 text-center">
                                    <p class="text-xs font-medium text-foreground">
                                        {format!("No discovered models match \"{typed}\"")}
                                    </p>
                                    <button
                                        type="button"
                                        class="mt-2.5 inline-flex items-center gap-1.5 rounded-xl border border-primary/30 bg-primary/10 px-3 py-1.5 text-xs font-semibold text-primary transition-colors hover:bg-primary/15"
                                        on:click=move |_| apply_custom_model.run(typed_for_btn.clone())
                                    >
                                        <svg xmlns="http://www.w3.org/2000/svg" width="12" height="12" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M5 12h14"/><path d="m12 5 7 7-7 7"/></svg>
                                        {format!("Use \"{typed}\" as custom ID")}
                                    </button>
                                </div>
                            }
                            .into_any(),
                        );
                    }
                }
            },
        }

        items
    };

    view! {
        <DropdownMenu open=menu_open>
            <DropdownMenuTrigger class="group inline-flex h-9 max-w-[190px] items-center justify-center rounded-full border border-border/70 bg-card/85 px-3 text-xs font-medium shadow-xs backdrop-blur-sm transition-all hover:border-border hover:bg-accent/70 focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring sm:max-w-[280px]">
                <span class="flex w-full items-center gap-2 overflow-hidden" title=trigger_title>
                    <span class=move || {
                        let base = "h-2 w-2 shrink-0 rounded-full transition-colors";
                        if has_model.get() {
                            format!("{base} bg-emerald-500 shadow-[0_0_8px_rgba(16,185,129,0.6)]")
                        } else if loading.get() {
                            format!("{base} bg-amber-400 animate-pulse")
                        } else {
                            format!("{base} bg-muted-foreground/45")
                        }
                    } />
                    <span class="truncate font-semibold tracking-tight text-foreground">{display_text}</span>
                    {move || active_provider_name.get().map(|prov| view! {
                        <span class="hidden shrink-0 rounded-full bg-muted/80 px-1.5 py-0.5 text-[10px] font-medium text-muted-foreground sm:inline-block">
                            {prov}
                        </span>
                    })}
                    <svg
                        xmlns="http://www.w3.org/2000/svg"
                        width="13"
                        height="13"
                        viewBox="0 0 24 24"
                        fill="none"
                        stroke="currentColor"
                        stroke-width="2.2"
                        stroke-linecap="round"
                        stroke-linejoin="round"
                        class=move || format!(
                            "shrink-0 text-muted-foreground/80 transition-transform duration-150 {}",
                            if menu_open.get() { "rotate-180 text-foreground" } else { "group-hover:text-foreground" }
                        )
                        aria-hidden="true"
                    >
                        <path d="m6 9 6 6 6-6"/>
                    </svg>
                </span>
            </DropdownMenuTrigger>

            <DropdownMenuContent
                align=DropdownAlign::End
                class="w-[min(23rem,calc(100vw-1.25rem))] overflow-hidden rounded-2xl p-0"
            >
                // Pinned search & refresh bar (stays mounted while typing).
                <div class="flex items-center gap-1.5 border-b border-border/70 bg-popover px-2.5 py-2">
                    <div
                        class="relative flex-1"
                        on:keydown=move |ev| {
                            if ev.key() != "Escape" {
                                ev.stop_propagation();
                            }
                        }
                    >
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
                            class="pointer-events-none absolute left-2.5 top-1/2 -translate-y-1/2 text-muted-foreground/80"
                            aria-hidden="true"
                        >
                            <circle cx="11" cy="11" r="8"/>
                            <path d="m21 21-4.3-4.3"/>
                        </svg>
                        <input
                            type="text"
                            class="h-8 w-full rounded-xl border border-input/80 bg-muted/40 pl-8 pr-7 text-xs text-foreground placeholder:text-muted-foreground/75 transition-colors focus:border-ring focus:bg-background focus:outline-none focus:ring-2 focus:ring-ring/20"
                            placeholder="Search models…"
                            aria-label="Search models"
                            prop:value=move || search_query.get()
                            on:input=move |ev| search_query.set(event_target_value(&ev))
                        />
                        <Show when=move || !search_query.get().is_empty()>
                            <button
                                type="button"
                                class="absolute right-1.5 top-1/2 inline-flex h-5 w-5 -translate-y-1/2 items-center justify-center rounded-md text-muted-foreground hover:bg-accent hover:text-foreground"
                                aria-label="Clear search"
                                on:click=move |_| search_query.set(String::new())
                            >
                                <svg xmlns="http://www.w3.org/2000/svg" width="11" height="11" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.4" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M18 6 6 18"/><path d="m6 6 12 12"/></svg>
                            </button>
                        </Show>
                    </div>
                    <button
                        type="button"
                        class="inline-flex h-8 w-8 shrink-0 items-center justify-center rounded-xl border border-input/80 bg-background text-muted-foreground transition-colors hover:bg-accent hover:text-foreground disabled:opacity-50"
                        title="Refresh discovered models"
                        aria-label="Refresh discovered models"
                        disabled=move || loading.get()
                        on:click=move |ev| {
                            ev.stop_propagation();
                            data.refetch();
                        }
                    >
                        <svg
                            xmlns="http://www.w3.org/2000/svg"
                            width="13"
                            height="13"
                            viewBox="0 0 24 24"
                            fill="none"
                            stroke="currentColor"
                            stroke-width="2.1"
                            stroke-linecap="round"
                            stroke-linejoin="round"
                            class=move || if loading.get() { "animate-spin text-primary" } else { "" }
                            aria-hidden="true"
                        >
                            <path d="M21 12a9 9 0 1 1-9-9c2.52 0 4.93 1 6.74 2.74L21 8"/>
                            <path d="M21 3v5h-5"/>
                        </svg>
                    </button>
                </div>

                // Scrollable provider-grouped model list.
                <div class="max-h-[44dvh] overflow-y-auto overscroll-contain scroll-area p-1.5">
                    {model_list}
                </div>

                // Compact footer with collapsible Custom Model ID + Manage Providers.
                <div class="border-t border-border/70 bg-muted/20 p-1.5">
                    <Show when=move || has_providers.get()>
                        <button
                            type="button"
                            class="flex w-full items-center justify-between rounded-xl px-2.5 py-2 text-xs font-medium text-muted-foreground transition-colors hover:bg-accent hover:text-foreground"
                            on:click=move |ev| {
                                ev.stop_propagation();
                                manual_open.update(|v| *v = !*v);
                            }
                        >
                            <span class="flex items-center gap-2">
                                <svg xmlns="http://www.w3.org/2000/svg" width="13" height="13" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M12 20h9"/><path d="M16.5 3.5a2.12 2.12 0 0 1 3 3L7 19l-4 1 1-4Z"/></svg>
                                "Custom model ID"
                            </span>
                            <svg
                                xmlns="http://www.w3.org/2000/svg"
                                width="12"
                                height="12"
                                viewBox="0 0 24 24"
                                fill="none"
                                stroke="currentColor"
                                stroke-width="2.2"
                                stroke-linecap="round"
                                stroke-linejoin="round"
                                class=move || format!(
                                    "transition-transform duration-150 {}",
                                    if manual_open.get() { "rotate-180" } else { "" }
                                )
                                aria-hidden="true"
                            >
                                <path d="m6 9 6 6 6-6"/>
                            </svg>
                        </button>

                        <Show when=move || manual_open.get()>
                            <div
                                class="mx-1 mb-1.5 mt-1 space-y-2 rounded-xl border border-border/80 bg-background/90 p-2.5 animate-fade-in"
                                on:keydown=move |ev| {
                                    if ev.key() != "Escape" {
                                        ev.stop_propagation();
                                    }
                                }
                            >
                                <select
                                    class="h-8 w-full rounded-lg border border-input bg-background px-2 text-xs focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring/30"
                                    aria-label="Provider for custom model"
                                    on:change=move |ev| {
                                        manual_provider.set(event_target_value(&ev).parse().ok());
                                        manual_error.set(None);
                                    }
                                >
                                    {move || {
                                        let providers = data
                                            .get_untracked()
                                            .and_then(|catalog| catalog.providers.ok())
                                            .unwrap_or_default();
                                        providers
                                            .into_iter()
                                            .map(|entry| {
                                                let id = entry.provider.id;
                                                let name = entry.provider.name;
                                                view! {
                                                    <option
                                                        value=id.to_string()
                                                        prop:selected=move || manual_provider.get() == Some(id)
                                                    >
                                                        {name}
                                                    </option>
                                                }
                                            })
                                            .collect::<Vec<_>>()
                                    }}
                                </select>
                                <div class="flex items-center gap-1.5">
                                    <input
                                        class="h-8 min-w-0 flex-1 rounded-lg border border-input bg-background px-2.5 font-mono text-xs focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring/30"
                                        placeholder="e.g. llama3.2:latest"
                                        aria-label="Exact model ID"
                                        prop:value=move || manual_model.get()
                                        on:input=move |ev| {
                                            manual_model.set(event_target_value(&ev));
                                            manual_error.set(None);
                                        }
                                        on:keydown=move |ev| {
                                            if ev.key() == "Enter" {
                                                ev.prevent_default();
                                                apply_custom_model.run(manual_model.get_untracked());
                                            }
                                        }
                                    />
                                    <button
                                        type="button"
                                        class="inline-flex h-8 shrink-0 items-center rounded-lg bg-primary px-2.5 text-xs font-semibold text-primary-foreground transition-colors hover:bg-primary/90"
                                        on:click=move |_| apply_custom_model.run(manual_model.get_untracked())
                                    >
                                        "Use"
                                    </button>
                                </div>
                                {move || manual_error.get().map(|error| view! {
                                    <p class="break-words text-[11px] text-destructive" role="alert">{error}</p>
                                })}
                            </div>
                        </Show>
                    </Show>

                    <DropdownMenuItem
                        class="rounded-xl px-2.5 py-2 text-xs text-muted-foreground hover:text-foreground"
                        on_select=go_settings
                    >
                        <span class="flex w-full items-center justify-between gap-2">
                            <span class="flex items-center gap-2 font-medium">
                                <svg xmlns="http://www.w3.org/2000/svg" width="13" height="13" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><circle cx="12" cy="12" r="3"/><path d="M19.4 15a1.65 1.65 0 0 0 .33 1.82l.06.06a2 2 0 0 1 0 2.83 2 2 0 0 1-2.83 0l-.06-.06a1.65 1.65 0 0 0-1.82-.33 1.65 1.65 0 0 0-1 1.51V21a2 2 0 0 1-2 2 2 2 0 0 1-2-2v-.09A1.65 1.65 0 0 0 9 19.4a1.65 1.65 0 0 0-1.82.33l-.06.06a2 2 0 0 1-2.83 0 2 2 0 0 1 0-2.83l.06-.06a1.65 1.65 0 0 0 .33-1.82 1.65 1.65 0 0 0-1.51-1H3a2 2 0 0 1-2-2 2 2 0 0 1 2-2h.09A1.65 1.65 0 0 0 4.6 9a1.65 1.65 0 0 0-.33-1.82l-.06-.06a2 2 0 0 1 0-2.83 2 2 0 0 1 2.83 0l.06.06a1.65 1.65 0 0 0 1.82.33H9a1.65 1.65 0 0 0 1-1.51V3a2 2 0 0 1 2-2 2 2 0 0 1 2 2v.09a1.65 1.65 0 0 0 1 1.51 1.65 1.65 0 0 0 1.82-.33l.06-.06a2 2 0 0 1 2.83 0 2 2 0 0 1 0 2.83l-.06.06a1.65 1.65 0 0 0-.33 1.82V9a1.65 1.65 0 0 0 1.51 1H21a2 2 0 0 1 2 2 2 2 0 0 1-2 2h-.09a1.65 1.65 0 0 0-1.51 1z"/></svg>
                                "Manage providers"
                            </span>
                            <svg xmlns="http://www.w3.org/2000/svg" width="12" height="12" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" class="opacity-60" aria-hidden="true"><path d="M5 12h14"/><path d="m12 5 7 7-7 7"/></svg>
                        </span>
                    </DropdownMenuItem>
                </div>
            </DropdownMenuContent>
        </DropdownMenu>
    }
}
