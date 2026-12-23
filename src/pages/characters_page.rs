use crate::components::avatar::{gradient as avatar_gradient, initial};
use crate::components::chat::model_selector::ModelSelector;
use crate::components::ui::classes::{BTN_DESTRUCTIVE, BTN_OUTLINE, BTN_PRIMARY, INPUT};
use crate::components::ui::confirm::use_confirm;
use crate::components::ui::dropdown_menu::{
    DropdownAlign, DropdownMenu, DropdownMenuContent, DropdownMenuItem, DropdownMenuSeparator,
    DropdownMenuTrigger,
};
use crate::components::ui::field::Field;
use crate::components::ui::modal::Modal;
use crate::components::ui::toast::{use_toast, ToastVariant};
use crate::models::character::{Character, NewCharacter, UpdateCharacter};
use crate::models::chat::ChatSummary;
use crate::server::character::{
    create_character, delete_character, generate_character, list_characters,
    remove_character_avatar, update_character, upload_character_avatar,
};
use crate::server::chat::{create_chat_session, list_chat_sessions};
use leptos::callback::Callable;
use leptos::html;
use leptos::prelude::*;
use leptos::wasm_bindgen::JsCast;
use leptos_router::components::A;
use std::collections::HashMap;
use uuid::Uuid;

/// A pending avatar chosen in the dialog before it's uploaded.
#[derive(Clone, PartialEq)]
struct PendingAvatar {
    data: String,
    content_type: String,
    preview: String,
}

#[component]
pub fn CharactersPage() -> impl IntoView {
    let toast = use_toast();
    let confirm = use_confirm();

    let version = RwSignal::new(0u32);
    // LocalResource (not a server-streamed `Resource`): the page renders the
    // same skeleton on the server and during client hydration, then the browser
    // loads the characters. This avoids a hydration mismatch where the client
    // re-rendered the Suspense fallback against a server-streamed boundary.
    let characters_res = LocalResource::new(move || {
        let _ = version.get();
        async move { list_characters().await }
    });

    // Fetch recent sessions ONCE for the whole page instead of firing an N+1
    // request per character card (or re-firing on every search keystroke).
    let recent_sessions_res = LocalResource::new(move || {
        let _ = version.get();
        async move {
            let mut map = HashMap::<Uuid, ChatSummary>::new();
            if let Ok(list) = list_chat_sessions(None, None, 100, 0).await {
                for chat in list {
                    map.entry(chat.character_id).or_insert(chat);
                }
            }
            map
        }
    });
    let recent_by_char = Signal::derive(move || recent_sessions_res.get().unwrap_or_default());

    let query = RwSignal::new(String::new());

    let dialog_open = RwSignal::new(false);
    let editing_character = RwSignal::new(Option::<Character>::None);
    let delete_dialog_open = RwSignal::new(false);
    let deleting_character = RwSignal::new(Option::<Character>::None);
    let saving = RwSignal::new(false);
    let starting_chat = RwSignal::new(Option::<Uuid>::None);
    let advanced_open = RwSignal::new(false);

    let is_editing = Signal::derive(move || editing_character.get().is_some());
    let dialog_title = Signal::derive(move || {
        if is_editing.get() {
            "Edit Character"
        } else {
            "New Character"
        }
        .to_string()
    });
    let dialog_subtitle = Signal::derive(move || {
        if is_editing.get() {
            "Update this character's details.".to_string()
        } else {
            "Give your character a name, personality, and voice.".to_string()
        }
    });

    let form_name = RwSignal::new(String::new());
    let form_role = RwSignal::new(String::new());
    let form_personality = RwSignal::new(String::new());
    let form_system_prompt = RwSignal::new(String::new());
    let form_greeting = RwSignal::new(String::new());
    let name_error = RwSignal::new(Option::<String>::None);
    let pending_avatar = RwSignal::new(Option::<PendingAvatar>::None);
    let existing_avatar = RwSignal::new(Option::<String>::None);
    let avatar_cleared = RwSignal::new(false);
    let form_snapshot = StoredValue::new((
        String::new(),
        String::new(),
        String::new(),
        String::new(),
        String::new(),
    ));

    // Generate-with-AI dialog state.
    let ai_open = RwSignal::new(false);
    let ai_description = RwSignal::new(String::new());
    let ai_provider = RwSignal::new(Option::<Uuid>::None);
    let ai_model = RwSignal::new(Option::<String>::None);
    let ai_generating = RwSignal::new(false);
    let ai_error = RwSignal::new(Option::<String>::None);
    let ai_success = RwSignal::new(Option::<String>::None);
    let ai_request = RwSignal::new(0u64);

    let providers_res = LocalResource::new(|| async move {
        crate::server::provider::list_providers()
            .await
            .is_ok_and(|p| !p.is_empty())
    });
    let has_providers = Signal::derive(move || providers_res.get().unwrap_or(false));

    let open_ai = Callback::new(move |_| {
        ai_request.update(|v| *v += 1);
        ai_error.set(None);
        ai_success.set(None);
        ai_generating.set(false);
        dialog_open.set(false);
        ai_open.set(true);
    });
    let close_ai = Callback::new(move |_: ()| {
        ai_open.set(false);
        dialog_open.set(true);
    });

    let open_create = Callback::new(move |_| {
        editing_character.set(None);
        form_name.set(String::new());
        form_role.set(String::new());
        form_personality.set(String::new());
        form_system_prompt.set(String::new());
        form_greeting.set(String::new());
        name_error.set(None);
        pending_avatar.set(None);
        existing_avatar.set(None);
        avatar_cleared.set(false);
        advanced_open.set(false);
        form_snapshot.set_value(Default::default());
        ai_error.set(None);
        ai_success.set(None);
        ai_generating.set(false);
        dialog_open.set(true);
    });

    let open_edit = Callback::new(move |char: Character| {
        editing_character.set(Some(char.clone()));
        let name = char.name;
        let role = char.role.unwrap_or_default();
        let personality = char.personality.unwrap_or_default();
        let system_prompt = char.system_prompt.unwrap_or_default();
        let greeting = char.greeting.unwrap_or_default();
        let has_advanced = !system_prompt.trim().is_empty() || !greeting.trim().is_empty();
        form_snapshot.set_value((
            name.clone(),
            role.clone(),
            personality.clone(),
            system_prompt.clone(),
            greeting.clone(),
        ));
        form_name.set(name);
        form_role.set(role);
        form_personality.set(personality);
        form_system_prompt.set(system_prompt);
        form_greeting.set(greeting);
        name_error.set(None);
        pending_avatar.set(None);
        existing_avatar.set(char.avatar_path);
        avatar_cleared.set(false);
        advanced_open.set(has_advanced);
        dialog_open.set(true);
    });

    let confirm_close = confirm.clone();
    let close_dialog = Callback::new(move |_: ()| {
        let current = (
            form_name.get_untracked(),
            form_role.get_untracked(),
            form_personality.get_untracked(),
            form_system_prompt.get_untracked(),
            form_greeting.get_untracked(),
        );
        let dirty = current != form_snapshot.get_value()
            || pending_avatar.get_untracked().is_some()
            || avatar_cleared.get_untracked();
        if !dirty {
            dialog_open.set(false);
            editing_character.set(None);
        } else {
            confirm_close.discard(
                "You have unsaved changes to this character. They will be lost if you close now.",
                move || {
                    dialog_open.set(false);
                    editing_character.set(None);
                },
            );
        }
    });

    let confirm_delete = Callback::new(move |char: Character| {
        deleting_character.set(Some(char));
        delete_dialog_open.set(true);
    });

    let toast_delete = toast.clone();
    let do_delete = Callback::new(move |_| {
        let Some(char) = deleting_character.get() else {
            return;
        };
        let toast_inner = toast_delete.clone();
        leptos::task::spawn_local(async move {
            match delete_character(char.id).await {
                Ok(()) => {
                    toast_inner.success(format!("Deleted {}", char.name));
                    let _ = delete_dialog_open.try_set(false);
                    let _ = deleting_character.try_set(None);
                    let _ = version.try_update(|v| *v += 1);
                }
                Err(e) => toast_inner.error(format!("Delete failed: {e}")),
            }
        });
    });

    let toast_save = toast.clone();
    let save_character = Callback::new(move |_| {
        if saving.get_untracked() {
            return;
        }
        if form_name.get().trim().is_empty() {
            name_error.set(Some("Name is required".to_string()));
            return;
        }

        let editing = editing_character.get();
        let was_editing = editing.is_some();
        let name_val = form_name.get_untracked();
        let role_val = form_role.get_untracked();
        let personality_val = form_personality.get_untracked();
        let system_prompt_val = form_system_prompt.get_untracked();
        let greeting_val = form_greeting.get_untracked();
        let pending = pending_avatar.get();
        let cleared = avatar_cleared.get();
        let toast_inner = toast_save.clone();
        saving.set(true);

        leptos::task::spawn_local(async move {
            let saved: Result<Character, _> = if let Some(existing) = editing {
                update_character(UpdateCharacter {
                    id: existing.id,
                    name: Some(name_val),
                    role: Some(role_val),
                    personality: Some(personality_val),
                    system_prompt: Some(system_prompt_val),
                    greeting: Some(greeting_val),
                })
                .await
            } else {
                create_character(NewCharacter {
                    name: name_val,
                    role: Some(role_val).filter(|s| !s.is_empty()),
                    personality: Some(personality_val).filter(|s| !s.is_empty()),
                    system_prompt: Some(system_prompt_val).filter(|s| !s.is_empty()),
                    greeting: Some(greeting_val).filter(|s| !s.is_empty()),
                })
                .await
            };

            let character = match saved {
                Ok(c) => c,
                Err(e) => {
                    let _ = saving.try_set(false);
                    toast_inner.error(format!("Save failed: {e}"));
                    return;
                }
            };

            if let Some(p) = pending {
                if let Err(e) = upload_character_avatar(character.id, p.data, p.content_type).await
                {
                    toast_inner.custom(
                        "Avatar upload failed",
                        Some(e.to_string()),
                        ToastVariant::Warning,
                        4000,
                    );
                }
            } else if cleared {
                if let Err(e) = remove_character_avatar(character.id).await {
                    toast_inner.custom(
                        "Couldn't remove avatar",
                        Some(e.to_string()),
                        ToastVariant::Warning,
                        4000,
                    );
                }
            }

            let _ = saving.try_set(false);
            toast_inner.success(if was_editing {
                "Character updated"
            } else {
                "Character created"
            });
            let _ = dialog_open.try_set(false);
            let _ = editing_character.try_set(None);
            let _ = version.try_update(|v| *v += 1);
        });
    });

    let toast_generate = toast.clone();
    let generate_with_ai = Callback::new(move |_| {
        let description = ai_description.get().trim().to_string();
        if description.is_empty() {
            ai_error.set(Some("Describe the character you want first.".to_string()));
            return;
        }
        let (Some(provider_id), Some(model)) = (ai_provider.get(), ai_model.get()) else {
            ai_error.set(Some("Choose a provider and model first.".to_string()));
            return;
        };

        ai_error.set(None);
        ai_success.set(None);
        ai_generating.set(true);

        ai_request.update(|v| *v += 1);
        let token = ai_request.get_untracked();

        let toast_generate = toast_generate.clone();
        leptos::task::spawn_local(async move {
            let stale = move || {
                ai_request.try_get_untracked() != Some(token)
                    || ai_open.try_get_untracked() != Some(true)
            };

            match generate_character(provider_id, model, description).await {
                Ok(draft) => {
                    if stale() {
                        return;
                    }
                    let sys = draft.system_prompt.unwrap_or_default();
                    let greet = draft.greeting.unwrap_or_default();
                    let _ = form_name.try_set(draft.name.clone());
                    let _ = form_role.try_set(draft.role.unwrap_or_default());
                    let _ = form_personality.try_set(draft.personality.unwrap_or_default());
                    let _ = form_system_prompt.try_set(sys.clone());
                    let _ = form_greeting.try_set(greet.clone());
                    let _ = name_error.try_set(None);
                    // Open Advanced section if AI populated system prompt or greeting
                    // so the user can review them immediately, and keep form_snapshot
                    // empty so accidental Escape guards against losing the draft.
                    if !sys.trim().is_empty() || !greet.trim().is_empty() {
                        let _ = advanced_open.try_set(true);
                    }
                    let _ = ai_success.try_set(Some(format!(
                        "Draft ready: \"{}\". Click \"Use these details\" to review and save.",
                        draft.name
                    )));
                    toast_generate.success(format!("Generated \"{}\"", draft.name));
                    let _ = ai_generating.try_set(false);
                }
                Err(e) => {
                    if stale() {
                        return;
                    }
                    let _ = ai_error.try_set(Some(e.to_string()));
                    let _ = ai_generating.try_set(false);
                }
            }
        });
    });

    let toast_chat = toast.clone();
    let navigate = leptos_router::hooks::use_navigate();
    let start_chat = Callback::new(move |character_id: Uuid| {
        if starting_chat.get_untracked().is_some() {
            return;
        }
        starting_chat.set(Some(character_id));
        let toast_inner = toast_chat.clone();
        let navigate = navigate.clone();
        leptos::task::spawn_local(async move {
            match create_chat_session(character_id).await {
                Ok(session) => {
                    navigate(format!("/chat/{}", session.id).as_str(), Default::default());
                }
                Err(e) => {
                    let _ = starting_chat.try_set(None);
                    toast_inner.error(format!("Couldn't start chat: {e}. Try again."));
                }
            }
        });
    });

    let toast_dup = toast.clone();
    let duplicate_character = Callback::new(move |char: Character| {
        let toast_inner = toast_dup.clone();
        leptos::task::spawn_local(async move {
            let copy = NewCharacter {
                name: format!("{} (copy)", char.name),
                role: char.role.clone(),
                personality: char.personality.clone(),
                system_prompt: char.system_prompt.clone(),
                greeting: char.greeting.clone(),
            };
            match create_character(copy).await {
                Ok(c) => {
                    toast_inner.success(format!(
                        "Duplicated text fields as {} (avatar not copied)",
                        c.name
                    ));
                    let _ = version.try_update(|v| *v += 1);
                }
                Err(e) => toast_inner.error(format!("Duplicate failed: {e}")),
            }
        });
    });

    let export_character = Callback::new(move |_char: Character| {
        #[cfg(feature = "hydrate")]
        {
            let data = NewCharacter {
                name: _char.name.clone(),
                role: _char.role.clone(),
                personality: _char.personality.clone(),
                system_prompt: _char.system_prompt.clone(),
                greeting: _char.greeting.clone(),
            };
            if let Ok(json) = serde_json::to_string_pretty(&data) {
                let filename = format!("{}.json", _char.name.trim().replace('/', "-"));
                download_json(&filename, &json);
            }
        }
    });

    let import_input = NodeRef::<html::Input>::new();
    let trigger_import = Callback::new(move |_: ()| {
        if let Some(input) = import_input.get() {
            input.click();
        }
    });
    let toast_import = toast.clone();
    let handle_import = move |_ev: leptos::web_sys::Event| {
        #[cfg(feature = "hydrate")]
        {
            let input = _ev
                .target()
                .unwrap()
                .unchecked_into::<web_sys::HtmlInputElement>();
            if let Some(file) = input.files().and_then(|f| f.get(0)) {
                import_character_file(file, toast_import.clone(), version);
            }
            input.set_value("");
        }
        #[cfg(not(feature = "hydrate"))]
        let _ = &toast_import;
    };

    let toast_avatar = toast.clone();
    let pick_avatar = move |_ev: leptos::web_sys::Event| {
        #[cfg(feature = "hydrate")]
        {
            let input = _ev
                .target()
                .unwrap()
                .unchecked_into::<web_sys::HtmlInputElement>();
            if let Some(files) = input.files() {
                if let Some(file) = files.get(0) {
                    read_avatar_file(file, pending_avatar, avatar_cleared, &toast_avatar);
                }
            }
            input.set_value("");
        }
        #[cfg(not(feature = "hydrate"))]
        let _ = &toast_avatar;
    };

    let dialog_avatar_url = Signal::derive(move || {
        if let Some(p) = pending_avatar.get() {
            Some(p.preview)
        } else if avatar_cleared.get() {
            None
        } else {
            existing_avatar.get().map(|rel| format!("/{rel}"))
        }
    });
    let has_dialog_avatar = Signal::derive(move || dialog_avatar_url.get().is_some());

    view! {
        <div class="h-full overflow-y-auto scroll-area">
            <div class="mx-auto w-full max-w-6xl px-4 py-6 sm:px-6 sm:py-8 lg:px-8">
                <header class="mb-6 space-y-4 sm:mb-8">
                    <div>
                        <div class="flex items-center gap-2.5">
                            <h1 class="text-2xl font-bold tracking-tight sm:text-3xl">"Characters"</h1>
                            {move || characters_res.get().and_then(|r| r.ok()).filter(|l| !l.is_empty()).map(|l| view! {
                                <span class="rounded-full bg-primary/12 px-2.5 py-0.5 text-xs font-semibold text-primary tabular-nums">
                                    {l.len()}
                                </span>
                            })}
                        </div>
                        <p class="mt-1 text-sm text-muted-foreground">
                            "Create and manage the personas you chat with."
                        </p>
                    </div>
                    <input
                        type="file"
                        accept="application/json,.json"
                        class="hidden"
                        aria-label="Import a text-only character JSON file"
                        node_ref=import_input
                        on:change=handle_import
                    />
                    <div class="flex flex-col gap-2.5 sm:flex-row sm:items-center sm:justify-between">
                        <div class="relative w-full sm:max-w-xs">
                            <svg xmlns="http://www.w3.org/2000/svg" width="15" height="15" viewBox="0 0 24 24"
                                 fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"
                                 class="pointer-events-none absolute left-3.5 top-1/2 -translate-y-1/2 text-muted-foreground" aria-hidden="true">
                                <circle cx="11" cy="11" r="8"/>
                                <path d="m21 21-4.3-4.3"/>
                            </svg>
                            <input
                                type="text"
                                class=format!("{} h-10 pl-9.5 pr-9", INPUT)
                                placeholder="Search characters…"
                                aria-label="Search characters"
                                prop:value=move || query.get()
                                on:input=move |ev| {
                                    let Some(target) = ev.target() else { return };
                                    let input = target.unchecked_into::<leptos::web_sys::HtmlInputElement>();
                                    query.set(input.value());
                                }
                            />
                            <Show when=move || !query.get().is_empty()>
                                <button
                                    type="button"
                                    class="absolute right-2 top-1/2 inline-flex h-7 w-7 -translate-y-1/2 items-center justify-center rounded-lg text-muted-foreground transition-colors hover:bg-accent hover:text-foreground"
                                    aria-label="Clear search"
                                    on:click=move |_| query.set(String::new())
                                >
                                    <svg xmlns="http://www.w3.org/2000/svg" width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M18 6 6 18"/><path d="m6 6 12 12"/></svg>
                                </button>
                            </Show>
                        </div>
                        <div class="grid grid-cols-2 gap-2 sm:flex">
                            <button
                                type="button"
                                class=format!("{} min-h-10 px-3.5", BTN_OUTLINE)
                                title="Import character text fields from JSON (avatars are not included)"
                                on:click=move |_| trigger_import.run(())
                            >
                                <svg xmlns="http://www.w3.org/2000/svg" width="15" height="15" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M12 3v12"/><path d="m8 11 4 4 4-4"/><path d="M8 5H4a2 2 0 0 0-2 2v10a2 2 0 0 0 2 2h16a2 2 0 0 0 2-2V7a2 2 0 0 0-2-2h-4"/></svg>
                                <span>"Import"<span class="hidden lg:inline">" JSON"</span></span>
                            </button>
                            <button type="button" class=format!("{} min-h-10 px-4", BTN_PRIMARY) on:click=move |_| open_create.run(())>
                                <svg xmlns="http://www.w3.org/2000/svg" width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M5 12h14M12 5v14"/></svg>
                                "New character"
                            </button>
                        </div>
                    </div>
                </header>

                {move || match characters_res.get() {
                    None => view! { <CharactersSkeleton /> }.into_any(),
                    Some(Ok(list)) if list.is_empty() => view! {
                        <CharactersEmpty on_create=open_create on_import=trigger_import />
                    }.into_any(),
                    Some(Ok(list)) => {
                                let all = StoredValue::new(list);
                                let filtered = Memo::new(move |_| {
                                    let q = query.get().trim().to_lowercase();
                                    all.get_value()
                                        .into_iter()
                                        .filter(|c| {
                                            q.is_empty()
                                                || c.name.to_lowercase().contains(&q)
                                                || c.role.as_deref().is_some_and(|r| r.to_lowercase().contains(&q))
                                                || c.personality.as_deref().is_some_and(|p| p.to_lowercase().contains(&q))
                                        })
                                        .collect::<Vec<_>>()
                                });
                                view! {
                                    <Show
                                        when=move || !filtered.with(|v| v.is_empty())
                                        fallback=move || view! {
                                            <div class="rounded-2xl border border-dashed border-border py-14 text-center">
                                                <p class="text-sm font-medium text-muted-foreground">"No characters match your search."</p>
                                                <button
                                                    type="button"
                                                    class="mt-3 text-xs font-semibold text-primary hover:underline"
                                                    on:click=move |_| query.set(String::new())
                                                >
                                                    "Clear search"
                                                </button>
                                            </div>
                                        }
                                    >
                                        <div class="grid grid-cols-1 gap-4 sm:grid-cols-2 lg:grid-cols-3 xl:grid-cols-4">
                                            <For
                                                each=move || filtered.get()
                                                key=|char| (char.id, char.updated_at)
                                                let:char
                                            >
                                                {
                                                    let cid = char.id;
                                                    let recent_chat = Signal::derive(move || {
                                                        recent_by_char.with(|m| m.get(&cid).cloned())
                                                    });
                                                    view! {
                                                        <CharacterCard
                                                            character=char
                                                            on_start=start_chat
                                                            on_edit=open_edit
                                                            on_delete=confirm_delete
                                                            on_duplicate=duplicate_character
                                                            on_export=export_character
                                                            starting_chat=starting_chat
                                                            recent_chat=recent_chat
                                                        />
                                                    }
                                                }
                                            </For>
                                        </div>
                                    </Show>
                                }.into_any()
                            }
                            Some(Err(e)) => view! {
                                <div role="alert" class="rounded-2xl border border-destructive/30 bg-destructive/8 p-5">
                                    <h2 class="text-sm font-semibold text-destructive">"Couldn't load characters"</h2>
                                    <p class="mt-1 break-words text-sm text-muted-foreground">{e.to_string()}</p>
                                    <button
                                        type="button"
                                        class=format!("{} mt-4 min-h-10", BTN_OUTLINE)
                                        on:click=move |_| version.update(|value| *value += 1)
                                    >
                                        "Try again"
                                    </button>
                                </div>
                            }.into_any(),
                        }}
            </div>

            // ---- Create / edit dialog ----
            <Modal open=dialog_open label=dialog_title class="max-w-lg" on_close=close_dialog>
                <div class="flex items-start justify-between gap-3 border-b border-border/80 p-5 sm:p-6">
                    <div class="flex items-center gap-4 min-w-0">
                        <div class="relative shrink-0">
                            <Show
                                when=move || has_dialog_avatar.get()
                                fallback=move || view! {
                                    <div class=move || format!(
                                        "flex h-16 w-16 items-center justify-center rounded-2xl bg-gradient-to-br {} text-2xl font-bold text-white shadow-sm",
                                        avatar_gradient(&form_name.get())
                                    )>
                                        {move || initial(&form_name.get())}
                                    </div>
                                }
                            >
                                <img
                                    src=move || dialog_avatar_url.get().unwrap_or_default()
                                    alt="Character avatar"
                                    class="h-16 w-16 rounded-2xl object-cover shadow-sm ring-1 ring-border"
                                />
                            </Show>
                        </div>

                        <div class="min-w-0">
                            <h2 class="text-lg font-bold tracking-tight">{dialog_title}</h2>
                            <p class="mt-0.5 text-xs text-muted-foreground">{dialog_subtitle}</p>
                            <div class="mt-2.5 flex flex-wrap items-center gap-2">
                                <label class="inline-flex min-h-8 cursor-pointer items-center gap-1.5 rounded-lg border border-input bg-background px-2.5 text-xs font-medium shadow-xs transition-colors focus-within:ring-2 focus-within:ring-ring hover:bg-accent">
                                    <svg xmlns="http://www.w3.org/2000/svg" width="13" height="13" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M12 3v12"/><path d="m8 11 4 4 4-4"/><path d="M8 5H4a2 2 0 0 0-2 2v10a2 2 0 0 0 2 2h16a2 2 0 0 0 2-2V7a2 2 0 0 0-2-2h-4"/></svg>
                                    {move || if has_dialog_avatar.get() { "Change" } else { "Upload avatar" }}
                                    <input
                                        type="file"
                                        accept="image/*"
                                        class="sr-only"
                                        aria-label="Upload character avatar"
                                        aria-describedby="avatar-upload-help"
                                        on:change=pick_avatar.clone()
                                    />
                                </label>
                                <Show when=move || has_dialog_avatar.get()>
                                    <button
                                        type="button"
                                        class="inline-flex min-h-8 items-center rounded-lg px-2.5 text-xs font-medium text-muted-foreground transition-colors hover:bg-destructive/12 hover:text-destructive"
                                        on:click=move |_| {
                                            pending_avatar.set(None);
                                            avatar_cleared.set(true);
                                        }
                                    >
                                        "Remove"
                                    </button>
                                </Show>
                            </div>
                            <p id="avatar-upload-help" class="mt-1 text-[11px] text-muted-foreground">"Optional image, up to 5 MB."</p>
                        </div>
                    </div>
                    <button
                        type="button"
                        class="-mr-1.5 -mt-1.5 inline-flex h-9 w-9 shrink-0 items-center justify-center rounded-xl text-muted-foreground transition-colors hover:bg-accent hover:text-foreground"
                        aria-label="Close"
                        on:click=move |_| close_dialog.run(())
                    >
                        <svg xmlns="http://www.w3.org/2000/svg" width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M18 6 6 18"/><path d="m6 6 12 12"/></svg>
                    </button>
                </div>

                <div class="space-y-5 p-5 sm:p-6">
                    <Show when=move || !is_editing.get() && has_providers.get()>
                        <button
                            type="button"
                            class="inline-flex w-full items-center justify-center gap-2 rounded-xl border border-primary/30 bg-primary/8 px-4 py-3 text-sm font-medium text-primary transition-colors hover:bg-primary/14 focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring"
                            on:click=move |_| open_ai.run(())
                        >
                            <svg xmlns="http://www.w3.org/2000/svg" width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M12 3a6 6 0 0 0 9 9 9 9 0 1 1-9-9Z"/><path d="M19 3v4"/><path d="M21 5h-4"/></svg>
                            "Draft character with AI"
                        </button>
                    </Show>

                    <section class="space-y-4" aria-labelledby="character-basics-heading">
                        <div>
                            <h3 id="character-basics-heading" class="text-sm font-semibold">"Basics"</h3>
                            <p class="mt-0.5 text-xs text-muted-foreground">"Enough to bring your character to life."</p>
                        </div>
                        <Field
                            label="Name"
                            for_id="char-name"
                            hint="How the character is displayed."
                            error=Signal::derive(move || name_error.get().unwrap_or_default())
                        >
                            <input
                                id="char-name"
                                class=INPUT
                                placeholder="e.g. Gandalf"
                                prop:value=move || form_name.get()
                                on:input=move |ev| {
                                    let input = ev.target().unwrap().unchecked_into::<leptos::web_sys::HtmlInputElement>();
                                    form_name.set(input.value());
                                    if !form_name.get_untracked().trim().is_empty() {
                                        name_error.set(None);
                                    }
                                }
                            />
                        </Field>

                        <Field label="Role" for_id="char-role" hint="A short tagline shown under the name.">
                            <input
                                id="char-role"
                                class=INPUT
                                placeholder="e.g. A wise wandering wizard"
                                prop:value=move || form_role.get()
                                on:input=move |ev| {
                                    let input = ev.target().unwrap().unchecked_into::<leptos::web_sys::HtmlInputElement>();
                                    form_role.set(input.value());
                                }
                            />
                        </Field>

                        <Field label="Personality" for_id="char-personality" hint="Traits, mannerisms, and background.">
                            <textarea
                                id="char-personality"
                                class=format!("{} min-h-[88px] resize-y leading-relaxed", INPUT)
                                placeholder="Curious, warm, a little mischievous…"
                                prop:value=move || form_personality.get()
                                on:input=move |ev| {
                                    let input = ev.target().unwrap().unchecked_into::<leptos::web_sys::HtmlTextAreaElement>();
                                    form_personality.set(input.value());
                                }
                            />
                        </Field>
                    </section>

                    <div class="rounded-2xl border border-border/80 bg-muted/30">
                        <button
                            type="button"
                            class="flex min-h-12 w-full items-center justify-between gap-3 px-4 py-3 text-left transition-colors hover:bg-accent/50 rounded-2xl"
                            aria-expanded=move || advanced_open.get().to_string()
                            on:click=move |_| advanced_open.update(|v| *v = !*v)
                        >
                            <div>
                                <span class="block text-sm font-semibold">"Advanced behavior"</span>
                                <span class="mt-0.5 block text-xs text-muted-foreground">"Optional system prompt and opening greeting"</span>
                            </div>
                            <svg
                                xmlns="http://www.w3.org/2000/svg"
                                width="16"
                                height="16"
                                viewBox="0 0 24 24"
                                fill="none"
                                stroke="currentColor"
                                stroke-width="2"
                                stroke-linecap="round"
                                stroke-linejoin="round"
                                aria-hidden="true"
                                class=move || format!(
                                    "shrink-0 text-muted-foreground transition-transform duration-150 {}",
                                    if advanced_open.get() { "rotate-180" } else { "" }
                                )
                            >
                                <path d="m6 9 6 6 6-6"/>
                            </svg>
                        </button>
                        <Show when=move || advanced_open.get()>
                            <div class="space-y-4 border-t border-border/70 p-4">
                                <Field label="System prompt" for_id="char-system-prompt" hint="Instructions for the AI. Supports {{char}} and {{user}}.">
                                    <textarea
                                        id="char-system-prompt"
                                        class=format!("{} min-h-[120px] resize-y leading-relaxed", INPUT)
                                        placeholder="You are {{char}}, speaking with {{user}}…"
                                        prop:value=move || form_system_prompt.get()
                                        on:input=move |ev| {
                                            let input = ev.target().unwrap().unchecked_into::<leptos::web_sys::HtmlTextAreaElement>();
                                            form_system_prompt.set(input.value());
                                        }
                                    />
                                </Field>

                                <Field label="Greeting" for_id="char-greeting" hint="The first message sent when a new chat begins.">
                                    <textarea
                                        id="char-greeting"
                                        class=format!("{} min-h-[84px] resize-y leading-relaxed", INPUT)
                                        placeholder="Ah, a visitor! Come in, come in…"
                                        prop:value=move || form_greeting.get()
                                        on:input=move |ev| {
                                            let input = ev.target().unwrap().unchecked_into::<leptos::web_sys::HtmlTextAreaElement>();
                                            form_greeting.set(input.value());
                                        }
                                    />
                                </Field>
                            </div>
                        </Show>
                    </div>
                </div>

                <div class="sticky bottom-0 z-10 flex flex-col-reverse gap-2 border-t border-border/80 bg-card/95 p-4 backdrop-blur-md sm:flex-row sm:justify-end sm:px-6">
                    <button type="button" class=format!("{} min-h-10 w-full sm:w-auto", BTN_OUTLINE) on:click=move |_| close_dialog.run(())>
                        "Cancel"
                    </button>
                    <button type="button" class=format!("{} min-h-10 w-full sm:w-auto", BTN_PRIMARY) disabled=move || saving.get() on:click=move |_| save_character.run(())>
                        {move || if saving.get() {
                            "Saving…".to_string()
                        } else if is_editing.get() {
                            "Save changes".to_string()
                        } else {
                            "Create character".to_string()
                        }}
                    </button>
                </div>
            </Modal>

            // ---- Delete confirmation dialog ----
            <Modal
                open=delete_dialog_open
                label=Signal::derive(|| "Delete character".to_string())
                class="max-w-md p-5 sm:p-6"
                compact=true
            >
                <div class="flex items-start gap-3.5">
                    <div class="mt-0.5 flex h-10 w-10 shrink-0 items-center justify-center rounded-xl bg-destructive/12 text-destructive">
                        <svg xmlns="http://www.w3.org/2000/svg" width="19" height="19" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M3 6h18"/><path d="M19 6v14c0 1-1 2-2 2H7c-1 0-2-1-2-2V6"/><path d="M8 6V4c0-1 1-2 2-2h4c1 0 2 1 2 2v2"/></svg>
                    </div>
                    <div class="min-w-0 flex-1">
                        <h2 class="text-base font-semibold">"Delete character?"</h2>
                        <p class="mt-1.5 text-sm leading-relaxed text-muted-foreground">
                            {move || {
                                deleting_character.get().map(|c| {
                                    format!("This permanently deletes \"{}\" and all of its chat sessions. This action cannot be undone.", c.name)
                                }).unwrap_or_default()
                            }}
                        </p>
                    </div>
                </div>
                <div class="mt-6 flex flex-col-reverse gap-2 sm:flex-row sm:justify-end">
                    <button
                        type="button"
                        class=format!("{} min-h-10 w-full sm:w-auto", BTN_OUTLINE)
                        on:click=move |_| { delete_dialog_open.set(false); deleting_character.set(None); }
                    >
                        "Cancel"
                    </button>
                    <button type="button" class=format!("{} min-h-10 w-full sm:w-auto", BTN_DESTRUCTIVE) on:click=move |_| do_delete.run(())>
                        "Delete"
                    </button>
                </div>
            </Modal>

            // ---- Generate-with-AI dialog ----
            <Modal
                open=ai_open
                label=Signal::derive(|| "Generate with AI".to_string())
                class="w-full max-w-md"
                compact=true
                on_close=close_ai
            >
                <div class="flex items-start justify-between gap-4 border-b border-border/80 p-5 sm:p-6">
                    <div class="flex items-start gap-3">
                        <span class="mt-0.5 flex h-9 w-9 shrink-0 items-center justify-center rounded-xl bg-gradient-to-br from-cyan-500 to-indigo-600 text-white shadow-sm">
                            <svg xmlns="http://www.w3.org/2000/svg" width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M12 3a6 6 0 0 0 9 9 9 9 0 1 1-9-9Z"/><path d="M19 3v4"/><path d="M21 5h-4"/></svg>
                        </span>
                        <div class="min-w-0">
                            <h2 class="text-base font-semibold">"Draft with AI"</h2>
                            <p class="mt-0.5 text-xs leading-relaxed text-muted-foreground">
                                "Describe your idea and let the model draft all fields. You can review and edit before saving."
                            </p>
                        </div>
                    </div>
                    <button
                        type="button"
                        class="-mr-1.5 -mt-1.5 inline-flex h-9 w-9 shrink-0 items-center justify-center rounded-xl text-muted-foreground transition-colors hover:bg-accent hover:text-foreground"
                        aria-label="Close"
                        on:click=move |_| close_ai.run(())
                    >
                        <svg xmlns="http://www.w3.org/2000/svg" width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M18 6 6 18"/><path d="m6 6 12 12"/></svg>
                    </button>
                </div>

                <div class="space-y-4 p-5 sm:p-6">
                    <div class="space-y-1.5">
                        <label class="text-sm font-medium" r#for="ai-description">"Describe your character"</label>
                        <textarea
                            id="ai-description"
                            rows="4"
                            placeholder="e.g. A gruff retired ship captain who runs a dockside tavern and takes on odd jobs for {{user}}…"
                            class=format!("{} min-h-[115px] resize-y leading-relaxed", INPUT)
                            prop:value=move || ai_description.get()
                            on:input=move |ev| {
                                let input = ev.target().unwrap().unchecked_into::<leptos::web_sys::HtmlTextAreaElement>();
                                ai_description.set(input.value());
                            }
                        ></textarea>
                    </div>

                    <div class="flex flex-wrap items-center justify-between gap-3">
                        <span class="text-sm font-medium">"Model"</span>
                        <ModelSelector selected_provider=ai_provider selected_model=ai_model />
                    </div>

                    <Show when=move || ai_error.get().is_some()>
                        <div class="flex items-start gap-2 rounded-xl border border-destructive/30 bg-destructive/10 px-3 py-2.5 text-xs text-destructive">
                            <svg xmlns="http://www.w3.org/2000/svg" width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" class="mt-0.5 shrink-0"><circle cx="12" cy="12" r="10"/><path d="M12 8v4"/><path d="M12 16h.01"/></svg>
                            <span>{move || ai_error.get().unwrap_or_default()}</span>
                        </div>
                    </Show>
                    <Show when=move || ai_success.get().is_some()>
                        <div class="flex items-start gap-2 rounded-xl border border-emerald-500/30 bg-emerald-500/10 px-3 py-2.5 text-xs text-emerald-700 dark:text-emerald-400">
                            <svg xmlns="http://www.w3.org/2000/svg" width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" class="mt-0.5 shrink-0"><path d="M20 6 9 17l-5-5"/></svg>
                            <span>{move || ai_success.get().unwrap_or_default()}</span>
                        </div>
                    </Show>
                </div>

                <div class="flex flex-col-reverse gap-2 border-t border-border/80 p-5 pt-4 sm:flex-row sm:items-center sm:justify-end sm:px-6">
                    <button
                        type="button"
                        class=format!("{} w-full sm:w-auto", BTN_OUTLINE)
                        on:click=move |_| close_ai.run(())
                    >
                        "Back"
                    </button>

                    <Show
                        when=move || ai_success.get().is_some()
                        fallback=move || view! {
                            <button
                                type="button"
                                class=format!("{} w-full sm:w-auto", BTN_PRIMARY)
                                disabled=move || ai_generating.get()
                                on:click=move |_| generate_with_ai.run(())
                            >
                                {move || if ai_generating.get() {
                                    view! {
                                        <svg class="h-4 w-4 animate-spin" xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2"><path d="M21 12a9 9 0 1 1-6.219-8.56"/></svg>
                                        "Generating…"
                                    }.into_any()
                                } else {
                                    view! {
                                        <svg xmlns="http://www.w3.org/2000/svg" width="15" height="15" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M12 3a6 6 0 0 0 9 9 9 9 0 1 1-9-9Z"/><path d="M19 3v4"/><path d="M21 5h-4"/></svg>
                                        "Generate"
                                    }.into_any()
                                }}
                            </button>
                        }
                    >
                        <button
                            type="button"
                            class=format!("{} w-full sm:w-auto", BTN_OUTLINE)
                            disabled=move || ai_generating.get()
                            on:click=move |_| generate_with_ai.run(())
                        >
                            <svg xmlns="http://www.w3.org/2000/svg" width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M21 12a9 9 0 1 1-9-9c2.52 0 4.93 1 6.74 2.74L21 8"/><path d="M21 3v5h-5"/></svg>
                            "Regenerate"
                        </button>
                        <button
                            type="button"
                            class=format!("{} w-full sm:w-auto", BTN_PRIMARY)
                            on:click=move |_| close_ai.run(())
                        >
                            "Use these details"
                        </button>
                    </Show>
                </div>
            </Modal>
        </div>
    }
}

// ---------------------------------------------------------------------------
// Client-side file helpers
// ---------------------------------------------------------------------------

#[cfg(feature = "hydrate")]
fn read_avatar_file(
    file: web_sys::File,
    pending: RwSignal<Option<PendingAvatar>>,
    cleared: RwSignal<bool>,
    toast: &crate::components::ui::toast::UseToast,
) {
    use leptos::wasm_bindgen::closure::Closure;
    use leptos::wasm_bindgen::JsCast;

    let content_type = file.type_();
    if !content_type.starts_with("image/") {
        toast.warning("Only image files can be used as an avatar");
        return;
    }
    if file.size() as u64 > 5 * 1024 * 1024 {
        toast.warning("Avatar image is too large (max 5 MB)");
        return;
    }

    let Ok(reader) = web_sys::FileReader::new() else {
        toast.error("Couldn't read image file");
        return;
    };
    let reader_clone = reader.clone();
    let ct = content_type.clone();
    let toast_err = toast.clone();

    let onload = Closure::wrap(Box::new(move |_: web_sys::Event| {
        if let Ok(result) = reader_clone.result() {
            if let Some(data_url) = result.as_string() {
                let base64 = data_url.split(',').nth(1).unwrap_or("").to_string();
                let _ = pending.try_set(Some(PendingAvatar {
                    data: base64,
                    content_type: ct.clone(),
                    preview: data_url,
                }));
                let _ = cleared.try_set(false);
            }
        }
    }) as Box<dyn FnMut(_)>);

    let onerror = Closure::wrap(Box::new(move |_: web_sys::Event| {
        toast_err.error("Couldn't read the selected image");
    }) as Box<dyn FnMut(_)>);

    reader.set_onload(Some(onload.as_ref().unchecked_ref()));
    reader.set_onerror(Some(onerror.as_ref().unchecked_ref()));
    onload.forget();
    onerror.forget();
    let _ = reader.read_as_data_url(&file);
}

#[cfg(feature = "hydrate")]
fn import_character_file(
    file: web_sys::File,
    toast: crate::components::ui::toast::UseToast,
    version: RwSignal<u32>,
) {
    use leptos::wasm_bindgen::closure::Closure;
    use leptos::wasm_bindgen::JsCast;

    let Ok(reader) = web_sys::FileReader::new() else {
        toast.error("Couldn't read character file");
        return;
    };
    let reader_clone = reader.clone();
    let toast_err = toast.clone();

    let onload = Closure::wrap(Box::new(move |_: web_sys::Event| {
        let Ok(result) = reader_clone.result() else {
            return;
        };
        let Some(text) = result.as_string() else {
            return;
        };
        let toast = toast.clone();
        match serde_json::from_str::<NewCharacter>(&text) {
            Ok(nc) if !nc.name.trim().is_empty() => {
                leptos::task::spawn_local(async move {
                    match create_character(nc).await {
                        Ok(c) => {
                            toast.success(format!("Imported {}", c.name));
                            let _ = version.try_update(|v| *v += 1);
                        }
                        Err(e) => toast.error(format!("Import failed: {e}")),
                    }
                });
            }
            Ok(_) => toast.error("Import failed: the character has no name"),
            Err(_) => toast.error("Import failed: not a valid character JSON file"),
        }
    }) as Box<dyn FnMut(_)>);

    let onerror = Closure::wrap(Box::new(move |_: web_sys::Event| {
        toast_err.error("Couldn't read character file");
    }) as Box<dyn FnMut(_)>);

    reader.set_onload(Some(onload.as_ref().unchecked_ref()));
    reader.set_onerror(Some(onerror.as_ref().unchecked_ref()));
    onload.forget();
    onerror.forget();
    let _ = reader.read_as_text(&file);
}

#[cfg(feature = "hydrate")]
fn download_json(filename: &str, contents: &str) {
    use leptos::wasm_bindgen::JsCast;

    let Some(doc) = leptos::web_sys::window().and_then(|w| w.document()) else {
        return;
    };
    let Ok(anchor) = doc.create_element("a") else {
        return;
    };
    let encoded = String::from(js_sys::encode_uri_component(contents));
    let _ = anchor.set_attribute(
        "href",
        &format!("data:application/json;charset=utf-8,{encoded}"),
    );
    let _ = anchor.set_attribute("download", filename);
    if let Some(el) = anchor.dyn_ref::<leptos::web_sys::HtmlElement>() {
        el.click();
    }
}

// ---------------------------------------------------------------------------
// Sub-components
// ---------------------------------------------------------------------------

/// Single unified responsive character card (avoids duplicating DOM trees and
/// dropdown event listeners between mobile and desktop breakpoints).
#[component]
fn CharacterCard(
    character: Character,
    on_start: Callback<Uuid>,
    on_edit: Callback<Character>,
    on_delete: Callback<Character>,
    on_duplicate: Callback<Character>,
    on_export: Callback<Character>,
    #[prop(into)] starting_chat: Signal<Option<Uuid>>,
    #[prop(into)] recent_chat: Signal<Option<ChatSummary>>,
) -> impl IntoView {
    let id = character.id;
    let name = character.name.clone();
    let gradient = avatar_gradient(&character.name);
    let av_initial = initial(&character.name);
    let role = character.role.clone().filter(|r| !r.trim().is_empty());
    let personality = character
        .personality
        .clone()
        .filter(|p| !p.trim().is_empty());
    let avatar_url = character.avatar_path.clone().map(|rel| format!("/{rel}"));
    let for_edit = character.clone();
    let for_delete = character.clone();
    let for_duplicate = character.clone();
    let for_export = character.clone();

    view! {
        <article class="group relative flex flex-col overflow-hidden rounded-2xl border border-border/80 bg-card text-card-foreground shadow-xs transition-all hover:-translate-y-0.5 hover:border-primary/35 hover:shadow-md">
            // Subtle color-matched banner on sm+, compact accent stripe on mobile
            <div class="relative h-14 overflow-hidden sm:h-16">
                <div class=format!("absolute inset-0 bg-gradient-to-br {} opacity-20 dark:opacity-25", gradient) />
                <div class="absolute inset-0 bg-gradient-to-t from-card via-card/20 to-transparent" />
                <div class="absolute right-2.5 top-2.5 flex items-center gap-1">
                    <button
                        type="button"
                        class="inline-flex h-8 w-8 items-center justify-center rounded-lg border border-border/60 bg-card/85 text-muted-foreground shadow-xs backdrop-blur-xs transition-colors hover:bg-accent hover:text-foreground"
                        title="Edit character"
                        aria-label="Edit character"
                        on:click=move |_| on_edit.run(for_edit.clone())
                    >
                        <svg xmlns="http://www.w3.org/2000/svg" width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M11 4H4a2 2 0 0 0-2 2v14a2 2 0 0 0 2 2h14a2 2 0 0 0 2-2v-7"/><path d="M18.5 2.5a2.12 2.12 0 0 1 3 3L12 15l-4 1 1-4Z"/></svg>
                    </button>
                    <DropdownMenu>
                        <DropdownMenuTrigger class="inline-flex h-8 w-8 items-center justify-center rounded-lg border border-border/60 bg-card/85 text-muted-foreground shadow-xs backdrop-blur-xs transition-colors hover:bg-accent hover:text-foreground">
                            <span class="sr-only">"More character actions"</span>
                            <svg xmlns="http://www.w3.org/2000/svg" width="15" height="15" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><circle cx="12" cy="12" r="1"/><circle cx="19" cy="12" r="1"/><circle cx="5" cy="12" r="1"/></svg>
                        </DropdownMenuTrigger>
                        <DropdownMenuContent align=DropdownAlign::End>
                            {
                                let for_duplicate = for_duplicate.clone();
                                let for_export = for_export.clone();
                                let for_delete = for_delete.clone();
                                view! {
                                    <DropdownMenuItem on_select=Callback::new(move |_| on_duplicate.run(for_duplicate.clone()))>
                                        <span class="flex items-center gap-2">
                                            <svg xmlns="http://www.w3.org/2000/svg" width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><rect width="14" height="14" x="8" y="8" rx="2" ry="2"/><path d="M4 16c-1.1 0-2-.9-2-2V4c0-1.1.9-2 2-2h10c1.1 0 2 .9 2 2"/></svg>
                                            "Duplicate"
                                        </span>
                                    </DropdownMenuItem>
                                    <DropdownMenuItem on_select=Callback::new(move |_| on_export.run(for_export.clone()))>
                                        <span class="flex items-center gap-2">
                                            <svg xmlns="http://www.w3.org/2000/svg" width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M12 15V3"/><path d="m7 10 5 5 5-5"/><path d="M21 15v4a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2v-4"/></svg>
                                            "Export JSON"
                                        </span>
                                    </DropdownMenuItem>
                                    <DropdownMenuSeparator />
                                    <DropdownMenuItem
                                        class="text-destructive focus:bg-destructive focus:text-destructive-foreground hover:bg-destructive hover:text-destructive-foreground"
                                        on_select=Callback::new(move |_| on_delete.run(for_delete.clone()))
                                    >
                                        <span class="flex items-center gap-2">
                                            <svg xmlns="http://www.w3.org/2000/svg" width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M3 6h18"/><path d="M19 6v14c0 1-1 2-2 2H7c-1 0-2-1-2-2V6"/><path d="M8 6V4c0-1 1-2 2-2h4c1 0 2 1 2 2v2"/></svg>
                                            "Delete"
                                        </span>
                                    </DropdownMenuItem>
                                }
                            }
                        </DropdownMenuContent>
                    </DropdownMenu>
                </div>
            </div>

            <div class="relative flex flex-1 flex-col px-4 pb-4 pt-0">
                // Avatar overlapping the banner
                <div class="-mt-8 mb-3">
                    {match avatar_url {
                        Some(url) => view! {
                            <img
                                src=url
                                alt=""
                                class="h-14 w-14 rounded-2xl object-cover shadow-md ring-4 ring-card"
                            />
                        }.into_any(),
                        None => view! {
                            <div class=format!(
                                "flex h-14 w-14 items-center justify-center rounded-2xl bg-gradient-to-br {} text-xl font-bold text-white shadow-md ring-4 ring-card",
                                gradient
                            )>
                                {av_initial}
                            </div>
                        }.into_any(),
                    }}
                </div>

                <h3 class="truncate text-base font-semibold tracking-tight" title=name.clone()>{name.clone()}</h3>
                {role.map(|r| view! {
                    <p class="mt-0.5 truncate text-xs font-medium text-primary/90">{r}</p>
                })}

                <p class="mt-2.5 line-clamp-3 flex-1 text-xs leading-relaxed text-muted-foreground">
                    {personality.unwrap_or_else(|| "No personality description yet.".to_string())}
                </p>

                <div class="mt-4 flex flex-col gap-2">
                    <Show when=move || recent_chat.get().is_some()>
                        <A
                            href=move || recent_chat.get().map(|chat| format!("/chat/{}", chat.session_id)).unwrap_or_else(|| "/characters".to_string())
                            attr:title=move || recent_chat.get().map(|chat| chat.title.filter(|t| !t.trim().is_empty()).unwrap_or(chat.character_name)).unwrap_or_default()
                            attr:class="inline-flex h-9 w-full items-center justify-center gap-1.5 rounded-xl border border-input bg-background px-3 text-xs font-medium text-foreground no-underline shadow-xs transition-colors hover:bg-accent"
                        >
                            <svg xmlns="http://www.w3.org/2000/svg" width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M5 12h14"/><path d="m12 5 7 7-7 7"/></svg>
                            "Continue recent"
                        </A>
                    </Show>
                    <button
                        type="button"
                        class="inline-flex h-9 w-full items-center justify-center gap-1.5 rounded-xl bg-primary px-3 text-xs font-semibold text-primary-foreground shadow-xs transition-all active:scale-[0.98] hover:bg-primary/90 disabled:pointer-events-none disabled:opacity-60"
                        disabled=move || starting_chat.get().is_some()
                        attr:aria-busy=move || (starting_chat.get() == Some(id)).to_string()
                        on:click=move |_| on_start.run(id)
                    >
                        <Show
                            when=move || starting_chat.get() == Some(id)
                            fallback=|| view! {
                                <svg xmlns="http://www.w3.org/2000/svg" width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M7.9 20A9 9 0 1 0 4 16.1L2 22Z"/></svg>
                            }
                        >
                            <svg class="h-3.5 w-3.5 animate-spin" xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.2" aria-hidden="true"><path d="M21 12a9 9 0 1 1-6.219-8.56"/></svg>
                        </Show>
                        {move || if starting_chat.get() == Some(id) { "Starting…" } else { "New chat" }}
                    </button>
                </div>
            </div>
        </article>
    }
}

#[component]
fn CharactersEmpty(on_create: Callback<()>, on_import: Callback<()>) -> impl IntoView {
    view! {
        <div class="flex flex-col items-center justify-center rounded-3xl border border-dashed border-border bg-card/50 px-6 py-20 text-center">
            <div class="mb-4 flex h-16 w-16 items-center justify-center rounded-2xl bg-gradient-to-br from-cyan-500 to-blue-600 text-white shadow-lg">
                <svg xmlns="http://www.w3.org/2000/svg" width="28" height="28" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M16 21v-2a4 4 0 0 0-4-4H6a4 4 0 0 0-4 4v2"/><circle cx="9" cy="7" r="4"/><path d="M22 21v-2a4 4 0 0 0-3-3.87"/><path d="M16 3.13a4 4 0 0 1 0 7.75"/></svg>
            </div>
            <h3 class="text-lg font-semibold">"Create your first character"</h3>
            <p class="mt-1.5 max-w-sm text-sm text-muted-foreground">
                "Characters are the personas you roleplay with. Give one a name and personality to start chatting."
            </p>
            <div class="mt-6 flex w-full max-w-xs flex-col gap-2.5 sm:w-auto sm:max-w-none sm:flex-row">
                <button type="button" class=format!("{} min-h-11", BTN_PRIMARY) on:click=move |_| on_create.run(())>
                    <svg xmlns="http://www.w3.org/2000/svg" width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M5 12h14M12 5v14"/></svg>
                    "New character"
                </button>
                <button type="button" class=format!("{} min-h-11", BTN_OUTLINE) on:click=move |_| on_import.run(())>
                    "Import JSON"
                </button>
            </div>
        </div>
    }
}

#[component]
fn CharactersSkeleton() -> impl IntoView {
    view! {
        <div class="grid grid-cols-1 gap-4 sm:grid-cols-2 lg:grid-cols-3 xl:grid-cols-4">
            {(0..4).map(|_| view! {
                <div class="overflow-hidden rounded-2xl border border-border bg-card shadow-xs">
                    <div class="h-16 animate-pulse bg-muted"></div>
                    <div class="p-4 pt-3">
                        <div class="-mt-10 mb-3 h-14 w-14 animate-pulse rounded-2xl bg-muted ring-4 ring-card"></div>
                        <div class="h-4 w-1/2 animate-pulse rounded bg-muted"></div>
                        <div class="mt-2 h-3 w-1/3 animate-pulse rounded bg-muted"></div>
                        <div class="mt-4 h-3 w-full animate-pulse rounded bg-muted"></div>
                        <div class="mt-2 h-3 w-4/5 animate-pulse rounded bg-muted"></div>
                        <div class="mt-5 h-9 w-full animate-pulse rounded-xl bg-muted"></div>
                    </div>
                </div>
            }).collect::<Vec<_>>()}
        </div>
    }
}
