use crate::components::ui::dropdown_menu::{
    DropdownAlign, DropdownMenu, DropdownMenuContent, DropdownMenuItem, DropdownMenuLabel,
    DropdownMenuSeparator, DropdownMenuTrigger,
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

async fn load_providers_with_models(loading: RwSignal<bool>) -> ProviderCatalog {
    loading.set(true);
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
    loading.set(false);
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
    let manual_provider = RwSignal::new(Option::<Uuid>::None);
    let manual_model = RwSignal::new(String::new());
    let manual_error = RwSignal::new(Option::<String>::None);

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
                if let Some(entry) = list
                    .iter()
                    .find(|entry| entry.models.as_ref().is_ok_and(|models| !models.is_empty()))
                {
                    let models = entry.models.as_ref().unwrap();
                    choice = Some((entry.provider.id, Some(models[0].id.clone())));
                }
            }
        }

        if let Some((provider_id, model)) = choice {
            selected_provider.set(Some(provider_id));
            manual_provider.set(Some(provider_id));
            selected_model.set(model);
        }
    });

    let display_text = move || {
        if let Some(model) = selected_model.get() {
            model
        } else if loading.get() && data.get_untracked().is_none() {
            "Loading models…".to_string()
        } else {
            "Select model".to_string()
        }
    };
    let has_model = Signal::derive(move || selected_model.get().is_some());

    let go_settings = Callback::new(move |_| {
        let navigate = leptos_router::hooks::use_navigate();
        navigate("/settings", Default::default());
    });

    let content = move || {
        let catalog = data.get();
        let mut items: Vec<AnyView> = Vec::new();

        items.push(
            view! {
                <div class="flex items-center justify-between gap-2 px-2.5 py-1.5">
                    <span class="text-[11px] font-semibold uppercase tracking-wider text-muted-foreground">
                        "Models"
                    </span>
                    <button
                        type="button"
                        class="inline-flex h-7 items-center gap-1 rounded-lg px-2 text-xs font-medium text-muted-foreground transition-colors hover:bg-accent hover:text-foreground disabled:opacity-50"
                        title="Refresh discovered models"
                        disabled=move || loading.get()
                        on:click=move |ev| {
                            ev.stop_propagation();
                            data.refetch();
                        }
                    >
                        <svg
                            xmlns="http://www.w3.org/2000/svg"
                            width="12"
                            height="12"
                            viewBox="0 0 24 24"
                            fill="none"
                            stroke="currentColor"
                            stroke-width="2"
                            stroke-linecap="round"
                            stroke-linejoin="round"
                            class=move || if loading.get() { "animate-spin" } else { "" }
                            aria-hidden="true"
                        >
                            <path d="M21 12a9 9 0 1 1-9-9c2.52 0 4.93 1 6.74 2.74L21 8"/>
                            <path d="M21 3v5h-5"/>
                        </svg>
                        {move || if loading.get() { "Refreshing…" } else { "Refresh" }}
                    </button>
                </div>
            }
            .into_any(),
        );
        items.push(view! { <DropdownMenuSeparator /> }.into_any());

        match catalog {
            None => {
                items.push(
                    view! {
                        <div class="px-2.5 py-2 text-xs text-muted-foreground" role="status">
                            "Loading provider models…"
                        </div>
                    }
                    .into_any(),
                );
            }
            Some(catalog) => match catalog.providers {
                Err(error) => {
                    items.push(
                        view! {
                            <div class="max-w-xs space-y-2 px-2.5 py-2 text-xs text-destructive" role="alert">
                                <p class="break-words">"Could not load providers: " {error}</p>
                                <button
                                    type="button"
                                    class="rounded-lg border border-border px-2.5 py-1 text-foreground hover:bg-accent"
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
                            <div class="px-2.5 py-2 text-xs text-muted-foreground">
                                "No providers configured yet."
                            </div>
                        }
                        .into_any(),
                    );
                }
                Ok(list) => {
                    for entry in list {
                        let provider = entry.provider;
                        let provider_id = provider.id;
                        items.push(
                            view! { <DropdownMenuLabel>{provider.name.clone()}</DropdownMenuLabel> }
                                .into_any(),
                        );

                        match entry.models {
                            Ok(models) if models.is_empty() => {
                                items.push(
                                    view! {
                                        <div class="px-2.5 py-1.5 text-xs text-muted-foreground">
                                            "No models discovered. Enter a model ID below."
                                        </div>
                                    }
                                    .into_any(),
                                );
                            }
                            Ok(models) => {
                                for model in models {
                                    let model_id = model.id.clone();
                                    let sel_model = selected_model;
                                    let sel_provider = selected_provider;
                                    let is_selected = Signal::derive(move || {
                                        sel_provider.get() == Some(provider_id)
                                            && sel_model.get().as_deref() == Some(model_id.as_str())
                                    });
                                    let pick_id = model.id.clone();
                                    items.push(
                                        view! {
                                            <DropdownMenuItem
                                                on_select=Callback::new(move |_| {
                                                    selected_provider.set(Some(provider_id));
                                                    selected_model.set(Some(pick_id.clone()));
                                                    manual_provider.set(Some(provider_id));
                                                    remember_choice(provider_id, pick_id.clone());
                                                })
                                            >
                                                <span class="flex w-full min-w-0 items-center gap-2">
                                                    <span class="flex h-4 w-4 shrink-0 items-center justify-center text-primary">
                                                        <Show when=move || is_selected.get()>
                                                            <svg xmlns="http://www.w3.org/2000/svg" width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.5" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M20 6 9 17l-5-5"/></svg>
                                                        </Show>
                                                    </span>
                                                    <span class="truncate">{model.name.clone()}</span>
                                                </span>
                                            </DropdownMenuItem>
                                        }
                                        .into_any(),
                                    );
                                }
                            }
                            Err(error) => {
                                items.push(
                                    view! {
                                        <div class="max-w-xs space-y-2 px-2.5 py-2 text-xs text-destructive" role="alert">
                                            <p class="break-words">"Discovery failed: " {error}</p>
                                            <button
                                                type="button"
                                                class="rounded-lg border border-border px-2.5 py-1 text-foreground hover:bg-accent"
                                                on:click=move |_| data.refetch()
                                            >
                                                "Retry discovery"
                                            </button>
                                            <p class="text-muted-foreground">"You can still use an exact model ID below."</p>
                                        </div>
                                    }
                                    .into_any(),
                                );
                            }
                        }
                        items.push(view! { <DropdownMenuSeparator /> }.into_any());
                    }
                }
            },
        }

        // Only show manual model ID form when at least one provider exists.
        let has_providers_now = data
            .get_untracked()
            .and_then(|c| c.providers.ok())
            .is_some_and(|l| !l.is_empty());

        if has_providers_now {
            items.push(
                view! {
                    <div class="max-w-xs space-y-2 px-2.5 py-2" on:keydown=move |ev| ev.stop_propagation()>
                        <p class="text-xs font-semibold text-foreground">"Manual model ID"</p>
                        <p class="text-[11px] leading-snug text-muted-foreground">"For endpoints without automatic discovery."</p>
                        <select
                            class="min-h-9 w-full rounded-lg border border-input bg-background px-2.5 text-xs focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring/30"
                            aria-label="Provider for manual model"
                            on:change=move |ev| {
                                manual_provider.set(event_target_value(&ev).parse().ok());
                                manual_error.set(None);
                            }
                        >
                            {move || {
                                let providers = data.get_untracked()
                                    .and_then(|catalog| catalog.providers.ok())
                                    .unwrap_or_default();
                                providers.into_iter().map(|entry| {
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
                                }).collect::<Vec<_>>()
                            }}
                        </select>
                        <input
                            class="min-h-9 w-full rounded-lg border border-input bg-background px-2.5 text-xs focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring/30"
                            placeholder="e.g. llama3.2:latest"
                            aria-label="Exact model ID"
                            prop:value=move || manual_model.get()
                            on:input=move |ev| {
                                manual_model.set(event_target_value(&ev));
                                manual_error.set(None);
                            }
                        />
                        {move || manual_error.get().map(|error| view! {
                            <p class="break-words text-xs text-destructive" role="alert">{error}</p>
                        })}
                        <button
                            type="button"
                            class="min-h-9 w-full rounded-lg bg-secondary px-3 text-xs font-medium text-secondary-foreground transition-colors hover:bg-accent"
                            on:click=move |_| {
                                let model = manual_model.get().trim().to_string();
                                let provider_id = manual_provider.get()
                                    .or_else(|| selected_provider.get())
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
                            }
                        >
                            "Use model ID"
                        </button>
                    </div>
                }
                .into_any(),
            );
            items.push(view! { <DropdownMenuSeparator /> }.into_any());
        }

        items.push(
            view! {
                <DropdownMenuItem on_select=go_settings>
                    <span class="flex w-full items-center gap-2 text-muted-foreground">
                        <svg xmlns="http://www.w3.org/2000/svg" width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><circle cx="12" cy="12" r="3"/><path d="M19.4 15a1.65 1.65 0 0 0 .33 1.82l.06.06a2 2 0 0 1 0 2.83 2 2 0 0 1-2.83 0l-.06-.06a1.65 1.65 0 0 0-1.82-.33 1.65 1.65 0 0 0-1 1.51V21a2 2 0 0 1-2 2 2 2 0 0 1-2-2v-.09A1.65 1.65 0 0 0 9 19.4a1.65 1.65 0 0 0-1.82.33l-.06.06a2 2 0 0 1-2.83 0 2 2 0 0 1 0-2.83l.06-.06a1.65 1.65 0 0 0 .33-1.82 1.65 1.65 0 0 0-1.51-1H3a2 2 0 0 1-2-2 2 2 0 0 1 2-2h.09A1.65 1.65 0 0 0 4.6 9a1.65 1.65 0 0 0-.33-1.82l-.06-.06a2 2 0 0 1 0-2.83 2 2 0 0 1 2.83 0l.06.06a1.65 1.65 0 0 0 1.82.33H9a1.65 1.65 0 0 0 1-1.51V3a2 2 0 0 1 2-2 2 2 0 0 1 2 2v.09a1.65 1.65 0 0 0 1 1.51 1.65 1.65 0 0 0 1.82-.33l.06-.06a2 2 0 0 1 2.83 0 2 2 0 0 1 0 2.83l-.06.06a1.65 1.65 0 0 0-.33 1.82V9a1.65 1.65 0 0 0 1.51 1H21a2 2 0 0 1 2 2 2 2 0 0 1-2 2h-.09a1.65 1.65 0 0 0-1.51 1z"/></svg>
                        "Manage providers…"
                    </span>
                </DropdownMenuItem>
            }
            .into_any(),
        );
        items
    };

    view! {
        <DropdownMenu open=menu_open>
            <DropdownMenuTrigger class="inline-flex h-9 max-w-[175px] items-center justify-center rounded-xl border border-input bg-card px-3 text-xs font-medium shadow-xs transition-all hover:bg-accent hover:text-accent-foreground focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring sm:max-w-[230px] sm:text-sm">
                <span class="flex items-center gap-2 overflow-hidden">
                    <span class=move || {
                        let base = "h-2 w-2 shrink-0 rounded-full";
                        if has_model.get() {
                            format!("{base} bg-emerald-500 shadow-[0_0_6px_rgba(16,185,129,0.55)]")
                        } else if loading.get() {
                            format!("{base} bg-amber-400 animate-pulse")
                        } else {
                            format!("{base} bg-muted-foreground/40")
                        }
                    } />
                    <span class="truncate font-medium">{display_text}</span>
                    <svg xmlns="http://www.w3.org/2000/svg" width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" class="shrink-0 text-muted-foreground" aria-hidden="true"><path d="m6 9 6 6 6-6"/></svg>
                </span>
            </DropdownMenuTrigger>
            <DropdownMenuContent align=DropdownAlign::End class="max-h-[70vh] w-[min(22rem,calc(100vw-1.5rem))] overflow-y-auto scroll-area">
                {content}
            </DropdownMenuContent>
        </DropdownMenu>
    }
}
