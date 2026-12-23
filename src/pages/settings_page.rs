use crate::components::ui::classes::{BTN_OUTLINE, BTN_PRIMARY, INPUT};
use crate::components::ui::confirm::use_confirm;
use crate::components::ui::field::Field;
use crate::components::ui::modal::Modal;
use crate::components::ui::select::{Select, SelectOption};
use crate::components::ui::toast::{use_toast, ToastVariant};
use crate::models::provider::{
    ConnectionStatus, NewProvider, ProviderDto, ProviderType, UpdateProvider,
};
use crate::models::settings::AppSettings;
use crate::server::provider::{
    create_provider, delete_provider, list_providers, test_provider_connection, update_provider,
};
use crate::server::settings::{get_settings, update_settings};
use crate::theme;
use leptos::callback::Callable;
use leptos::prelude::*;
use leptos::wasm_bindgen::JsCast;
use uuid::Uuid;

#[component]
pub fn SettingsPage() -> impl IntoView {
    let toast = use_toast();
    let confirm = use_confirm();

    let active_tab = RwSignal::new("providers".to_string());

    let providers_version = RwSignal::new(0u32);
    let providers_resource = Resource::new(
        move || providers_version.get(),
        |_| async move { list_providers().await },
    );

    let settings_resource = Resource::new(|| (), |_| async move { get_settings().await });

    let theme_value = RwSignal::new(theme::DEFAULT_THEME.to_string());
    Effect::new(move |_| {
        theme_value.set(theme::get_theme());
    });

    // -- Provider dialog state ---------------------------------------------
    let provider_dialog_open = RwSignal::new(false);
    let editing_provider = RwSignal::new(Option::<ProviderDto>::None);

    let prov_form_name = RwSignal::new(String::new());
    let prov_form_type = RwSignal::new("ollama".to_string());
    let prov_form_url = RwSignal::new(String::new());
    let prov_form_key = RwSignal::new(String::new());
    let prov_key_action = RwSignal::new("keep".to_string());
    let prov_form_default = RwSignal::new(false);
    let prov_name_error = RwSignal::new(Option::<String>::None);
    let prov_url_error = RwSignal::new(Option::<String>::None);
    let prov_key_error = RwSignal::new(Option::<String>::None);
    let prov_save_error = RwSignal::new(Option::<String>::None);
    let saving = RwSignal::new(false);
    let prov_snapshot = StoredValue::new((
        String::new(),
        String::new(),
        String::new(),
        String::new(),
        String::new(),
        false,
    ));

    let is_editing_provider = Signal::derive(move || editing_provider.get().is_some());
    let provider_dialog_title = Signal::derive(move || {
        if is_editing_provider.get() {
            "Edit Provider"
        } else {
            "Add Provider"
        }
        .to_string()
    });

    let open_add_provider = Callback::new(move |_| {
        editing_provider.set(None);
        prov_form_name.set(String::new());
        prov_form_type.set("ollama".to_string());
        prov_form_url.set(String::new());
        prov_form_key.set(String::new());
        prov_key_action.set("replace".to_string());
        prov_form_default.set(false);
        prov_name_error.set(None);
        prov_url_error.set(None);
        prov_key_error.set(None);
        prov_save_error.set(None);
        prov_snapshot.set_value((
            String::new(),
            "ollama".to_string(),
            String::new(),
            String::new(),
            "replace".to_string(),
            false,
        ));
        provider_dialog_open.set(true);
    });

    let open_edit_provider = Callback::new(move |p: ProviderDto| {
        let type_str = match p.provider_type {
            ProviderType::Ollama => "ollama".to_string(),
            ProviderType::OpenAiCompatible => "openai_compatible".to_string(),
        };
        prov_snapshot.set_value((
            p.name.clone(),
            type_str.clone(),
            p.api_url.clone(),
            String::new(),
            "keep".to_string(),
            p.is_default,
        ));
        prov_form_name.set(p.name.clone());
        prov_form_type.set(type_str);
        prov_form_url.set(p.api_url.clone());
        prov_form_key.set(String::new());
        prov_key_action.set("keep".to_string());
        prov_form_default.set(p.is_default);
        editing_provider.set(Some(p));
        prov_name_error.set(None);
        prov_url_error.set(None);
        prov_key_error.set(None);
        prov_save_error.set(None);
        provider_dialog_open.set(true);
    });

    let confirm_prov_close = confirm.clone();
    let close_provider_dialog = Callback::new(move |_: ()| {
        let current = (
            prov_form_name.get_untracked(),
            prov_form_type.get_untracked(),
            prov_form_url.get_untracked(),
            prov_form_key.get_untracked(),
            prov_key_action.get_untracked(),
            prov_form_default.get_untracked(),
        );
        if current == prov_snapshot.get_value() {
            provider_dialog_open.set(false);
            editing_provider.set(None);
        } else {
            confirm_prov_close.discard(
                "You have unsaved changes to this provider. Discard them?",
                move || {
                    provider_dialog_open.set(false);
                    editing_provider.set(None);
                },
            );
        }
    });

    let toast_save = toast.clone();
    let save_provider = Callback::new(move |_| {
        let mut invalid = false;
        if prov_form_name.get().trim().is_empty() {
            prov_name_error.set(Some("Name is required".to_string()));
            invalid = true;
        }
        let url = prov_form_url.get().trim().to_string();
        if url.is_empty() {
            prov_url_error.set(Some("API URL is required".to_string()));
            invalid = true;
        } else if !url.starts_with("http://") && !url.starts_with("https://") {
            prov_url_error.set(Some("URL must start with http:// or https://".to_string()));
            invalid = true;
        }
        if invalid {
            return;
        }

        let provider_type = if prov_form_type.get() == "ollama" {
            ProviderType::Ollama
        } else {
            ProviderType::OpenAiCompatible
        };
        let key_action = prov_key_action.get();
        let key = Some(prov_form_key.get()).filter(|k| !k.is_empty());
        let editing = editing_provider.get();
        if editing.is_some()
            && provider_type == ProviderType::OpenAiCompatible
            && key_action == "replace"
            && key.is_none()
        {
            prov_key_error.set(Some(
                "Enter the replacement key, or choose Keep current key or Clear key.".to_string(),
            ));
            return;
        }
        prov_key_error.set(None);
        prov_save_error.set(None);
        let toast_inner = toast_save.clone();
        saving.set(true);

        leptos::task::spawn_local(async move {
            let result = if let Some(existing) = editing {
                let api_key = match (provider_type.clone(), key_action.as_str()) {
                    (ProviderType::Ollama, _) | (_, "clear") => Some(None),
                    (_, "replace") => Some(key),
                    _ => None,
                };
                update_provider(UpdateProvider {
                    id: existing.id,
                    name: Some(prov_form_name.get_untracked()),
                    provider_type: Some(provider_type),
                    api_url: Some(prov_form_url.get_untracked()),
                    api_key,
                    is_default: Some(prov_form_default.get_untracked()),
                })
                .await
                .map(|_| "Provider updated")
            } else {
                create_provider(NewProvider {
                    name: prov_form_name.get_untracked(),
                    provider_type,
                    api_url: prov_form_url.get_untracked(),
                    api_key: key,
                    is_default: prov_form_default.get_untracked(),
                })
                .await
                .map(|_| "Provider added")
            };

            saving.set(false);
            match result {
                Ok(msg) => {
                    toast_inner.success(msg);
                    provider_dialog_open.set(false);
                    editing_provider.set(None);
                    providers_version.update(|v| *v += 1);
                }
                Err(e) => {
                    let message = format!("Save failed: {e}");
                    prov_save_error.set(Some(message.clone()));
                    toast_inner.error(message);
                }
            }
        });
    });

    let toast_delete = toast.clone();
    let confirm_delete_prov = confirm.clone();
    let request_delete_provider = Callback::new(move |(id, name): (Uuid, String)| {
        let toast_inner = toast_delete.clone();
        confirm_delete_prov.destructive(
            "Remove provider?",
            format!("This removes \"{name}\" and its saved credentials from NanoRP."),
            "Remove",
            move || {
                let toast_inner = toast_inner.clone();
                leptos::task::spawn_local(async move {
                    match delete_provider(id).await {
                        Ok(()) => {
                            toast_inner.success("Provider removed");
                            providers_version.update(|v| *v += 1);
                        }
                        Err(e) => toast_inner.error(format!("Delete failed: {e}")),
                    }
                });
            },
        );
    });

    let statuses = RwSignal::new(std::collections::HashMap::<Uuid, ConnectionStatus>::new());
    let toast_test = toast.clone();
    let test_connection = Callback::new(move |id: Uuid| {
        statuses.update(|m| {
            m.insert(id, ConnectionStatus::Testing);
        });
        let toast_inner = toast_test.clone();
        leptos::task::spawn_local(async move {
            match test_provider_connection(id).await {
                Ok(status) => {
                    match &status {
                        ConnectionStatus::Connected => toast_inner.success("Connected"),
                        ConnectionStatus::Failed(reason) => {
                            toast_inner.custom(
                                "Connection failed",
                                Some(reason.clone()),
                                ToastVariant::Error,
                                5000,
                            );
                        }
                        ConnectionStatus::Testing => {}
                    }
                    statuses.update(|m| {
                        m.insert(id, status);
                    });
                }
                Err(e) => {
                    statuses.update(|m| {
                        m.insert(id, ConnectionStatus::Failed(e.to_string()));
                    });
                    toast_inner.error(format!("Test failed: {e}"));
                }
            }
        });
    });

    // -- General & Chat settings state -------------------------------------
    let settings_draft = RwSignal::new(AppSettings::default());
    let settings_saved_sig = RwSignal::new(AppSettings::default());
    let max_tokens_input = RwSignal::new(String::new());
    let max_tokens_error = RwSignal::new(Option::<String>::None);
    let settings_save_status = RwSignal::new(Option::<String>::None);
    let settings_save_error = RwSignal::new(Option::<String>::None);

    let reset_draft_to_saved = move || {
        let saved = settings_saved_sig.get_untracked();
        max_tokens_input.set(saved.max_tokens.map(|v| v.to_string()).unwrap_or_default());
        max_tokens_error.set(None);
        settings_save_status.set(None);
        settings_save_error.set(None);
        settings_draft.set(saved);
    };

    Effect::new(move |_| {
        if let Some(Ok(s)) = settings_resource.get() {
            settings_saved_sig.set(s.clone());
            max_tokens_input.set(s.max_tokens.map(|v| v.to_string()).unwrap_or_default());
            max_tokens_error.set(
                (s.max_tokens == Some(0))
                    .then(|| "Max tokens must be greater than zero, or left blank.".to_string()),
            );
            settings_draft.set(s);
        }
    });

    let settings_dirty = Signal::derive(move || {
        settings_draft.get() != settings_saved_sig.get() || max_tokens_error.get().is_some()
    });

    let toast_settings = toast.clone();
    let general_saving = RwSignal::new(false);
    let save_general = Callback::new(move |_| {
        if active_tab.get_untracked() == "chat" && max_tokens_error.get_untracked().is_some() {
            settings_save_error.set(Some("Fix Max tokens before saving settings.".to_string()));
            settings_save_status.set(None);
            return;
        }
        let draft = settings_draft.get();
        let toast_inner = toast_settings.clone();
        general_saving.set(true);
        settings_save_status.set(None);
        settings_save_error.set(None);
        leptos::task::spawn_local(async move {
            let res = update_settings(draft.clone()).await;
            general_saving.set(false);
            match res {
                Ok(()) => {
                    settings_saved_sig.set(draft);
                    settings_save_status.set(Some("Settings saved.".to_string()));
                    settings_save_error.set(None);
                    toast_inner.success("Settings saved");
                }
                Err(e) => {
                    let message = format!("Save failed: {e}");
                    settings_save_error.set(Some(message.clone()));
                    settings_save_status.set(None);
                    toast_inner.error(message);
                }
            }
        });
    });

    let confirm_tab = confirm.clone();
    let switch_tab = Callback::new(move |id: &'static str| {
        if active_tab.get_untracked() == id {
            return;
        }
        let leaving_editable = matches!(active_tab.get_untracked().as_str(), "general" | "chat");
        let dirty = leaving_editable && settings_dirty.get_untracked();
        if dirty {
            confirm_tab.discard(
                "You have unsaved settings changes. Switching tabs will discard them.",
                move || {
                    reset_draft_to_saved();
                    active_tab.set(id.to_string());
                },
            );
        } else {
            settings_save_status.set(None);
            settings_save_error.set(None);
            active_tab.set(id.to_string());
        }
    });

    let set_theme = Callback::new(move |t: String| {
        theme_value.set(t.clone());
        theme::set_theme(&t);
    });

    view! {
        <div class="flex h-full flex-col overflow-y-auto scroll-area">
            <div class="mx-auto w-full max-w-4xl px-4 py-6 sm:px-6 sm:py-8 lg:px-8">
                <div class="mb-6 sm:mb-8">
                    <h1 class="text-2xl font-bold tracking-tight sm:text-3xl">"Settings"</h1>
                    <p class="mt-1 text-sm text-muted-foreground">
                        "Manage providers, defaults, and how NanoRP looks."
                    </p>
                </div>

                <div class="flex flex-col gap-6 lg:flex-row lg:gap-8">
                    <nav aria-label="Settings sections" role="tablist" class="grid grid-cols-2 gap-1.5 sm:grid-cols-4 lg:flex lg:w-52 lg:shrink-0 lg:flex-col">
                        <SettingsNavItem
                            id="providers" active=active_tab on_select=switch_tab label="Providers"
                            icon=view! {
                                <svg xmlns="http://www.w3.org/2000/svg" width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><rect width="20" height="8" x="2" y="2" rx="2"/><rect width="20" height="8" x="2" y="14" rx="2"/><path d="M6 6h.01M6 18h.01"/></svg>
                            }.into_any()
                        />
                        <SettingsNavItem
                            id="general" active=active_tab on_select=switch_tab label="General"
                            icon=view! {
                                <svg xmlns="http://www.w3.org/2000/svg" width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M20 7h-9M14 17H5"/><circle cx="17" cy="17" r="3"/><circle cx="7" cy="7" r="3"/></svg>
                            }.into_any()
                        />
                        <SettingsNavItem
                            id="chat" active=active_tab on_select=switch_tab label="Chat"
                            icon=view! {
                                <svg xmlns="http://www.w3.org/2000/svg" width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M7.9 20A9 9 0 1 0 4 16.1L2 22Z"/></svg>
                            }.into_any()
                        />
                        <SettingsNavItem
                            id="appearance" active=active_tab on_select=switch_tab label="Appearance"
                            icon=view! {
                                <svg xmlns="http://www.w3.org/2000/svg" width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><circle cx="13.5" cy="6.5" r=".5" fill="currentColor"/><circle cx="17.5" cy="10.5" r=".5" fill="currentColor"/><circle cx="8.5" cy="7.5" r=".5" fill="currentColor"/><circle cx="6.5" cy="12.5" r=".5" fill="currentColor"/><path d="M12 2C6.5 2 2 6.5 2 12s4.5 10 10 10c.926 0 1.648-.746 1.648-1.688 0-.437-.18-.835-.437-1.125-.29-.289-.438-.652-.438-1.125a1.64 1.64 0 0 1 1.668-1.668h1.996c3.051 0 5.555-2.503 5.555-5.554C21.965 6.012 17.461 2 12 2z"/></svg>
                            }.into_any()
                        />
                    </nav>

                    <div class="min-w-0 flex-1">
                        // ---- Providers ----
                        <Show when=move || active_tab.get() == "providers">
                            <SettingsSection
                                id="settings-panel-providers"
                                title="LLM Providers"
                                description="Connect to Ollama or any OpenAI-compatible endpoint. You can switch between them at any time."
                            >
                                <div class="space-y-3">
                                    <Transition fallback=|| view! { <ProvidersSkeleton /> }>
                                        {move || Suspend::new(async move {
                                            match providers_resource.await {
                                                Ok(list) if list.is_empty() => view! { <ProvidersEmpty /> }.into_any(),
                                                Ok(list) => view! {
                                                    <div class="space-y-3">
                                                        {list.into_iter().map(|p| view! {
                                                            <ProviderCard
                                                                provider=p
                                                                statuses=statuses
                                                                on_edit=open_edit_provider
                                                                on_delete=request_delete_provider
                                                                on_test=test_connection
                                                            />
                                                        }).collect::<Vec<_>>()}
                                                    </div>
                                                }.into_any(),
                                                Err(e) => view! {
                                                    <div role="alert" class="space-y-3 rounded-2xl border border-destructive/30 bg-destructive/8 p-4 text-sm text-destructive">
                                                        <p class="break-words">"Failed to load providers: " {e.to_string()}</p>
                                                        <button type="button" class=BTN_OUTLINE on:click=move |_| providers_version.update(|v| *v += 1)>"Retry"</button>
                                                    </div>
                                                }.into_any(),
                                            }
                                        })}
                                    </Transition>

                                    <button
                                        type="button"
                                        class="mt-1 inline-flex min-h-12 w-full items-center justify-center gap-2 rounded-2xl border border-dashed border-border bg-card/50 px-4 py-3 text-sm font-medium text-muted-foreground transition-all hover:border-primary/50 hover:bg-primary/6 hover:text-primary"
                                        on:click=move |_| open_add_provider.run(())
                                    >
                                        <svg xmlns="http://www.w3.org/2000/svg" width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M5 12h14M12 5v14"/></svg>
                                        "Add provider"
                                    </button>
                                </div>
                            </SettingsSection>
                        </Show>

                        // ---- General ----
                        <Show when=move || active_tab.get() == "general">
                            <SettingsSection
                                id="settings-panel-general"
                                title="General"
                                description="Your name and system prompt are applied whenever a reply is generated."
                            >
                                <Transition fallback=|| view! {
                                    <div class="space-y-6">
                                        <div class="h-16 animate-pulse rounded-2xl bg-muted"></div>
                                        <div class="h-40 animate-pulse rounded-2xl bg-muted"></div>
                                    </div>
                                }>
                                    {move || Suspend::new(async move {
                                        let _ = settings_resource.await;
                                        view! {
                                            <div class="space-y-6 rounded-2xl border border-border/80 bg-card p-5 shadow-xs sm:p-6">
                                                <Field
                                                    label="Your name"
                                                    for_id="set-user-name"
                                                    hint="Used to replace the {{user}} placeholder in prompts."
                                                >
                                                    <input
                                                        id="set-user-name"
                                                        class=INPUT
                                                        placeholder="User"
                                                        prop:value=move || settings_draft.get().user_name
                                                        on:input=move |ev| {
                                                            let input = ev.target().unwrap().unchecked_into::<leptos::web_sys::HtmlInputElement>();
                                                            settings_draft.update(|s| s.user_name = input.value());
                                                            settings_save_status.set(None);
                                                            settings_save_error.set(None);
                                                        }
                                                    />
                                                </Field>

                                                <Field
                                                    label="Default system prompt"
                                                    for_id="set-system-prompt"
                                                    hint="Used when a character doesn't define its own. Supports {{char}} and {{user}}."
                                                >
                                                    <textarea
                                                        id="set-system-prompt"
                                                        class=format!("{} min-h-[160px] resize-y leading-relaxed", INPUT)
                                                        prop:value=move || settings_draft.get().default_system_prompt
                                                        on:input=move |ev| {
                                                            let input = ev.target().unwrap().unchecked_into::<leptos::web_sys::HtmlTextAreaElement>();
                                                            settings_draft.update(|s| s.default_system_prompt = input.value());
                                                            settings_save_status.set(None);
                                                            settings_save_error.set(None);
                                                        }
                                                    />
                                                </Field>

                                                <SettingsSaveBar
                                                    dirty=settings_dirty
                                                    saving=general_saving.into()
                                                    blocked=Signal::derive(|| false)
                                                    status=settings_save_status.into()
                                                    error=settings_save_error.into()
                                                    on_reset=Callback::new(move |_| reset_draft_to_saved())
                                                    on_save=save_general
                                                />
                                            </div>
                                        }
                                    })}
                                </Transition>
                            </SettingsSection>
                        </Show>

                        // ---- Chat / generation ----
                        <Show when=move || active_tab.get() == "chat">
                            <SettingsSection
                                id="settings-panel-chat"
                                title="Chat & Sampling"
                                description="Control how responses are generated and displayed."
                            >
                                <Transition fallback=|| view! {
                                    <div class="space-y-6">
                                        <div class="h-16 animate-pulse rounded-2xl bg-muted"></div>
                                        <div class="h-24 animate-pulse rounded-2xl bg-muted"></div>
                                    </div>
                                }>
                                    {move || Suspend::new(async move {
                                        let _ = settings_resource.await;
                                        view! {
                                            <div class="space-y-6 rounded-2xl border border-border/80 bg-card p-5 shadow-xs sm:p-6">
                                                <ToggleRow
                                                    title="Show reasoning"
                                                    description="Display the model's thinking process in a collapsible panel for reasoning models."
                                                    checked=Signal::derive(move || settings_draft.get().render_thinking)
                                                    on_toggle=Callback::new(move |checked: bool| {
                                                        settings_draft.update(|s| s.render_thinking = checked);
                                                        settings_save_status.set(None);
                                                        settings_save_error.set(None);
                                                    })
                                                />

                                                <SliderField
                                                    label="Temperature"
                                                    hint="Higher values make output more creative; lower values make it more focused."
                                                    min=0.0 max=2.0 step=0.05
                                                    value=Signal::derive(move || settings_draft.get().temperature)
                                                    on_input=Callback::new(move |v: f32| {
                                                        settings_draft.update(|s| s.temperature = v);
                                                        settings_save_status.set(None);
                                                        settings_save_error.set(None);
                                                    })
                                                />

                                                <SliderField
                                                    label="Top-p (nucleus sampling)"
                                                    hint="Limits sampling to the most likely tokens. Set to 1.0 to disable."
                                                    min=0.0 max=1.0 step=0.01
                                                    value=Signal::derive(move || settings_draft.get().top_p)
                                                    on_input=Callback::new(move |v: f32| {
                                                        settings_draft.update(|s| s.top_p = v);
                                                        settings_save_status.set(None);
                                                        settings_save_error.set(None);
                                                    })
                                                />

                                                <Field
                                                    label="Max tokens"
                                                    for_id="set-max-tokens"
                                                    hint="Maximum length of a reply. Leave empty for the provider default."
                                                    error=Signal::derive(move || max_tokens_error.get().unwrap_or_default())
                                                >
                                                    <input
                                                        id="set-max-tokens"
                                                        class=INPUT
                                                        r#type="number"
                                                        min="1"
                                                        placeholder="Unlimited"
                                                        prop:value=move || max_tokens_input.get()
                                                        aria-invalid=move || max_tokens_error.get().is_some().to_string()
                                                        on:input=move |ev| {
                                                            let input = ev.target().unwrap().unchecked_into::<leptos::web_sys::HtmlInputElement>();
                                                            let val = input.value();
                                                            max_tokens_input.set(val.clone());
                                                            settings_save_status.set(None);
                                                            settings_save_error.set(None);
                                                            let trimmed = val.trim();
                                                            if trimmed.is_empty() {
                                                                max_tokens_error.set(None);
                                                                settings_draft.update(|s| s.max_tokens = None);
                                                            } else {
                                                                match trimmed.parse::<u32>() {
                                                                    Ok(value) if value > 0 => {
                                                                        max_tokens_error.set(None);
                                                                        settings_draft.update(|s| s.max_tokens = Some(value));
                                                                    }
                                                                    _ => {
                                                                        max_tokens_error.set(Some(
                                                                            "Enter a whole number greater than zero and no larger than 4,294,967,295, or leave it blank.".to_string()
                                                                        ));
                                                                    }
                                                                }
                                                            }
                                                        }
                                                    />
                                                </Field>

                                                <SettingsSaveBar
                                                    dirty=settings_dirty
                                                    saving=general_saving.into()
                                                    blocked=Signal::derive(move || max_tokens_error.get().is_some())
                                                    status=settings_save_status.into()
                                                    error=settings_save_error.into()
                                                    on_reset=Callback::new(move |_| reset_draft_to_saved())
                                                    on_save=save_general
                                                />
                                            </div>
                                        }
                                    })}
                                </Transition>
                            </SettingsSection>
                        </Show>

                        // ---- Appearance ----
                        <Show when=move || active_tab.get() == "appearance">
                            <SettingsSection
                                id="settings-panel-appearance"
                                title="Appearance"
                                description="Customize the look and feel. Your choice is saved on this device."
                            >
                                <div class="rounded-2xl border border-border/80 bg-card p-5 shadow-xs sm:p-6">
                                    <p class="mb-3.5 text-sm font-semibold">"Theme"</p>
                                    <div class="grid grid-cols-1 gap-3 sm:grid-cols-3">
                                        <ThemeOption value="light" label="Light" current=theme_value on_select=set_theme />
                                        <ThemeOption value="dark" label="Dark" current=theme_value on_select=set_theme />
                                        <ThemeOption value="system" label="System" current=theme_value on_select=set_theme />
                                    </div>
                                </div>
                            </SettingsSection>
                        </Show>
                    </div>
                </div>
            </div>

            // ---- Provider add/edit dialog ----
            <Modal
                open=provider_dialog_open
                label=provider_dialog_title
                class="max-w-lg p-5 sm:p-6"
                on_close=close_provider_dialog
            >
                <div class="flex items-start justify-between gap-3">
                    <div>
                        <h2 class="text-lg font-bold tracking-tight">{provider_dialog_title}</h2>
                        <p class="mt-0.5 text-xs text-muted-foreground">
                            "Configure how NanoRP reaches your model server."
                        </p>
                    </div>
                    <button
                        type="button"
                        class="-mr-1.5 -mt-1.5 inline-flex h-9 w-9 shrink-0 items-center justify-center rounded-xl text-muted-foreground transition-colors hover:bg-accent hover:text-foreground"
                        aria-label="Close"
                        on:click=move |_| close_provider_dialog.run(())
                    >
                        <svg xmlns="http://www.w3.org/2000/svg" width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M18 6 6 18"/><path d="m6 6 12 12"/></svg>
                    </button>
                </div>

                <div class="mt-5 space-y-4">
                    <Field
                        label="Name"
                        for_id="prov-name"
                        error=Signal::derive(move || prov_name_error.get().unwrap_or_default())
                    >
                        <input
                            id="prov-name"
                            class=INPUT
                            placeholder="e.g. Local Ollama"
                            prop:value=move || prov_form_name.get()
                            on:input=move |ev| {
                                let input = ev.target().unwrap().unchecked_into::<leptos::web_sys::HtmlInputElement>();
                                prov_form_name.set(input.value());
                                if !prov_form_name.get_untracked().trim().is_empty() {
                                    prov_name_error.set(None);
                                }
                            }
                        />
                    </Field>

                    <Field label="Type" for_id="prov-type">
                        <Select
                            id="prov-type"
                            value=prov_form_type
                            options=vec![
                                SelectOption::new("ollama", "Ollama"),
                                SelectOption::new("openai_compatible", "OpenAI Compatible"),
                            ]
                        />
                    </Field>

                    <Field
                        label="API URL"
                        for_id="prov-url"
                        error=Signal::derive(move || prov_url_error.get().unwrap_or_default())
                    >
                        <input
                            id="prov-url"
                            class=INPUT
                            placeholder=move || if prov_form_type.get() == "ollama" {
                                "http://localhost:11434"
                            } else {
                                "https://api.openai.com/v1"
                            }
                            prop:value=move || prov_form_url.get()
                            on:input=move |ev| {
                                let input = ev.target().unwrap().unchecked_into::<leptos::web_sys::HtmlInputElement>();
                                prov_form_url.set(input.value());
                                prov_url_error.set(None);
                            }
                        />
                    </Field>

                    <Show when=move || prov_form_type.get() == "openai_compatible">
                        <Show when=move || editing_provider.get().is_some()>
                            <Field
                                label="Saved API key"
                                for_id="prov-key-action"
                                hint="The existing key is never sent back to this browser."
                            >
                                <Select
                                    id="prov-key-action"
                                    value=prov_key_action
                                    options=vec![
                                        SelectOption::new("keep", "Keep current key"),
                                        SelectOption::new("replace", "Replace key"),
                                        SelectOption::new("clear", "Clear key"),
                                    ]
                                />
                            </Field>
                        </Show>
                        <Show when=move || editing_provider.get().is_none() || prov_key_action.get() == "replace">
                            <Field
                                label="API Key"
                                for_id="prov-key"
                                hint="Stored encrypted on the server. Sent only to the endpoint above."
                                error=Signal::derive(move || prov_key_error.get().unwrap_or_default())
                            >
                                <input
                                    type="password"
                                    id="prov-key"
                                    class=INPUT
                                    autocomplete="new-password"
                                    placeholder="sk-..."
                                    prop:value=move || prov_form_key.get()
                                    on:input=move |ev| {
                                        let input = ev.target().unwrap().unchecked_into::<leptos::web_sys::HtmlInputElement>();
                                        prov_form_key.set(input.value());
                                        prov_key_error.set(None);
                                    }
                                />
                            </Field>
                        </Show>
                        <p class="-mt-2 text-xs text-muted-foreground">
                            {move || match (editing_provider.get().is_some(), prov_key_action.get().as_str()) {
                                (true, "clear") => "The saved key will be removed when you save.",
                                (true, "keep") => "No key change will be made.",
                                _ => "Leave blank only when this endpoint does not require a key.",
                            }}
                        </p>
                    </Show>

                    <ToggleRow
                        title="Set as default provider"
                        description="Used automatically when starting new chats."
                        checked=prov_form_default.into()
                        on_toggle=Callback::new(move |val: bool| prov_form_default.set(val))
                    />
                </div>

                {move || prov_save_error.get().map(|error| view! {
                    <p role="alert" class="mt-4 break-words rounded-xl border border-destructive/30 bg-destructive/10 p-3 text-xs font-medium text-destructive">
                        {error}
                    </p>
                })}

                <div class="mt-6 flex flex-col-reverse gap-2 sm:flex-row sm:justify-end">
                    <button type="button" class=format!("{} w-full sm:w-auto", BTN_OUTLINE) on:click=move |_| close_provider_dialog.run(())>
                        "Cancel"
                    </button>
                    <button
                        type="button"
                        class=format!("{} w-full sm:w-auto", BTN_PRIMARY)
                        disabled=move || saving.get()
                        on:click=move |_| save_provider.run(())
                    >
                        {move || if saving.get() { "Saving…" } else { "Save provider" }}
                    </button>
                </div>
            </Modal>
        </div>
    }
}

// ---------------------------------------------------------------------------
// Sub-components
// ---------------------------------------------------------------------------

#[component]
fn SettingsSaveBar(
    dirty: Signal<bool>,
    saving: Signal<bool>,
    blocked: Signal<bool>,
    status: Signal<Option<String>>,
    error: Signal<Option<String>>,
    on_reset: Callback<()>,
    on_save: Callback<()>,
) -> impl IntoView {
    view! {
        <div class="space-y-3 border-t border-border/70 pt-4" aria-live="polite">
            {move || status.get().map(|message| view! {
                <p class="text-xs font-medium text-emerald-600 dark:text-emerald-400">{message}</p>
            })}
            {move || error.get().map(|message| view! {
                <p role="alert" class="break-words text-xs font-medium text-destructive">{message}</p>
            })}
            <div class="flex flex-col gap-2.5 sm:flex-row sm:items-center sm:justify-between">
                <div>
                    <Show when=move || dirty.get()>
                        <span class="inline-flex items-center gap-1.5 rounded-full bg-amber-500/12 px-2.5 py-1 text-xs font-medium text-amber-700 dark:text-amber-400">
                            <span class="h-1.5 w-1.5 rounded-full bg-amber-500" />
                            "Unsaved changes"
                        </span>
                    </Show>
                </div>
                <div class="flex flex-col-reverse gap-2 sm:flex-row sm:items-center">
                    <Show when=move || dirty.get()>
                        <button
                            type="button"
                            class=format!("{} w-full sm:w-auto", BTN_OUTLINE)
                            disabled=move || saving.get()
                            on:click=move |_| on_reset.run(())
                        >
                            "Reset"
                        </button>
                    </Show>
                    <button
                        type="button"
                        class=format!("{} w-full sm:w-auto", BTN_PRIMARY)
                        disabled=move || saving.get() || blocked.get() || !dirty.get()
                        on:click=move |_| on_save.run(())
                    >
                        {move || if saving.get() { "Saving…" } else { "Save changes" }}
                    </button>
                </div>
            </div>
        </div>
    }
}

#[component]
fn ToggleRow(
    title: &'static str,
    description: &'static str,
    checked: Signal<bool>,
    on_toggle: Callback<bool>,
) -> impl IntoView {
    view! {
        <button
            type="button"
            role="switch"
            aria-checked=move || checked.get().to_string()
            class="flex w-full items-center justify-between gap-4 rounded-xl border border-border/80 bg-background/60 p-3.5 text-left transition-colors hover:bg-accent/50 focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring"
            on:click=move |_| on_toggle.run(!checked.get_untracked())
        >
            <span class="min-w-0">
                <span class="block text-sm font-medium text-foreground">{title}</span>
                <span class="mt-0.5 block text-xs leading-relaxed text-muted-foreground">{description}</span>
            </span>
            <span
                class=move || format!(
                    "relative inline-flex h-6 w-11 shrink-0 items-center rounded-full transition-colors {}",
                    if checked.get() { "bg-primary" } else { "bg-muted-foreground/30" }
                )
                aria-hidden="true"
            >
                <span
                    class=move || format!(
                        "inline-block h-4.5 w-4.5 rounded-full bg-white shadow-sm transition-transform {}",
                        if checked.get() { "translate-x-5.5" } else { "translate-x-1" }
                    )
                />
            </span>
        </button>
    }
}

#[component]
fn SettingsNavItem(
    id: &'static str,
    active: RwSignal<String>,
    on_select: Callback<&'static str>,
    label: &'static str,
    icon: AnyView,
) -> impl IntoView {
    let is_active = Signal::derive(move || active.get() == id);
    view! {
        <button
            type="button"
            class=move || {
                let base = "flex min-h-10 items-center justify-center gap-2 rounded-xl px-3 py-2 text-sm font-medium \
                            transition-colors whitespace-nowrap w-full lg:justify-start lg:text-left";
                if is_active.get() {
                    format!("{} bg-primary/12 text-primary", base)
                } else {
                    format!("{} text-muted-foreground hover:bg-accent/70 hover:text-foreground", base)
                }
            }
            role="tab"
            id=format!("settings-tab-{id}")
            aria-controls=format!("settings-panel-{id}")
            aria-selected=move || is_active.get().to_string()
            aria-current=move || if is_active.get() { "page" } else { "false" }
            on:click=move |_| on_select.run(id)
        >
            <span class="shrink-0">{icon}</span>
            {label}
        </button>
    }
}

#[component]
fn SettingsSection(
    id: &'static str,
    title: &'static str,
    description: &'static str,
    children: Children,
) -> impl IntoView {
    view! {
        <div id=id role="tabpanel" aria-labelledby=id.replace("panel", "tab") class="animate-fade-in">
            <div class="mb-4">
                <h2 class="text-lg font-semibold tracking-tight">{title}</h2>
                <p class="mt-0.5 text-sm text-muted-foreground">{description}</p>
            </div>
            {children()}
        </div>
    }
}

#[component]
fn SliderField(
    label: &'static str,
    #[prop(optional)] hint: &'static str,
    min: f32,
    max: f32,
    step: f32,
    value: Signal<f32>,
    on_input: Callback<f32>,
) -> impl IntoView {
    view! {
        <div class="space-y-2">
            <div class="flex items-center justify-between gap-2">
                <label class="text-sm font-medium">{label}</label>
                <span class="rounded-lg bg-primary/10 px-2 py-0.5 font-mono text-xs font-semibold tabular-nums text-primary">
                    {move || format!("{:.2}", value.get())}
                </span>
            </div>
            {(!hint.is_empty()).then(|| view! {
                <p class="text-xs leading-relaxed text-muted-foreground">{hint}</p>
            })}
            <input
                type="range"
                min=min.to_string()
                max=max.to_string()
                step=step.to_string()
                aria-label=label
                prop:value=move || value.get().to_string()
                class="range-slider w-full cursor-pointer"
                on:input=move |ev| {
                    let input = ev.target().unwrap().unchecked_into::<leptos::web_sys::HtmlInputElement>();
                    if let Ok(v) = input.value().parse::<f32>() {
                        on_input.run(v);
                    }
                }
            />
        </div>
    }
}

#[component]
fn ThemeOption(
    value: &'static str,
    label: &'static str,
    current: RwSignal<String>,
    on_select: Callback<String>,
) -> impl IntoView {
    let is_active = Signal::derive(move || current.get() == value);

    let preview = match value {
        "light" => view! {
            <div class="flex h-full w-full flex-col gap-1.5 rounded-lg bg-[#f8fafc] p-2.5">
                <div class="flex items-center gap-1.5">
                    <div class="h-2 w-2 rounded-full bg-[#0e8db8]"></div>
                    <div class="h-1.5 w-10 rounded-full bg-slate-800"></div>
                </div>
                <div class="h-1.5 w-14 rounded-full bg-slate-300"></div>
                <div class="mt-auto h-4 w-full rounded-md border border-slate-200 bg-white"></div>
            </div>
        }
        .into_any(),
        "dark" => view! {
            <div class="flex h-full w-full flex-col gap-1.5 rounded-lg bg-[#0b101b] p-2.5">
                <div class="flex items-center gap-1.5">
                    <div class="h-2 w-2 rounded-full bg-[#14c8e8]"></div>
                    <div class="h-1.5 w-10 rounded-full bg-slate-100"></div>
                </div>
                <div class="h-1.5 w-14 rounded-full bg-slate-600"></div>
                <div class="mt-auto h-4 w-full rounded-md border border-slate-800 bg-[#121929]"></div>
            </div>
        }
        .into_any(),
        _ => view! {
            <div class="flex h-full w-full overflow-hidden rounded-lg">
                <div class="flex w-1/2 flex-col gap-1.5 bg-[#f8fafc] p-2.5">
                    <div class="h-1.5 w-6 rounded-full bg-slate-800"></div>
                    <div class="mt-auto h-4 w-full rounded border border-slate-200 bg-white"></div>
                </div>
                <div class="flex w-1/2 flex-col gap-1.5 bg-[#0b101b] p-2.5">
                    <div class="h-1.5 w-6 rounded-full bg-slate-100"></div>
                    <div class="mt-auto h-4 w-full rounded border border-slate-800 bg-[#121929]"></div>
                </div>
            </div>
        }
        .into_any(),
    };

    view! {
        <button
            type="button"
            class=move || {
                let base = "group relative flex flex-col gap-3 rounded-2xl border-2 p-3 text-left transition-all";
                if is_active.get() {
                    format!("{} border-primary bg-primary/5 ring-2 ring-primary/15", base)
                } else {
                    format!("{} border-border hover:border-muted-foreground/40", base)
                }
            }
            aria-pressed=move || is_active.get().to_string()
            on:click=move |_| on_select.run(value.to_string())
        >
            <div class="h-20 w-full overflow-hidden rounded-lg border border-border/60 shadow-xs">
                {preview}
            </div>
            <div class="flex items-center justify-between px-0.5">
                <span class="text-sm font-medium">{label}</span>
                <span
                    class=move || {
                        let base = "flex h-4 w-4 items-center justify-center rounded-full border transition-colors";
                        if is_active.get() {
                            format!("{} border-primary bg-primary text-primary-foreground", base)
                        } else {
                            format!("{} border-muted-foreground/40", base)
                        }
                    }
                >
                    <Show when=move || is_active.get()>
                        <svg xmlns="http://www.w3.org/2000/svg" width="10" height="10" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="3" stroke-linecap="round" stroke-linejoin="round"><path d="M20 6 9 17l-5-5"/></svg>
                    </Show>
                </span>
            </div>
        </button>
    }
}

#[component]
fn ProviderCard(
    provider: ProviderDto,
    statuses: RwSignal<std::collections::HashMap<Uuid, ConnectionStatus>>,
    on_edit: Callback<ProviderDto>,
    on_delete: Callback<(Uuid, String)>,
    on_test: Callback<Uuid>,
) -> impl IntoView {
    let p_id = provider.id;
    let prov_type_str = match provider.provider_type {
        ProviderType::Ollama => "Ollama",
        ProviderType::OpenAiCompatible => "OpenAI Compatible",
    };
    let p_name = provider.name.clone();
    let p_name_del = provider.name.clone();
    let p_url = provider.api_url.clone();
    let p_has_api_key = provider.has_api_key;
    let p_is_default = provider.is_default;
    let p_for_edit = provider.clone();

    let dot = move || match statuses.get().get(&p_id) {
        Some(ConnectionStatus::Connected) => {
            "bg-emerald-500 shadow-[0_0_6px_rgba(16,185,129,0.55)]"
        }
        Some(ConnectionStatus::Failed(_)) => "bg-destructive",
        Some(ConnectionStatus::Testing) => "bg-amber-400 animate-pulse",
        None => "bg-muted-foreground/40",
    };
    let testing = move || matches!(statuses.get().get(&p_id), Some(ConnectionStatus::Testing));

    view! {
        <div class="rounded-2xl border border-border/80 bg-card p-4 text-card-foreground shadow-xs transition-all hover:border-border hover:shadow-sm">
            <div class="flex items-start justify-between gap-3">
                <div class="flex min-w-0 items-start gap-3">
                    <span class=move || format!("mt-1.5 flex h-2.5 w-2.5 shrink-0 rounded-full {}", dot()) />
                    <div class="min-w-0">
                        <div class="flex flex-wrap items-center gap-2">
                            <h3 class="truncate text-sm font-semibold">{p_name}</h3>
                            {p_is_default.then(|| view! {
                                <span class="inline-flex shrink-0 items-center rounded-full bg-primary/12 px-2 py-0.5 text-[11px] font-semibold text-primary">
                                    "Default"
                                </span>
                            })}
                        </div>
                        <p class="mt-0.5 break-all select-text text-xs text-muted-foreground">
                            {prov_type_str} " · " <span class="touch-auto font-mono text-[11px]">{p_url}</span>
                        </p>
                        {p_has_api_key.then(|| view! {
                            <p class="mt-1 inline-flex items-center gap-1 text-[11px] text-muted-foreground">
                                <svg xmlns="http://www.w3.org/2000/svg" width="11" height="11" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><rect width="18" height="11" x="3" y="11" rx="2" ry="2"/><path d="M7 11V7a5 5 0 0 1 10 0v4"/></svg>
                                "API key encrypted at rest"
                            </p>
                        })}
                    </div>
                </div>

                <div class="flex shrink-0 items-center gap-1">
                    <button
                        type="button"
                        class="inline-flex h-8 w-8 items-center justify-center rounded-lg text-muted-foreground transition-colors hover:bg-accent hover:text-foreground"
                        title="Edit"
                        aria-label="Edit provider"
                        on:click=move |_| on_edit.run(p_for_edit.clone())
                    >
                        <svg xmlns="http://www.w3.org/2000/svg" width="15" height="15" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M11 4H4a2 2 0 0 0-2 2v14a2 2 0 0 0 2 2h14a2 2 0 0 0 2-2v-7"/><path d="M18.5 2.5a2.12 2.12 0 0 1 3 3L12 15l-4 1 1-4Z"/></svg>
                    </button>
                    <button
                        type="button"
                        class="inline-flex h-8 w-8 items-center justify-center rounded-lg text-muted-foreground transition-colors hover:bg-destructive/12 hover:text-destructive"
                        title="Remove provider"
                        aria-label="Remove provider"
                        on:click=move |_| on_delete.run((p_id, p_name_del.clone()))
                    >
                        <svg xmlns="http://www.w3.org/2000/svg" width="15" height="15" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M3 6h18"/><path d="M19 6v14c0 1-1 2-2 2H7c-1 0-2-1-2-2V6"/><path d="M8 6V4c0-1 1-2 2-2h4c1 0 2 1 2 2v2"/></svg>
                    </button>
                </div>
            </div>

            <div class="mt-3 border-t border-border/60 pt-2.5">
                <button
                    type="button"
                    class="inline-flex items-center gap-1.5 rounded-lg px-2.5 py-1.5 text-xs font-medium text-muted-foreground transition-colors hover:bg-accent hover:text-foreground disabled:opacity-60"
                    disabled=testing
                    on:click=move |_| on_test.run(p_id)
                >
                    <svg xmlns="http://www.w3.org/2000/svg" width="13" height="13" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M13 2 3 14h9l-1 8 10-12h-9l1-8z"/></svg>
                    {move || if testing() { "Testing…" } else { "Test connection" }}
                </button>
                {move || match statuses.get().get(&p_id) {
                    Some(ConnectionStatus::Connected) => Some(view! {
                        <p role="status" class="mt-1.5 break-words px-2.5 text-xs font-medium text-emerald-600 dark:text-emerald-400">"Connection succeeded."</p>
                    }.into_any()),
                    Some(ConnectionStatus::Failed(reason)) => Some(view! {
                        <p role="alert" class="mt-1.5 break-words px-2.5 text-xs font-medium text-destructive">{reason.clone()}</p>
                    }.into_any()),
                    _ => None,
                }}
            </div>
        </div>
    }
}

#[component]
fn ProvidersEmpty() -> impl IntoView {
    view! {
        <div class="flex flex-col items-center justify-center rounded-2xl border border-dashed border-border bg-card/50 py-12 text-center">
            <div class="mb-3 flex h-12 w-12 items-center justify-center rounded-2xl bg-muted text-muted-foreground">
                <svg xmlns="http://www.w3.org/2000/svg" width="22" height="22" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><rect width="20" height="8" x="2" y="2" rx="2"/><rect width="20" height="8" x="2" y="14" rx="2"/><path d="M6 6h.01M6 18h.01"/></svg>
            </div>
            <p class="text-sm font-semibold">"No providers yet"</p>
            <p class="mt-1 max-w-xs text-xs text-muted-foreground">
                "Add Ollama or an OpenAI-compatible provider to start chatting with your characters."
            </p>
        </div>
    }
}

#[component]
fn ProvidersSkeleton() -> impl IntoView {
    view! {
        <div class="space-y-3">
            {(0..2).map(|_| view! {
                <div class="rounded-2xl border border-border bg-card p-4">
                    <div class="flex items-center gap-3">
                        <div class="h-2.5 w-2.5 rounded-full bg-muted"></div>
                        <div class="flex-1 space-y-2">
                            <div class="h-4 w-1/3 animate-pulse rounded bg-muted"></div>
                            <div class="h-3 w-2/3 animate-pulse rounded bg-muted"></div>
                        </div>
                    </div>
                </div>
            }).collect::<Vec<_>>()}
        </div>
    }
}
