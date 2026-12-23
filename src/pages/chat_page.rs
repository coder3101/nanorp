use crate::components::chat::chat_header::ChatHeader;
use crate::components::chat::chat_input::ChatInput;
use crate::components::chat::message_list::MessageList;
use crate::components::chat::scene_bar::SceneBar;
use crate::components::chat::stage_effects::use_stage_effects;
use crate::components::layout::CurrentSession;
use crate::components::ui::toast::use_toast;
use crate::models::character::Character;
use crate::models::message::{
    ActiveGenerationInfo, Attachment, GenerationOutcome, ImageUpload, Message, MessageRole,
};
use crate::server::character::get_character;
use crate::server::chat::{
    edit_user_message, get_active_generation, get_chat_messages, get_chat_session,
    resume_chat_stream, stop_generation as request_stop, stream_chat_reply, stream_regenerate,
};
use crate::server::prop::{get_session_prop_ids, set_session_props};
use crate::server::settings::get_settings;
use crate::services::generation_tracker::{
    use_generation_tracker, GenerationMeta, GenerationPhase, PendingSubmission,
};
use leptos::prelude::*;
use leptos_router::components::A;
use leptos_router::hooks::use_params_map;
use uuid::Uuid;

#[derive(Clone)]
struct SessionData {
    character: Option<Character>,
    messages: Vec<Message>,
    active_generation: Option<ActiveGenerationInfo>,
    enabled_prop_ids: Vec<Uuid>,
}

async fn load_session(id: Uuid) -> Result<SessionData, String> {
    let session = get_chat_session(id).await.map_err(|e| e.to_string())?;
    let Some(session) = session else {
        return Err("Session not found".to_string());
    };
    let (character, messages, active_generation, prop_ids) = futures::join!(
        get_character(session.character_id),
        get_chat_messages(id),
        get_active_generation(id),
        get_session_prop_ids(id),
    );
    Ok(SessionData {
        character: character.map_err(|e| e.to_string())?,
        messages: messages.map_err(|e| e.to_string())?,
        active_generation: active_generation.ok().flatten(),
        enabled_prop_ids: prop_ids.ok().unwrap_or_default(),
    })
}

/// Router wrapper. Keying the actual session controller by UUID is the central
/// isolation guarantee: Leptos must dispose A's local state before mounting B.
#[component]
pub fn ChatPage() -> impl IntoView {
    let params = use_params_map();
    let session_id = Signal::derive(move || {
        params.with(|params| params.get("id").and_then(|id| Uuid::parse_str(&id).ok()))
    });

    view! {
        <Show
            when=move || session_id.get().is_some()
            fallback=|| view! { <leptos_router::components::Redirect path="/characters"/> }
        >
            <For
                each={move || session_id.get().into_iter().collect::<Vec<_>>()}
                key=|id| *id
                let:id
            >
                <ChatSession session_id=id />
            </For>
        </Show>
    }
}

#[component]
fn ChatSession(session_id: Uuid) -> impl IntoView {
    let sid = session_id;
    let toast = use_toast();
    let tracker = use_generation_tracker();
    let messages = RwSignal::new(Vec::<Message>::new());
    let character = RwSignal::new(Option::<Character>::None);
    let selected_provider = RwSignal::new(Option::<Uuid>::None);
    let selected_model = RwSignal::new(Option::<String>::None);
    let enabled_prop_ids = RwSignal::new(Vec::<Uuid>::new());
    let has_any_provider = RwSignal::new(Option::<bool>::None);
    let load_error = RwSignal::new(Option::<String>::None);
    let history_error = RwSignal::new(Option::<String>::None);
    let clear_revision = RwSignal::new(0_u64);
    let force_scroll_rev = RwSignal::new(0_u64);
    let notice_dismissed = RwSignal::new(false);
    let mounted = RwSignal::new(true);

    let current_session = expect_context::<CurrentSession>();
    current_session.0.set(Some(sid));
    on_cleanup(move || {
        mounted.set(false);
        if current_session.0.get_untracked() == Some(sid) {
            current_session.0.set(None);
        }
    });

    let settings_res = LocalResource::new(move || async move { get_settings().await });
    let preferred_model = Signal::derive(move || {
        settings_res
            .get()
            .and_then(|result| result.ok())
            .and_then(|settings| settings.default_model)
    });
    let render_thinking = Signal::derive(move || {
        settings_res
            .get()
            .and_then(|result| result.ok())
            .map(|settings| settings.render_thinking)
            .unwrap_or(true)
    });

    let active_for_session = Signal::derive(move || tracker.active.get().get(&sid).cloned());
    let is_generating = Signal::derive(move || active_for_session.get().is_some());
    let is_stopping = Signal::derive(move || {
        active_for_session
            .get()
            .is_some_and(|active| active.phase.get() == GenerationPhase::Stopping)
    });
    let streaming_msg_id = Signal::derive(move || is_generating.get().then_some(sid));
    let streaming_content = Signal::derive(move || {
        active_for_session
            .get()
            .map(|active| active.content.get())
            .unwrap_or_default()
    });
    let streaming_props = Signal::derive(move || {
        active_for_session
            .get()
            .map(|active| active.prop_calls.get())
            .unwrap_or_default()
    });
    let finished = Signal::derive(move || tracker.finished.get().get(&sid).cloned());

    // Reload only this mounted session. A generation finishing for another
    // route can therefore never replace the visible history.
    let tracker_finish = tracker.clone();
    let toast_finish = toast.clone();
    let reload_history = Callback::new(move |_: ()| {
        if mounted.try_get_untracked() != Some(true) {
            return;
        }
        let tracker_finished = tracker_finish.clone();
        let toast_finished = toast_finish.clone();
        leptos::task::spawn_local(async move {
            match get_chat_messages(sid).await {
                Ok(loaded) => {
                    let _ = tracker_finished.reconcile_submission(sid, &loaded);
                    if mounted.try_get_untracked() != Some(true) {
                        return;
                    }
                    let _ = history_error.try_set(None);
                    let _ = messages.try_set(loaded);
                }
                Err(error) => {
                    if mounted.try_get_untracked() != Some(true) {
                        return;
                    }
                    let text = error.to_string();
                    let _ = history_error.try_set(Some(text));
                    if tracker_finished
                        .finished
                        .get_untracked()
                        .get(&sid)
                        .is_some_and(|entry| !entry.content.is_empty())
                    {
                        toast_finished
                            .warning("Reply finished, but history could not be refreshed");
                    }
                }
            }
        });
    });

    // Reconcile offscreen submissions even if the originating ChatSession
    // already unmounted; visible reload is driven reactively by the Effect
    // below so A -> B -> A navigation mid-generation still updates ChatSession #2!
    let tracker_offscreen = tracker.clone();
    let on_generation_finish = Callback::new(move |finished_sid: Uuid| {
        if finished_sid != sid {
            return;
        }
        if mounted.try_get_untracked() == Some(true) {
            return;
        }
        let tracker_finished = tracker_offscreen.clone();
        leptos::task::spawn_local(async move {
            if let Ok(loaded) = get_chat_messages(sid).await {
                tracker_finished.reconcile_submission(sid, &loaded);
            }
        });
    });

    // Trigger full-screen visual & haptic Stage Effects when newly arriving
    // streaming Prop calls use the Effect template (without replaying old history).
    let stage_bus = use_stage_effects();
    let played_effects = StoredValue::new(std::collections::HashSet::<Uuid>::new());
    Effect::new(move |_| {
        let live_calls = streaming_props.get();
        let Some(bus) = stage_bus else {
            return;
        };
        for call in live_calls {
            if call.style.template != crate::models::prop::PropTemplate::Effect {
                continue;
            }
            let mut is_new = false;
            played_effects.update_value(|seen| {
                is_new = seen.insert(call.id);
            });
            if is_new {
                let effect = call
                    .arguments
                    .get("effect")
                    .and_then(|v| v.as_str())
                    .or_else(|| call.result.get("effect").and_then(|v| v.as_str()))
                    .unwrap_or("confetti");
                let intensity = call
                    .arguments
                    .get("intensity")
                    .and_then(|v| v.as_str())
                    .or_else(|| call.result.get("intensity").and_then(|v| v.as_str()))
                    .unwrap_or("medium");
                let vibrate = call
                    .arguments
                    .get("vibrate")
                    .and_then(|v| v.as_bool())
                    .or_else(|| call.result.get("vibrate").and_then(|v| v.as_bool()))
                    .unwrap_or_else(|| {
                        matches!(
                            effect.to_lowercase().as_str(),
                            "vibrate" | "bloodbath" | "shake"
                        )
                    });
                bus.trigger(effect, intensity, vibrate);
            }
        }
    });

    // Reload persisted history whenever this session transitions from
    // generating -> idle, whether the stream was started here or before a
    // route round-trip (A -> B -> A) or after a page refresh re-attach.
    let was_generating = StoredValue::new(is_generating.get_untracked());
    Effect::new(move |_| {
        let now_generating = is_generating.get();
        if was_generating.get_value() && !now_generating {
            reload_history.run(());
        }
        was_generating.set_value(now_generating);
    });

    let refresh_after_accept = Callback::new(move |_: ()| {
        if mounted.try_get_untracked() != Some(true) {
            return;
        }
        leptos::task::spawn_local(async move {
            if let Ok(loaded) = get_chat_messages(sid).await {
                if mounted.try_get_untracked() == Some(true) {
                    let _ = messages.try_set(loaded);
                }
            }
        });
    });

    let noop_accepted = Callback::new(move |_: ()| {});

    // Helper to attach to an already-running server generation (used on
    // page refresh, second tab, or returning from a backgrounded mobile PWA).
    let tracker_attach = tracker.clone();
    let toast_attach = toast.clone();
    let attach_live = Callback::new(move |active_info: ActiveGenerationInfo| {
        if tracker_attach.is_active(sid) {
            return;
        }
        notice_dismissed.set(false);
        if selected_provider.get_untracked().is_none() {
            selected_provider.set(Some(active_info.provider_id));
        }
        if selected_model.get_untracked().is_none() {
            selected_model.set(Some(active_info.model.clone()));
        }
        tracker_attach.start(
            sid,
            GenerationMeta {
                replacing_response: false,
                model: Some(active_info.model),
                provider_id: Some(active_info.provider_id),
            },
            Box::pin(resume_chat_stream(sid)),
            toast_attach.clone(),
            noop_accepted,
            on_generation_finish,
        );
    });

    let session_res = LocalResource::new(move || load_session(sid));
    let loading = Signal::derive(move || session_res.get().is_none());

    // When a mobile PWA or background tab returns to the foreground, check
    // whether the server is still generating (re-attach!) or finished while
    // suspended (reconcile persisted history cleanly).
    #[cfg(feature = "hydrate")]
    {
        use leptos::wasm_bindgen::closure::Closure;
        use leptos::wasm_bindgen::JsCast;

        let tracker_vis = tracker.clone();
        let cb = Closure::<dyn FnMut(leptos::web_sys::Event)>::new(move |_| {
            let hidden = leptos::web_sys::window()
                .and_then(|w| w.document())
                .map(|d| d.hidden())
                .unwrap_or(false);
            if hidden
                || mounted.try_get_untracked() != Some(true)
                || loading.try_get_untracked().unwrap_or(true)
            {
                return;
            }
            if tracker_vis.is_active(sid) {
                return;
            }
            let tracker_bg = tracker_vis.clone();
            leptos::task::spawn_local(async move {
                let (active, loaded) =
                    futures::join!(get_active_generation(sid), get_chat_messages(sid));
                if mounted.try_get_untracked() != Some(true) {
                    return;
                }
                if let Ok(loaded) = loaded {
                    let prev_len = messages.try_with_untracked(|m| m.len()).unwrap_or(0);
                    let _ = tracker_bg.reconcile_submission(sid, &loaded);
                    if loaded.len() != prev_len {
                        // Clear any stale transport failure caused by OS
                        // suspending the fetch stream while backgrounded.
                        tracker_bg.finished.update(|m| {
                            m.remove(&sid);
                        });
                        let _ = history_error.try_set(None);
                        let _ = messages.try_set(loaded);
                    }
                }
                if let Ok(Some(info)) = active {
                    attach_live.try_run(info);
                }
            });
        });
        let doc = leptos::web_sys::window().and_then(|w| w.document());
        if let Some(ref d) = doc {
            let _ =
                d.add_event_listener_with_callback("visibilitychange", cb.as_ref().unchecked_ref());
        }
        let guard = StoredValue::new_local((doc, cb));
        on_cleanup(move || {
            guard.with_value(|(doc, cb)| {
                if let Some(d) = doc {
                    let _ = d.remove_event_listener_with_callback(
                        "visibilitychange",
                        cb.as_ref().unchecked_ref(),
                    );
                }
            });
        });
    }

    let load_tracker = tracker.clone();
    Effect::new(move |_| match session_res.get() {
        Some(Ok(data)) => {
            load_error.set(None);
            let _ = load_tracker.reconcile_submission(sid, &data.messages);
            character.set(data.character.clone());
            messages.set(data.messages.clone());
            enabled_prop_ids.set(data.enabled_prop_ids.clone());

            // If the page was refreshed (or opened in a second tab) while the
            // server is still generating a reply for this session, re-attach
            // immediately to the live broadcast stream!
            if let Some(active_info) = data.active_generation {
                attach_live.run(active_info);
            }
        }
        Some(Err(error)) => {
            load_error.set(Some(error));
            character.set(None);
            messages.set(Vec::new());
        }
        None => {}
    });

    // Created once under the component's stable owner so it survives when the
    // Send button swaps to Stop the moment generation starts.
    // Note: `clear_revision` is NOT bumped here because `send_message` already
    // cleared the composer on dispatch; bumping it again on server acceptance
    // would wipe any follow-up draft the user started typing while waiting.
    let on_accepted = {
        let tracker = tracker.clone();
        Callback::new(move |_| {
            tracker.accept_submission(sid);
            if mounted.try_get_untracked() == Some(true) {
                refresh_after_accept.try_run(());
            }
        })
    };

    let send_message = {
        let tracker = tracker.clone();
        let toast = toast.clone();
        Callback::new(move |(content, images): (String, Vec<ImageUpload>)| {
            if is_generating.get_untracked() || loading.get_untracked() {
                return;
            }
            let Some(provider_id) = selected_provider.get_untracked() else {
                toast.error("Select a model first");
                return;
            };
            let Some(model) = selected_model.get_untracked() else {
                toast.error("Select a model first");
                return;
            };

            notice_dismissed.set(false);
            let previous_user_id = messages.with_untracked(|items| {
                items
                    .iter()
                    .rev()
                    .find(|message| message.role == MessageRole::User)
                    .map(|message| message.id)
            });
            tracker.begin_submission(
                sid,
                PendingSubmission {
                    content: content.clone(),
                    image_count: images.len(),
                    previous_user_id,
                },
            );

            // Render optimistic image previews immediately via data: URLs so
            // attached images don't vanish until the server responds.
            let optimistic_id = Uuid::new_v4();
            let now = chrono::Utc::now();
            let optimistic_attachments = images
                .iter()
                .map(|img| Attachment {
                    id: Uuid::new_v4(),
                    message_id: optimistic_id,
                    content_type: img.content_type.clone(),
                    file_path: format!("data:{};base64,{}", img.content_type, img.data),
                    original_name: img.original_name.clone(),
                    file_size: img.data.len() as u64 * 3 / 4,
                    created_at: now,
                })
                .collect();

            messages.update(|items| {
                items.push(Message {
                    id: optimistic_id,
                    session_id: sid,
                    role: MessageRole::User,
                    content: content.clone(),
                    attachments: optimistic_attachments,
                    prop_calls: Vec::new(),
                    model_used: None,
                    provider_id: None,
                    created_at: now,
                })
            });
            force_scroll_rev.update(|r| *r += 1);

            // Empty the composer as soon as the user sends, rather than waiting
            // for the server/provider to accept and begin the reply; the
            // optimistic bubble above already shows the submitted text.
            clear_revision.update(|revision| *revision += 1);

            let toast_send = toast.clone();
            tracker.start(
                sid,
                GenerationMeta {
                    replacing_response: false,
                    model: Some(model.clone()),
                    provider_id: Some(provider_id),
                },
                Box::pin(stream_chat_reply(sid, content, images, provider_id, model)),
                toast_send,
                on_accepted,
                on_generation_finish,
            );
        })
    };

    let start_regeneration = {
        let tracker = tracker.clone();
        let toast = toast.clone();
        Callback::new(move |_: ()| {
            if is_generating.get_untracked() || loading.get_untracked() {
                return;
            }
            let Some(provider_id) = selected_provider.get_untracked() else {
                toast.error("Select a model first");
                return;
            };
            let Some(model) = selected_model.get_untracked() else {
                toast.error("Select a model first");
                return;
            };
            notice_dismissed.set(false);
            force_scroll_rev.update(|r| *r += 1);
            tracker.start(
                sid,
                GenerationMeta {
                    replacing_response: true,
                    model: Some(model.clone()),
                    provider_id: Some(provider_id),
                },
                Box::pin(stream_regenerate(sid, provider_id, model)),
                toast.clone(),
                refresh_after_accept,
                on_generation_finish,
            );
        })
    };

    let toast_regenerate = toast.clone();
    let regenerate = Callback::new(move |assistant_id: Uuid| {
        let valid_target = messages.get_untracked().last().is_some_and(|message| {
            message.id == assistant_id && message.role == MessageRole::Assistant
        });
        if !valid_target {
            toast_regenerate.warning("Only the latest response can be regenerated");
            return;
        }
        start_regeneration.run(());
    });

    let toast_for_edit = toast.clone();
    let edit_message = Callback::new(move |payload: crate::models::message::EditPayload| {
        let toast_edit = toast_for_edit.clone();
        leptos::task::spawn_local(async move {
            if let Err(error) = edit_user_message(
                payload.message_id,
                payload.content,
                payload.keep_attachment_ids,
                payload.new_images,
            )
            .await
            {
                toast_edit.error(format!("Edit failed: {error}"));
                return;
            }
            match get_chat_messages(sid).await {
                Ok(loaded) => {
                    if mounted.try_get_untracked() != Some(true) {
                        return;
                    }
                    let _ = messages.try_set(loaded);
                }
                Err(error) => {
                    let _ = history_error.try_set(Some(error.to_string()));
                    return;
                }
            }
            start_regeneration.try_run(());
        });
    });

    let stop_generation = {
        let tracker = tracker.clone();
        let toast = toast.clone();
        Callback::new(move |_: ()| {
            tracker.request_stopping(sid);
            let tracker = tracker.clone();
            let toast = toast.clone();
            leptos::task::spawn_local(async move {
                match request_stop(sid).await {
                    Ok(true) => {}
                    Ok(false) => tracker.stop_request_failed(sid),
                    Err(error) => {
                        tracker.stop_request_failed(sid);
                        toast.error(format!("Couldn't stop generation: {error}"));
                    }
                }
            });
        })
    };

    let display_messages = Signal::derive(move || {
        let mut list = messages.get();
        let active = active_for_session.get();
        if let Some(active_generation) = active.as_ref() {
            if active_generation.replacing_response {
                while list
                    .last()
                    .is_some_and(|message| message.role == MessageRole::Assistant)
                {
                    list.pop();
                }
            }
            list.push(Message {
                id: sid,
                session_id: sid,
                role: MessageRole::Assistant,
                content: String::new(),
                attachments: Vec::new(),
                prop_calls: Vec::new(),
                model_used: active_generation
                    .model
                    .clone()
                    .or_else(|| selected_model.get()),
                provider_id: active_generation
                    .provider_id
                    .or_else(|| selected_provider.get()),
                created_at: chrono::Utc::now(),
            });
        }
        list
    });

    let send_disabled = Signal::derive(move || selected_model.get().is_none() || loading.get());
    let can_retry_regen = Signal::derive(move || {
        messages.with(|list| list.last().is_some_and(|msg| msg.role == MessageRole::User))
    });

    let select_choice = Callback::new(move |choice: String| {
        send_message.run((choice, Vec::new()));
    });

    let disable_props_and_retry = {
        let toast = toast.clone();
        Callback::new(move |_: ()| {
            let toast = toast.clone();
            leptos::task::spawn_local(async move {
                match set_session_props(sid, Vec::new()).await {
                    Ok(_) => {
                        let _ = enabled_prop_ids.try_set(Vec::new());
                        start_regeneration.try_run(());
                    }
                    Err(e) => {
                        toast.error(format!("Couldn't disable Props: {e}"));
                    }
                }
            });
        })
    };

    view! {
        <Show
            when=move || load_error.get().is_none()
            fallback=move || view! {
                <div class="flex h-full flex-col items-center justify-center p-6 text-center">
                    <div class="mb-4 flex h-12 w-12 items-center justify-center rounded-2xl bg-destructive/12 text-destructive">
                        <svg xmlns="http://www.w3.org/2000/svg" width="22" height="22" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="m21.73 18-8-14a2 2 0 0 0-3.48 0l-8 14A2 2 0 0 0 4 21h16a1.73 1.73 0 0 0 1.73-3Z"/><path d="M12 9v4"/><path d="M12 17h.01"/></svg>
                    </div>
                    <h2 class="text-lg font-semibold">"Couldn't load this conversation"</h2>
                    <p class="mt-1.5 max-w-sm break-words text-sm text-muted-foreground">{move || load_error.get().unwrap_or_default()}</p>
                    <div class="mt-6 flex flex-wrap justify-center gap-2.5">
                        <button
                            type="button"
                            class="inline-flex h-10 items-center rounded-xl border border-input bg-card px-4 text-sm font-medium shadow-xs transition-colors hover:bg-accent"
                            on:click=move |_| session_res.refetch()
                        >
                            "Try again"
                        </button>
                        <A
                            href="/characters"
                            attr:class="inline-flex h-10 items-center rounded-xl bg-primary px-4 text-sm font-medium text-primary-foreground shadow-sm no-underline hover:bg-primary/90"
                        >
                            "Start a new chat"
                        </A>
                    </div>
                </div>
            }
        >
            <div class="flex h-full min-h-0 flex-col bg-background">
                <ChatHeader
                    character=Signal::derive(move || character.get())
                    selected_provider=selected_provider
                    selected_model=selected_model
                    preferred_model=preferred_model
                    is_generating=is_generating
                    has_any_provider=has_any_provider
                />

                <SceneBar
                    messages=display_messages
                    streaming_props=streaming_props
                />

                <MessageList
                    messages=display_messages
                    session_id=Signal::derive(move || Some(sid))
                    character_name=Signal::derive(move || character.get().map(|c| c.name).unwrap_or_default())
                    character_avatar=Signal::derive(move || character.get().and_then(|c| c.avatar_path))
                    streaming_msg_id=streaming_msg_id
                    streaming_content=streaming_content
                    streaming_props=streaming_props
                    render_thinking=render_thinking
                    loading=loading
                    actions_disabled=is_generating
                    force_scroll_rev=force_scroll_rev.into()
                    on_edit=edit_message
                    on_regenerate=regenerate
                    on_select_choice=Some(select_choice)
                />

                // Helpful guidance when no providers are configured yet.
                <Show when=move || has_any_provider.get() == Some(false)>
                    <div class="px-2.5 pb-1 sm:px-5">
                        <div class="mx-auto flex max-w-3xl flex-wrap items-center justify-between gap-2.5 rounded-2xl border border-border/80 bg-card/90 px-3.5 py-2.5 text-xs shadow-xs backdrop-blur-md">
                            <span class="text-muted-foreground">
                                "No model provider configured yet. Add Ollama or an OpenAI-compatible API to start chatting."
                            </span>
                            <A
                                href="/settings"
                                attr:class="inline-flex h-8 shrink-0 items-center rounded-full bg-primary px-3.5 font-semibold text-primary-foreground no-underline shadow-xs transition-all hover:brightness-110"
                            >
                                "Add provider"
                            </A>
                        </div>
                    </div>
                </Show>

                <Show when=move || history_error.get().is_some()>
                    <div class="px-2.5 pb-1 sm:px-5" role="alert">
                        <div class="mx-auto flex max-w-3xl flex-wrap items-center justify-between gap-2 rounded-2xl border border-destructive/30 bg-destructive/10 px-3.5 py-2 text-xs shadow-xs backdrop-blur-md">
                            <span class="font-medium text-destructive">"Couldn't refresh conversation history."</span>
                            <button
                                type="button"
                                class="inline-flex h-7 items-center rounded-full border border-destructive/30 bg-background px-3 font-medium text-foreground transition-colors hover:bg-accent"
                                on:click=move |_| reload_history.run(())
                            >
                                "Retry"
                            </button>
                        </div>
                    </div>
                </Show>

                <Show when=move || finished.get().is_some() && !notice_dismissed.get()>
                    {move || finished.get().map(|result| {
                        let failed = result.receipt.outcome == GenerationOutcome::Failed;
                        let stopped = result.receipt.outcome == GenerationOutcome::Stopped;
                        let tools_unsupported = result.receipt.tools_unsupported;
                        let message = if failed {
                            result.receipt.error.unwrap_or_else(|| "Generation failed.".to_string())
                        } else if stopped {
                            if result.receipt.persisted {
                                "Generation stopped — partial response saved.".to_string()
                            } else {
                                "Generation stopped.".to_string()
                            }
                        } else {
                            String::new()
                        };
                        view! {
                            <Show when=move || failed || stopped>
                                <div
                                    class="px-2.5 pb-1 sm:px-5 animate-fade-in"
                                    role=move || if failed { "alert" } else { "status" }
                                >
                                    <div class=format!(
                                        "mx-auto flex max-w-3xl items-center gap-2 rounded-2xl border px-3.5 py-2 text-xs shadow-xs backdrop-blur-md {}",
                                        if failed {
                                            "border-destructive/30 bg-destructive/10 text-destructive"
                                        } else {
                                            "border-border/80 bg-card/90 text-muted-foreground"
                                        }
                                    )>
                                        <span class="min-w-0 flex-1 break-words py-0.5 font-medium">{message.clone()}</span>
                                        <Show when=move || failed && tools_unsupported && can_retry_regen.get()>
                                            <button
                                                type="button"
                                                class="inline-flex h-7 shrink-0 items-center rounded-full bg-primary px-3 font-semibold text-primary-foreground shadow-xs transition-all hover:brightness-110"
                                                on:click=move |_| disable_props_and_retry.run(())
                                            >
                                                "Disable Props & Retry"
                                            </button>
                                        </Show>
                                        <Show when=move || failed && !tools_unsupported && can_retry_regen.get()>
                                            <button
                                                type="button"
                                                class="inline-flex h-7 shrink-0 items-center rounded-full border border-destructive/30 bg-background px-3 font-medium text-foreground transition-colors hover:bg-accent"
                                                on:click=move |_| start_regeneration.run(())
                                            >
                                                "Retry"
                                            </button>
                                        </Show>
                                        <button
                                            type="button"
                                            class="inline-flex h-7 w-7 shrink-0 items-center justify-center rounded-full text-muted-foreground transition-colors hover:bg-accent hover:text-foreground"
                                            aria-label="Dismiss generation status"
                                            on:click=move |_| notice_dismissed.set(true)
                                        >
                                            "✕"
                                        </button>
                                    </div>
                                </div>
                            </Show>
                        }
                    })}
                </Show>

                <ChatInput
                    session_id=sid
                    enabled_prop_ids=enabled_prop_ids
                    character_name=Signal::derive(move || character.get().map(|c| c.name).unwrap_or_default())
                    on_send=send_message
                    on_stop=stop_generation
                    is_streaming=is_generating
                    is_stopping=is_stopping
                    send_disabled=send_disabled
                    clear_revision=clear_revision.into()
                />
            </div>
        </Show>
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::services::generation_tracker::submission_was_persisted;

    fn user_message(id: Uuid, content: &str) -> Message {
        Message {
            id,
            session_id: Uuid::new_v4(),
            role: MessageRole::User,
            content: content.to_string(),
            attachments: Vec::new(),
            prop_calls: Vec::new(),
            model_used: None,
            provider_id: None,
            created_at: chrono::Utc::now(),
        }
    }

    #[test]
    fn repeated_text_does_not_count_an_old_message_as_the_new_submission() {
        let old_id = Uuid::new_v4();
        let submission = PendingSubmission {
            content: "same text".to_string(),
            image_count: 0,
            previous_user_id: Some(old_id),
        };
        assert!(!submission_was_persisted(
            &submission,
            &[user_message(old_id, "same text")]
        ));
        assert!(submission_was_persisted(
            &submission,
            &[
                user_message(old_id, "same text"),
                user_message(Uuid::new_v4(), "same text")
            ]
        ));
    }
}
