use crate::components::avatar::{gradient as avatar_gradient, initial};
use crate::components::chat::message_bubble::MessageBubble;
use crate::components::ui::scroll_area::ScrollArea;
use crate::models::message::{Message, MessageRole};
use crate::models::prop::PropCall;
use leptos::html;
use leptos::prelude::*;
use std::hash::{Hash, Hasher};
use uuid::Uuid;

/// Threshold (in px) within which scrolling downward re-pins auto-scroll to
/// the bottom. Kept tight so nudging up even 25–40 px during generation stays
/// detached instead of getting yanked back down by the next token.
const REPIN_THRESHOLD_PX: f64 = 16.0;

#[derive(Debug, Clone, Copy, PartialEq)]
struct ScrollMetrics {
    top: f64,
    scroll_height: f64,
    client_height: f64,
}

impl ScrollMetrics {
    fn max_top(self) -> f64 {
        (self.scroll_height - self.client_height).max(0.0)
    }

    fn distance_from_bottom(self) -> f64 {
        (self.max_top() - self.top).max(0.0)
    }
}

/// Pure scroll transition function, exercised by unit tests.
///
/// Decides the next `pinned_to_bottom` state when a user-initiated `scroll`
/// event fires:
/// - Scrolling upward while content height did not shrink ALWAYS unpins.
/// - Content shrinking (e.g. a ThinkingBlock collapsing or regeneration
///   removing the old bubble) NEVER unpins a pinned viewer.
/// - Re-pinning requires scrolling back to the very bottom (within
///   `REPIN_THRESHOLD_PX`), preventing small scroll-ups from being yanked back.
fn next_pinned_state(was_pinned: bool, prev: ScrollMetrics, curr: ScrollMetrics) -> bool {
    let dist = curr.distance_from_bottom();
    let content_shrank = curr.scroll_height + 1.0 < prev.scroll_height;
    let viewport_changed = (curr.client_height - prev.client_height).abs() > 1.0;
    let scrolled_up = curr.top + 2.0 < prev.top;
    let scrolled_down = curr.top > prev.top + 0.5;

    if scrolled_up && !content_shrank && !viewport_changed {
        return false;
    }
    if was_pinned {
        if content_shrank || viewport_changed {
            return true;
        }
        // If content grew rapidly while pinned, the browser hasn't been scrolled
        // down yet by our RAF; don't mistake layout growth for a user scroll-up.
        if curr.scroll_height > prev.scroll_height + 1.0 && !scrolled_up {
            return true;
        }
        dist <= REPIN_THRESHOLD_PX
    } else {
        // Detached: only re-attach once the user reaches the bottom.
        dist <= 4.0 || (scrolled_down && dist <= REPIN_THRESHOLD_PX)
    }
}

fn message_key(message: &Message) -> u64 {
    let mut hash = std::collections::hash_map::DefaultHasher::new();
    message.id.hash(&mut hash);
    message.content.hash(&mut hash);
    message.model_used.hash(&mut hash);
    for attachment in &message.attachments {
        attachment.id.hash(&mut hash);
        attachment.file_path.hash(&mut hash);
    }
    for prop in &message.prop_calls {
        prop.id.hash(&mut hash);
    }
    hash.finish()
}

/// Only the latest completed assistant response after a real user turn is a
/// valid target for the backend's regenerate-from-last-user operation.
fn regeneratable_message(messages: &[Message]) -> Option<Uuid> {
    let (last_index, last) = messages.iter().enumerate().next_back()?;
    if last.role != MessageRole::Assistant {
        return None;
    }
    (last_index > 0 && messages[last_index - 1].role == MessageRole::User).then_some(last.id)
}

#[component]
pub fn MessageList(
    messages: Signal<Vec<Message>>,
    session_id: Signal<Option<Uuid>>,
    #[prop(into)] character_name: Signal<String>,
    #[prop(into)] character_avatar: Signal<Option<String>>,
    #[prop(optional)] streaming_msg_id: Signal<Option<Uuid>>,
    #[prop(optional)] streaming_content: Signal<String>,
    #[prop(optional)] streaming_props: Signal<Vec<PropCall>>,
    #[prop(into)] render_thinking: Signal<bool>,
    #[prop(optional)] loading: Signal<bool>,
    #[prop(optional)] actions_disabled: Signal<bool>,
    /// Incremented by the parent when the user sends a message or regenerates,
    /// forcing the viewport back to the bottom even if they were reading up.
    #[prop(optional)]
    force_scroll_rev: Signal<u64>,
    #[prop(optional)] on_edit: Option<Callback<crate::models::message::EditPayload>>,
    #[prop(optional)] on_regenerate: Option<Callback<Uuid>>,
    #[prop(default = None)] on_select_choice: Option<Callback<String>>,
) -> impl IntoView {
    let scroll_ref = NodeRef::<html::Div>::new();
    let content_ref = NodeRef::<html::Div>::new();
    let pinned_to_bottom = RwSignal::new(true);
    let new_below = RwSignal::new(false);

    let prev_metrics = StoredValue::new(ScrollMetrics {
        top: 0.0,
        scroll_height: 0.0,
        client_height: 0.0,
    });
    let programmatic_scroll = StoredValue::new(false);
    #[cfg(feature = "hydrate")]
    let raf_scheduled = StoredValue::new(false);
    let last_seen_count = StoredValue::new(0_usize);
    let last_seen_stream_len = StoredValue::new(0_usize);
    let last_seen_props_len = StoredValue::new(0_usize);
    let was_loading = StoredValue::new(true);

    let read_metrics = move || -> Option<ScrollMetrics> {
        scroll_ref.get_untracked().map(|el| ScrollMetrics {
            top: el.scroll_top() as f64,
            scroll_height: el.scroll_height() as f64,
            client_height: el.client_height() as f64,
        })
    };

    // Single-flight RAF scroll-to-bottom so streaming at 60+ tokens/sec never
    // thrashes layout and always lands after DOM/markdown paint has settled.
    let schedule_scroll_to_bottom = move || {
        #[cfg(feature = "hydrate")]
        {
            if raf_scheduled.try_get_value().unwrap_or(true) {
                return;
            }
            let _ = raf_scheduled.try_set_value(true);
            request_animation_frame(move || {
                let _ = raf_scheduled.try_set_value(false);
                if !pinned_to_bottom.try_get_untracked().unwrap_or(false) {
                    return;
                }
                if let Some(Some(el)) = scroll_ref.try_get_untracked() {
                    let max = (el.scroll_height() - el.client_height()).max(0);
                    let _ = programmatic_scroll.try_set_value(true);
                    el.set_scroll_top(max);
                    let _ = prev_metrics.try_set_value(ScrollMetrics {
                        top: el.scroll_top() as f64,
                        scroll_height: el.scroll_height() as f64,
                        client_height: el.client_height() as f64,
                    });
                    // Clear the programmatic flag on the next frame, after the
                    // browser delivers the scroll event caused by set_scroll_top.
                    request_animation_frame(move || {
                        let _ = programmatic_scroll.try_set_value(false);
                    });
                }
            });
        }
    };

    let on_scroll = Callback::new(move |_: ()| {
        let Some(curr) = read_metrics() else {
            return;
        };
        if programmatic_scroll.get_value() {
            prev_metrics.set_value(curr);
            return;
        }
        let prev = prev_metrics.get_value();
        let next_pinned = next_pinned_state(pinned_to_bottom.get_untracked(), prev, curr);
        prev_metrics.set_value(curr);
        if next_pinned != pinned_to_bottom.get_untracked() {
            pinned_to_bottom.set(next_pinned);
        }
        if next_pinned {
            new_below.set(false);
        }
    });

    // Wheel-up or downward touch-drag intent arrives *before* the asynchronous
    // scroll event. Unpin immediately so streaming can never fight the user.
    let on_scroll_up = Callback::new(move |_: ()| {
        programmatic_scroll.set_value(false);
        if pinned_to_bottom.get_untracked() {
            pinned_to_bottom.set(false);
        }
        if let Some(curr) = read_metrics() {
            prev_metrics.set_value(curr);
        }
    });

    // Reset pinning cleanly when switching sessions or finishing initial load.
    Effect::new(move |_| {
        let _ = session_id.get();
        let is_loading = loading.get();
        if !is_loading && was_loading.get_value() {
            pinned_to_bottom.set(true);
            new_below.set(false);
            last_seen_count.set_value(messages.with_untracked(|m| m.len()));
            last_seen_stream_len.set_value(streaming_content.with_untracked(|s| s.len()));
            schedule_scroll_to_bottom();
        }
        was_loading.set_value(is_loading);
    });

    // Parent explicitly asked to jump to bottom (user hit Send / Regenerate).
    let last_force_rev = StoredValue::new(force_scroll_rev.get_untracked());
    Effect::new(move |_| {
        let rev = force_scroll_rev.get();
        if rev != last_force_rev.get_value() {
            last_force_rev.set_value(rev);
            pinned_to_bottom.set(true);
            new_below.set(false);
            schedule_scroll_to_bottom();
        }
    });

    // Follow new messages and streaming tokens while pinned; advertise the
    // "New messages" pill only when real content arrives while detached.
    Effect::new(move |_| {
        let count = messages.with(|m| m.len());
        let stream_len = streaming_content.with(|s| s.len());
        let props_len = streaming_props.with(|p| p.len());
        let is_loading = loading.get();

        let grew = count > last_seen_count.get_value()
            || stream_len > last_seen_stream_len.get_value()
            || props_len > last_seen_props_len.get_value();
        last_seen_count.set_value(count);
        last_seen_stream_len.set_value(stream_len);
        last_seen_props_len.set_value(props_len);

        if is_loading {
            return;
        }

        if pinned_to_bottom.get_untracked() {
            schedule_scroll_to_bottom();
        } else if grew {
            new_below.set(true);
        }
    });

    // Observe DOM mutations (markdown re-renders, ThinkingBlock expansion,
    // images loading) and viewport resizes (mobile software keyboard!) so a
    // pinned viewer always stays comfortably at the bottom.
    #[cfg(feature = "hydrate")]
    {
        use leptos::wasm_bindgen::closure::Closure;
        use leptos::wasm_bindgen::JsCast;

        let resize_handle =
            leptos::leptos_dom::helpers::window_event_listener(leptos::ev::resize, move |_| {
                if pinned_to_bottom.try_get_untracked().unwrap_or(false) {
                    schedule_scroll_to_bottom();
                }
            });
        on_cleanup(move || resize_handle.remove());

        let observer_guard = StoredValue::new_local(
            None::<(
                web_sys::MutationObserver,
                Closure<dyn FnMut(js_sys::Array, web_sys::MutationObserver)>,
            )>,
        );
        Effect::new(move |_| {
            let Some(el) = content_ref.get() else {
                return;
            };
            if observer_guard.with_value(|g| g.is_some()) {
                return;
            }
            let cb = Closure::<dyn FnMut(js_sys::Array, web_sys::MutationObserver)>::new(
                move |_records, _obs| {
                    if pinned_to_bottom.try_get_untracked().unwrap_or(false) {
                        schedule_scroll_to_bottom();
                    }
                },
            );
            if let Ok(observer) = web_sys::MutationObserver::new(cb.as_ref().unchecked_ref()) {
                let init = web_sys::MutationObserverInit::new();
                init.set_child_list(true);
                init.set_subtree(true);
                init.set_character_data(true);
                let _ = observer.observe_with_options(el.as_ref(), &init);
                observer_guard.set_value(Some((observer, cb)));
            }
        });
        on_cleanup(move || {
            observer_guard.update_value(|guard| {
                if let Some((observer, _cb)) = guard.take() {
                    observer.disconnect();
                }
            });
        });
    }

    let scroll_to_bottom = move |_| {
        pinned_to_bottom.set(true);
        new_below.set(false);
        if let Some(el) = scroll_ref.get_untracked() {
            let max = (el.scroll_height() - el.client_height()).max(0);
            programmatic_scroll.set_value(true);
            el.set_scroll_top(max);
            prev_metrics.set_value(ScrollMetrics {
                top: el.scroll_top() as f64,
                scroll_height: el.scroll_height() as f64,
                client_height: el.client_height() as f64,
            });
            #[cfg(feature = "hydrate")]
            request_animation_frame(move || {
                let _ = programmatic_scroll.try_set_value(false);
            });
        }
    };

    let has_messages = Signal::derive(move || !messages.get().is_empty());
    let regeneratable = Signal::derive(move || regeneratable_message(&messages.get()));

    view! {
        <div class="relative min-h-0 flex-1">
            <ScrollArea
                class="h-full"
                node_ref=scroll_ref
                on_scroll=on_scroll
                on_scroll_up=on_scroll_up
            >
                <div node_ref=content_ref class="mx-auto w-full max-w-3xl pb-6 pt-3 sm:py-6">
                    <Show when=move || loading.get()>
                        <div class="space-y-4 px-4 py-6" role="status" aria-label="Loading conversation">
                            <div class="ml-auto h-14 w-2/3 animate-pulse rounded-2xl bg-muted"></div>
                            <div class="flex items-start gap-3">
                                <div class="h-8 w-8 shrink-0 animate-pulse rounded-full bg-muted"></div>
                                <div class="h-24 w-4/5 animate-pulse rounded-2xl bg-muted"></div>
                            </div>
                            <div class="ml-auto h-12 w-1/2 animate-pulse rounded-2xl bg-muted"></div>
                        </div>
                    </Show>
                    <Show when=move || !loading.get()>
                        <Show
                            when=move || has_messages.get()
                            fallback=move || {
                                let name = character_name.get();
                                let display = if name.is_empty() {
                                    "your character".to_string()
                                } else {
                                    name.clone()
                                };
                                let avatar = character_avatar.get().filter(|s| !s.is_empty());
                                view! {
                                    <div class="flex min-h-[50dvh] flex-col items-center justify-center px-6 text-center">
                                        {match avatar {
                                            Some(rel) => view! {
                                                <img src=format!("/{rel}") alt="" class="mb-4 h-16 w-16 rounded-2xl object-cover shadow-md ring-2 ring-border" />
                                            }.into_any(),
                                            None => view! {
                                                <div class=format!(
                                                    "mb-4 flex h-16 w-16 items-center justify-center rounded-2xl bg-gradient-to-br {} text-2xl font-bold text-white shadow-md",
                                                    avatar_gradient(&display)
                                                )>
                                                    {initial(&display)}
                                                </div>
                                            }.into_any(),
                                        }}
                                        <p class="text-lg font-semibold tracking-tight">
                                            {format!("Start chatting with {display}")}
                                        </p>
                                        <p class="mt-1.5 max-w-sm text-sm text-muted-foreground">
                                            "Send your first message below to kick off the story."
                                        </p>
                                    </div>
                                }
                            }
                        >
                            <For
                                each=move || messages.get()
                                key=|message| message_key(message)
                                let:message
                            >
                                {
                                    let message_id = message.id;
                                    // All action flags are reactive Signals so existing bubbles
                                    // update immediately when new messages arrive or generation toggles.
                                    let can_edit_sig = Signal::derive(move || !actions_disabled.get());
                                    let can_regen_sig = Signal::derive(move || {
                                        !actions_disabled.get() && regeneratable.get() == Some(message_id)
                                    });
                                    let later_count_sig = Signal::derive(move || {
                                        messages.with(|list| {
                                            list.iter()
                                                .position(|candidate| candidate.id == message_id)
                                                .map(|index| list.len().saturating_sub(index + 1))
                                                .unwrap_or(0)
                                        })
                                    });
                                    let is_latest_sig = Signal::derive(move || {
                                        messages.with(|list| {
                                            list.last().is_some_and(|m| m.id == message_id)
                                        })
                                    });
                                    view! {
                                        <MessageBubble
                                            message=message.clone()
                                            character_name=character_name
                                            character_avatar=character_avatar
                                            is_streaming=Signal::derive(move || streaming_msg_id.get() == Some(message_id))
                                            streaming_content=streaming_content
                                            streaming_props=streaming_props
                                            is_latest=is_latest_sig
                                            render_thinking=render_thinking
                                            can_edit=can_edit_sig
                                            later_message_count=later_count_sig
                                            can_regenerate=can_regen_sig
                                            on_edit=on_edit
                                            on_regenerate=on_regenerate
                                            on_select_choice=on_select_choice
                                        />
                                    }
                                }
                            </For>
                        </Show>
                    </Show>
                </div>
            </ScrollArea>

            <Show when=move || !pinned_to_bottom.get() && has_messages.get()>
                <div class="pointer-events-none absolute inset-x-0 bottom-4 z-10 flex justify-center px-4">
                    <Show
                        when=move || new_below.get()
                        fallback=move || view! {
                            <button
                                type="button"
                                class="pointer-events-auto inline-flex h-10 w-10 items-center justify-center rounded-full border border-border \
                                       bg-card/95 text-foreground shadow-lg backdrop-blur-md transition-all hover:bg-accent hover:scale-105 \
                                       focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring animate-fade-in"
                                aria-label="Scroll to latest message"
                                on:click=scroll_to_bottom
                            >
                                <svg xmlns="http://www.w3.org/2000/svg" width="17" height="17" viewBox="0 0 24 24"
                                     fill="none" stroke="currentColor" stroke-width="2.2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
                                    <path d="M12 5v14"/>
                                    <path d="m19 12-7 7-7-7"/>
                                </svg>
                            </button>
                        }
                    >
                        <button
                            type="button"
                            class="pointer-events-auto inline-flex h-10 items-center gap-1.5 rounded-full border border-primary/30 \
                                   bg-primary pl-4 pr-3.5 text-xs font-semibold text-primary-foreground shadow-lg \
                                   transition-all hover:bg-primary/90 hover:scale-[1.02] animate-scale-in \
                                   focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring"
                            aria-label="Scroll to new messages"
                            on:click=scroll_to_bottom
                        >
                            "New messages"
                            <svg xmlns="http://www.w3.org/2000/svg" width="14" height="14" viewBox="0 0 24 24"
                                 fill="none" stroke="currentColor" stroke-width="2.4" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
                                <path d="M12 5v14"/>
                                <path d="m19 12-7 7-7-7"/>
                            </svg>
                        </button>
                    </Show>
                </div>
            </Show>
        </div>
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::Utc;

    fn message(role: MessageRole, content: &str) -> Message {
        Message {
            id: Uuid::new_v4(),
            session_id: Uuid::new_v4(),
            role,
            content: content.to_string(),
            attachments: Vec::new(),
            prop_calls: Vec::new(),
            model_used: None,
            provider_id: None,
            created_at: Utc::now(),
        }
    }

    fn metrics(top: f64, scroll_height: f64, client_height: f64) -> ScrollMetrics {
        ScrollMetrics {
            top,
            scroll_height,
            client_height,
        }
    }

    #[test]
    fn small_scroll_up_unpins_and_is_not_yanked_back() {
        let prev = metrics(1000.0, 1600.0, 600.0);
        // User scrolls up just 35px (well within old 100px magnet).
        let curr = metrics(965.0, 1600.0, 600.0);
        assert!(!next_pinned_state(true, prev, curr));
        // Even if another scroll event arrives at 965px, it stays detached.
        assert!(!next_pinned_state(false, curr, curr));
    }

    #[test]
    fn content_shrink_keeps_pinned_viewer_pinned() {
        // e.g. ThinkingBlock auto-collapses, shrinking scroll_height from 1600 to 1300.
        let prev = metrics(1000.0, 1600.0, 600.0);
        let curr = metrics(700.0, 1300.0, 600.0);
        assert!(next_pinned_state(true, prev, curr));
    }

    #[test]
    fn rapid_streaming_growth_does_not_unpin_pinned_viewer() {
        // Content jumps by 240px in a single burst before RAF scrolls down.
        let prev = metrics(1000.0, 1600.0, 600.0);
        let curr = metrics(1000.0, 1840.0, 600.0);
        assert!(next_pinned_state(true, prev, curr));
    }

    #[test]
    fn scrolling_back_to_bottom_repins() {
        let prev = metrics(850.0, 1600.0, 600.0);
        let curr = metrics(992.0, 1600.0, 600.0);
        assert!(next_pinned_state(false, prev, curr));
    }

    #[test]
    fn same_length_content_changes_the_render_key() {
        let original = message(MessageRole::User, "one");
        let mut edited = original.clone();
        edited.content = "two".to_string();
        assert_ne!(message_key(&original), message_key(&edited));
    }

    #[test]
    fn only_latest_user_driven_response_can_regenerate() {
        let greeting = message(MessageRole::Assistant, "hello");
        let user = message(MessageRole::User, "question");
        let answer = message(MessageRole::Assistant, "answer");
        assert_eq!(
            regeneratable_message(&[greeting, user, answer.clone()]),
            Some(answer.id)
        );
        assert_eq!(
            regeneratable_message(&[message(MessageRole::Assistant, "greeting")]),
            None
        );
        assert_eq!(
            regeneratable_message(&[message(MessageRole::User, "pending")]),
            None
        );
        assert_eq!(
            regeneratable_message(&[
                message(MessageRole::User, "question"),
                message(MessageRole::Assistant, "first"),
                message(MessageRole::Assistant, "second")
            ]),
            None
        );
    }
}
