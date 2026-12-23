use crate::components::sidebar::chat_list::ChatList;
use crate::components::sidebar::nav::Nav;
use crate::components::ui::toast::use_toast;
use crate::models::chat::ChatSummary;
use crate::server::chat::{delete_chat_session, list_chat_sessions};
use crate::services::generation_tracker::use_generation_tracker;
use leptos::callback::Callable;
use leptos::prelude::*;
use leptos::wasm_bindgen::JsCast;
use leptos_router::components::A;
use uuid::Uuid;

/// Conversations per request, and the step size of "load more".
const PAGE_SIZE: u32 = 30;

/// How long typing has to settle before a search reaches the server.
const SEARCH_DEBOUNCE_MS: u64 = 250;

#[component]
pub fn Sidebar(
    #[prop(optional)] on_navigate: Option<Callback<()>>,
    #[prop(optional)] current_session_id: Signal<Option<Uuid>>,
    /// When set (mobile drawer), a close button is shown in the header. Desktop
    /// leaves it unset, so no close affordance is rendered there.
    #[prop(optional)]
    on_close: Option<Callback<()>>,
) -> impl IntoView {
    let toast = use_toast();
    let generation = use_generation_tracker();
    let navigate = leptos_router::hooks::use_navigate();

    // The pages loaded so far, newest first.
    let chats = RwSignal::new(Vec::<ChatSummary>::new());
    let load_error = RwSignal::new(None::<String>);
    let loading = RwSignal::new(false);
    let has_more = RwSignal::new(false);
    let request_id = StoredValue::new(0u32);
    let next_offset = StoredValue::new(0u32);

    let query = RwSignal::new(String::new());
    let applied_query = RwSignal::new(String::new());
    let refetch = RwSignal::new(0u32);

    let fetch = move |offset: u32, limit: u32, replace: bool| {
        let Some(prev_id) = request_id.try_get_value() else {
            return;
        };
        let id = prev_id + 1;
        let _ = request_id.try_set_value(id);
        let _ = loading.try_set(true);

        let search = applied_query.try_get_untracked().unwrap_or_default();
        let search = (!search.is_empty()).then_some(search);

        leptos::task::spawn_local(async move {
            let result = list_chat_sessions(None, search, limit, offset).await;
            if request_id.try_get_value() != Some(id) {
                return;
            }
            let _ = loading.try_set(false);
            match result {
                Ok(page) => {
                    let _ = load_error.try_set(None);
                    let _ = has_more.try_set(page.len() as u32 == limit);
                    if replace {
                        let _ = next_offset.try_set_value(page.len() as u32);
                        let _ = chats.try_set(page);
                    } else {
                        let _ = next_offset.try_update_value(|o| *o += page.len() as u32);
                        let _ = chats.try_update(|list| {
                            for chat in page {
                                if !list.iter().any(|c| c.session_id == chat.session_id) {
                                    list.push(chat);
                                }
                            }
                        });
                    }
                }
                Err(e) => {
                    let _ = load_error.try_set(Some(e.to_string()));
                }
            }
        });
    };

    let reload = move || {
        let loaded = chats.get_untracked().len() as u32;
        fetch(0, loaded.max(PAGE_SIZE), true);
    };

    Effect::new(move |_| {
        let _ = current_session_id.get();
        let _ = applied_query.get();
        let _ = refetch.get();
        let _ = generation.finished.get();
        reload();
    });

    let load_more = Callback::new(move |_| {
        if loading.get_untracked() || !has_more.get_untracked() {
            return;
        }
        fetch(next_offset.get_value(), PAGE_SIZE, false);
    });

    let debounce = StoredValue::new_local(None::<leptos::leptos_dom::helpers::TimeoutHandle>);
    on_cleanup(move || {
        if let Some(handle) = debounce.get_value() {
            handle.clear();
        }
    });

    let on_search_input = move |ev: leptos::ev::Event| {
        let input = ev
            .target()
            .unwrap()
            .unchecked_into::<leptos::web_sys::HtmlInputElement>();
        query.set(input.value());

        if let Some(handle) = debounce.get_value() {
            handle.clear();
        }
        debounce.set_value(
            leptos::leptos_dom::helpers::set_timeout_with_handle(
                move || {
                    if let Some(val) = query.try_get_untracked() {
                        let _ = applied_query.try_set(val.trim().to_string());
                    }
                },
                std::time::Duration::from_millis(SEARCH_DEBOUNCE_MS),
            )
            .ok(),
        );
    };

    let clear_search = move |_| {
        if let Some(handle) = debounce.get_value() {
            handle.clear();
        }
        query.set(String::new());
        applied_query.set(String::new());
    };

    let show_search =
        Signal::derive(move || !chats.get().is_empty() || !query.get().trim().is_empty());

    let empty_text = Signal::derive(move || {
        if loading.get() && chats.get().is_empty() {
            "Loading conversations…".to_string()
        } else if load_error.get().is_some() && chats.get().is_empty() {
            "Conversations are unavailable right now.".to_string()
        } else if query.get().trim().is_empty() {
            "No conversations yet. Pick a character to start a story.".to_string()
        } else {
            "No conversations match your search.".to_string()
        }
    });

    let notify = on_navigate.unwrap_or_else(|| Callback::new(|_| {}));

    let on_new_chat = move |_| {
        notify.run(());
    };

    let on_renamed = Callback::new(move |_| refetch.update(|value| *value += 1));

    let deleting_id = RwSignal::new(None::<Uuid>);
    let on_delete = Callback::new(move |session_id: Uuid| {
        if deleting_id.try_get_untracked().flatten().is_some() {
            return;
        }
        let _ = deleting_id.try_set(Some(session_id));
        let toast = toast.clone();
        let navigate = navigate.clone();
        leptos::task::spawn_local(async move {
            let result = delete_chat_session(session_id).await;
            let _ = deleting_id.try_set(None);
            match result {
                Ok(()) => {
                    toast.success("Conversation deleted");
                    if current_session_id.try_get_untracked().flatten() == Some(session_id) {
                        notify.try_run(());
                        navigate("/characters", Default::default());
                    }
                    let _ = refetch.try_update(|v| *v += 1);
                }
                Err(e) => toast.error(format!("Delete failed: {e}")),
            }
        });
    });

    view! {
        <div class="flex h-full flex-col border-r border-border/60 bg-sidebar">
            <div class="flex h-14 shrink-0 items-center gap-2 border-b border-border/50 pl-4 pr-2.5">
                <A
                    href="/"
                    attr:class="flex min-w-0 flex-1 items-center gap-2.5 rounded-xl py-1 no-underline focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring"
                    on:click=move |_| notify.run(())
                >
                    <img src="/logo.png" alt="" class="h-7 w-7 shrink-0 rounded-lg object-cover shadow-xs ring-1 ring-border/50" />
                    <span class="text-base font-bold tracking-tight text-foreground">"NanoRP"</span>
                </A>
                <A
                    href="/characters"
                    attr:class="inline-flex h-8.5 shrink-0 items-center gap-1.5 rounded-full bg-primary px-3 text-xs font-semibold \
                           text-primary-foreground shadow-xs no-underline transition-all hover:brightness-110 active:scale-95 \
                           focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring"
                    on:click=on_new_chat
                >
                    <svg xmlns="http://www.w3.org/2000/svg" width="13" height="13" viewBox="0 0 24 24"
                         fill="none" stroke="currentColor" stroke-width="2.4" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
                        <path d="M5 12h14M12 5v14"/>
                    </svg>
                    "New"
                </A>
                {on_close.map(|close| view! {
                    <button
                        type="button"
                        class="inline-flex h-9 w-9 shrink-0 items-center justify-center rounded-full text-muted-foreground transition-colors hover:bg-accent hover:text-foreground focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring"
                        aria-label="Close menu"
                        on:click=move |_| close.run(())
                    >
                        <svg xmlns="http://www.w3.org/2000/svg" width="18" height="18" viewBox="0 0 24 24"
                             fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round"
                             stroke-linejoin="round" aria-hidden="true">
                            <path d="M18 6 6 18"/>
                            <path d="m6 6 12 12"/>
                        </svg>
                    </button>
                })}
            </div>

            <Show when=move || show_search.get()>
                <div class="px-3 pb-1.5 pt-3">
                    <div class="relative">
                        <svg xmlns="http://www.w3.org/2000/svg" width="13" height="13" viewBox="0 0 24 24"
                             fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"
                             aria-hidden="true"
                             class="pointer-events-none absolute left-3 top-1/2 -translate-y-1/2 text-muted-foreground/80">
                            <circle cx="11" cy="11" r="8"/>
                            <path d="m21 21-4.3-4.3"/>
                        </svg>
                        <input
                            type="text"
                            class="h-9 w-full rounded-full border border-border/70 bg-background/75 pl-8.5 pr-8 text-xs \
                                   shadow-xs transition-all placeholder:text-muted-foreground/75 \
                                   focus-visible:outline-none focus-visible:border-ring focus-visible:bg-background focus-visible:ring-2 focus-visible:ring-ring/20"
                            placeholder="Search chats…"
                            aria-label="Search conversations"
                            prop:value=move || query.get()
                            on:input=on_search_input
                        />
                        <Show when=move || !query.get().is_empty()>
                            <button
                                type="button"
                                class="absolute right-1.5 top-1/2 inline-flex h-6 w-6 -translate-y-1/2 items-center justify-center rounded-full text-muted-foreground transition-colors hover:bg-accent hover:text-foreground"
                                aria-label="Clear search"
                                on:click=clear_search
                            >
                                <svg xmlns="http://www.w3.org/2000/svg" width="12" height="12" viewBox="0 0 24 24"
                                     fill="none" stroke="currentColor" stroke-width="2.2" stroke-linecap="round"
                                     stroke-linejoin="round" aria-hidden="true">
                                    <path d="M18 6 6 18"/>
                                    <path d="m6 6 12 12"/>
                                </svg>
                            </button>
                        </Show>
                    </div>
                </div>
            </Show>

            <Show when=move || !chats.get().is_empty()>
                <div class="px-4 pb-1 pt-2">
                    <span class="text-[10px] font-semibold uppercase tracking-wider text-muted-foreground/75">
                        {move || if applied_query.get().is_empty() { "Recent chats" } else { "Search results" }}
                    </span>
                </div>
            </Show>

            <div class="flex min-h-0 flex-1 flex-col overflow-hidden">
                <Show when=move || load_error.get().is_some()>
                    <div role="alert" class="mx-3 mt-1 shrink-0 rounded-xl border border-destructive/30 bg-destructive/8 p-3 text-sm">
                        <p class="text-xs font-semibold text-destructive">"Couldn't load conversations"</p>
                        <p class="mt-0.5 break-words text-xs text-muted-foreground">
                            {move || load_error.get().unwrap_or_default()}
                        </p>
                        <button
                            type="button"
                            class="mt-2 inline-flex min-h-8 items-center rounded-lg border border-input bg-background px-3 text-xs font-medium shadow-xs transition-colors hover:bg-accent disabled:opacity-60"
                            disabled=move || loading.get()
                            on:click=move |_| refetch.update(|v| *v += 1)
                        >
                            {move || if loading.get() { "Retrying…" } else { "Try again" }}
                        </button>
                    </div>
                </Show>
                <ChatList
                    current_session_id=current_session_id
                    on_select=notify
                    on_delete=on_delete
                    deleting_id=deleting_id
                    on_renamed=on_renamed
                    chats=chats
                    empty_text=empty_text
                    has_more=has_more
                    loading=loading
                    on_load_more=load_more
                />
            </div>

            <div class="shrink-0 border-t border-border/80 p-2.5">
                <Nav on_navigate=notify />
            </div>
        </div>
    }
}
