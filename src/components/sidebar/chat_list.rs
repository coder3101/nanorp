use crate::components::ui::classes::{BTN_OUTLINE, BTN_PRIMARY, INPUT};
use crate::components::ui::confirm::use_confirm;
use crate::components::ui::dropdown_menu::{
    DropdownAlign, DropdownMenu, DropdownMenuContent, DropdownMenuItem, DropdownMenuSeparator,
    DropdownMenuTrigger,
};
use crate::components::ui::modal::Modal;
use crate::components::ui::scroll_area::ScrollArea;
use crate::components::ui::toast::use_toast;
use crate::models::chat::{ChatExportFile, ChatExportFormat, ChatSummary, MAX_CHAT_TITLE_CHARS};
use crate::server::chat::{export_chat_session, rename_chat_session};
use crate::services::generation_tracker::use_generation_tracker;
use leptos::callback::Callable;
use leptos::html;
use leptos::prelude::*;
use leptos_router::components::A;
use uuid::Uuid;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum PendingRowAction {
    Rename,
    Json,
    Markdown,
}

#[cfg(feature = "hydrate")]
fn download_export(file: ChatExportFile) -> Result<(), String> {
    use leptos::wasm_bindgen::{JsCast, JsValue};

    let parts = js_sys::Array::new();
    parts.push(&JsValue::from_str(&file.content));
    let blob = web_sys::Blob::new_with_str_sequence(&parts)
        .map_err(|_| "Could not create the download".to_string())?;
    let url = web_sys::Url::create_object_url_with_blob(&blob)
        .map_err(|_| "Could not create the download URL".to_string())?;
    let result = (|| -> Result<(), String> {
        let document = leptos::prelude::document();
        let anchor = document
            .create_element("a")
            .map_err(|_| "Could not start the download".to_string())?;
        anchor
            .set_attribute("href", &url)
            .map_err(|_| "Could not start the download".to_string())?;
        anchor
            .set_attribute("download", &file.filename)
            .map_err(|_| "Could not start the download".to_string())?;
        anchor
            .set_attribute("aria-hidden", "true")
            .map_err(|_| "Could not start the download".to_string())?;
        let body = document
            .body()
            .ok_or_else(|| "The page is not ready for downloads".to_string())?;
        body.append_child(&anchor)
            .map_err(|_| "Could not start the download".to_string())?;
        anchor.unchecked_ref::<web_sys::HtmlElement>().click();
        anchor.remove();
        Ok(())
    })();
    let _ = web_sys::Url::revoke_object_url(&url);
    result
}

#[cfg(not(feature = "hydrate"))]
fn download_export(_file: ChatExportFile) -> Result<(), String> {
    Err("Downloads are available in the browser".to_string())
}

fn format_relative_time(dt: &chrono::DateTime<chrono::Utc>) -> String {
    format_elapsed(chrono::Utc::now() - *dt)
}

fn format_elapsed(duration: chrono::TimeDelta) -> String {
    if duration.num_minutes() < 1 {
        return "now".to_string();
    }
    if duration.num_minutes() < 60 {
        return format!("{}m", duration.num_minutes());
    }
    if duration.num_hours() < 24 {
        return format!("{}h", duration.num_hours());
    }
    if duration.num_days() < 7 {
        return format!("{}d", duration.num_days());
    }
    if duration.num_weeks() < 4 {
        return format!("{}w", duration.num_weeks());
    }
    if duration.num_days() < 365 {
        return format!("{}mo", (duration.num_days() / 30).max(1));
    }
    format!("{}y", (duration.num_days() / 365).max(1))
}

#[component]
pub fn ChatList(
    #[prop(optional)] current_session_id: Signal<Option<Uuid>>,
    /// Called when a chat is selected (e.g. to close the mobile sidebar).
    #[prop(optional)]
    on_select: Option<Callback<()>>,
    /// Called with the session id when the user confirms deletion.
    #[prop(optional)]
    on_delete: Option<Callback<Uuid>>,
    /// The conversation currently being deleted by the parent, if any.
    #[prop(optional, into)]
    deleting_id: Signal<Option<Uuid>>,
    /// Refreshes the parent list after a successful rename.
    #[prop(optional)]
    on_renamed: Option<Callback<()>>,
    #[prop(into)] chats: Signal<Vec<ChatSummary>>,
    /// Message shown when the list is empty.
    #[prop(optional, into)]
    empty_text: MaybeProp<String>,
    /// Whether another page exists, which shows the footer affordance.
    #[prop(optional, into)]
    has_more: Signal<bool>,
    /// True while a page is in flight, so scrolling can't pile up requests.
    #[prop(optional, into)]
    loading: Signal<bool>,
    /// Asks the parent for the next page.
    #[prop(optional)]
    on_load_more: Option<Callback<()>>,
) -> impl IntoView {
    let scroll_ref = NodeRef::<html::Div>::new();

    let on_scroll = Callback::new(move |_: ()| {
        let Some(cb) = on_load_more else { return };
        if !has_more.get_untracked() || loading.get_untracked() {
            return;
        }
        if let Some(el) = scroll_ref.get_untracked() {
            let remaining = el.scroll_height() - el.scroll_top() - el.client_height();
            if remaining < 240 {
                cb.run(());
            }
        }
    });

    view! {
        <ScrollArea class="flex-1 h-full" node_ref=scroll_ref on_scroll=on_scroll>
            <Show
                when=move || !chats.get().is_empty()
                fallback=move || view! {
                    <div class="px-5 py-10 text-center">
                        <p class="text-xs leading-relaxed text-muted-foreground">
                            {move || empty_text.get().unwrap_or_else(|| {
                                "No conversations yet. Pick a character to start a story.".to_string()
                            })}
                        </p>
                    </div>
                }
            >
                <div class="space-y-0.5 p-2">
                    <For
                        each=move || chats.get()
                        key=|chat| (chat.session_id, chat.updated_at)
                        let:chat
                    >
                        <ChatRow
                            chat=chat
                            current_session_id=current_session_id
                            on_select=on_select
                            on_delete=on_delete
                            deleting_id=deleting_id
                            on_renamed=on_renamed
                        />
                    </For>

                    <Show when=move || has_more.get() || loading.get()>
                        <div class="py-2 text-center">
                            <Show
                                when=move || !loading.get()
                                fallback=|| view! {
                                    <span class="inline-flex min-h-9 items-center gap-2 text-xs text-muted-foreground">
                                        <span class="h-3 w-3 animate-spin rounded-full border-2 border-muted-foreground/30 border-t-muted-foreground" aria-hidden="true"></span>
                                        "Loading…"
                                    </span>
                                }
                            >
                                <button
                                    type="button"
                                    class="inline-flex min-h-9 items-center rounded-xl border border-input bg-background px-4 text-xs font-medium text-muted-foreground shadow-xs transition-colors hover:bg-accent hover:text-foreground focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring"
                                    on:click=move |_| {
                                        if let Some(cb) = on_load_more {
                                            cb.run(());
                                        }
                                    }
                                >
                                    "Load more"
                                </button>
                            </Show>
                        </div>
                    </Show>
                </div>
            </Show>
        </ScrollArea>
    }
}

#[component]
fn ChatRow(
    chat: ChatSummary,
    current_session_id: Signal<Option<Uuid>>,
    on_select: Option<Callback<()>>,
    on_delete: Option<Callback<Uuid>>,
    deleting_id: Signal<Option<Uuid>>,
    on_renamed: Option<Callback<()>>,
) -> impl IntoView {
    let session_id = chat.session_id;
    let is_active = Signal::derive(move || current_session_id.get() == Some(session_id));
    let tracker = use_generation_tracker();
    let is_generating = Signal::derive(move || {
        tracker
            .active
            .with(|active| active.contains_key(&session_id))
    });
    let time_str = StoredValue::new(format_relative_time(&chat.updated_at));
    let full_time = StoredValue::new(chat.updated_at.format("%b %d, %Y at %H:%M UTC").to_string());
    let machine_time = StoredValue::new(chat.updated_at.to_rfc3339());
    let initial = StoredValue::new(crate::components::avatar::initial(&chat.character_name));
    let gradient = StoredValue::new(crate::components::avatar::gradient(&chat.character_name));
    let is_deleting = Signal::derive(move || deleting_id.get() == Some(session_id));
    let avatar_url = StoredValue::new(
        chat.character_avatar_path
            .clone()
            .map(|rel| format!("/{rel}")),
    );
    let title = RwSignal::new(
        chat.title
            .clone()
            .filter(|t| !t.trim().is_empty())
            .unwrap_or_else(|| chat.character_name.clone()),
    );
    let last_message = StoredValue::new(
        chat.last_message
            .clone()
            .filter(|message| !message.trim().is_empty())
            .unwrap_or_else(|| "No messages yet".to_string()),
    );

    let on_click = move |_| {
        if let Some(cb) = on_select {
            cb.run(());
        }
    };

    let toast = use_toast();
    let confirm = use_confirm();
    let rename_open = RwSignal::new(false);
    let rename_value = RwSignal::new(title.get_untracked());
    let pending = RwSignal::new(None::<PendingRowAction>);
    let action_error = RwSignal::new(None::<String>);

    let close_rename = Callback::new(move |_| {
        if pending.get_untracked().is_some() {
            return;
        }
        rename_open.set(false);
        action_error.set(None);
    });

    let toast_for_rename = toast.clone();
    let save_rename = Callback::new(move |_: ()| {
        if pending.get_untracked().is_some() {
            return;
        }
        let requested = rename_value.get_untracked().trim().to_string();
        if requested.is_empty() {
            action_error.set(Some("Enter a conversation title.".to_string()));
            return;
        }
        if requested.chars().count() > MAX_CHAT_TITLE_CHARS {
            action_error.set(Some(format!(
                "Titles cannot exceed {MAX_CHAT_TITLE_CHARS} characters."
            )));
            return;
        }
        if requested == title.get_untracked() {
            close_rename.run(());
            return;
        }

        action_error.set(None);
        pending.set(Some(PendingRowAction::Rename));
        let toast = toast_for_rename.clone();
        leptos::task::spawn_local(async move {
            let result = rename_chat_session(session_id, requested).await;
            let _ = pending.try_set(None);
            match result {
                Ok(session) => {
                    if let Some(prev) = title.try_get_untracked() {
                        let _ = title.try_set(
                            session
                                .title
                                .filter(|value| !value.trim().is_empty())
                                .unwrap_or(prev),
                        );
                    }
                    let _ = rename_open.try_set(false);
                    if let Some(callback) = on_renamed {
                        callback.try_run(());
                    }
                    toast.success("Conversation renamed");
                }
                Err(error) => {
                    let _ = action_error.try_set(Some(error.to_string()));
                }
            }
        });
    });

    let toast_for_export = toast.clone();
    let start_export = Callback::new(move |format: ChatExportFormat| {
        if pending.get_untracked().is_some() {
            return;
        }
        let action = match format {
            ChatExportFormat::Json => PendingRowAction::Json,
            ChatExportFormat::Markdown => PendingRowAction::Markdown,
        };
        pending.set(Some(action));
        let toast = toast_for_export.clone();
        leptos::task::spawn_local(async move {
            let result = export_chat_session(session_id, format).await;
            let _ = pending.try_set(None);
            match result {
                Ok(file) => match download_export(file) {
                    Ok(()) => toast.success("Conversation exported"),
                    Err(error) => toast.error(format!("Export failed: {error}")),
                },
                Err(error) => toast.error(format!("Export failed: {error}")),
            }
        });
    });

    let request_delete = Callback::new(move |_: ()| {
        if is_deleting.get_untracked() {
            return;
        }
        let current_title = title.get_untracked();
        confirm.destructive(
            "Delete conversation?",
            format!("This permanently deletes \"{current_title}\" and all its messages. This cannot be undone."),
            "Delete",
            move || {
                if let Some(cb) = on_delete {
                    cb.try_run(session_id);
                }
            },
        );
    });

    view! {
        <div class="group/row relative">
            <A
                href=format!("/chat/{}", session_id)
                attr:class=move || {
                    let base = "relative flex min-h-[58px] items-center gap-3 rounded-2xl py-2 pl-2.5 pr-9 text-left text-sm transition-all cursor-pointer no-underline";
                    if is_active.get() {
                        format!("{} bg-primary/[0.09] text-foreground ring-1 ring-primary/20 shadow-xs", base)
                    } else {
                        format!("{} hover:bg-accent/60 text-foreground/90", base)
                    }
                }
                attr:aria-current=move || is_active.get().then_some("page")
                on:click=on_click
            >
                {match avatar_url.get_value() {
                    Some(url) => view! {
                        <img src=url alt="" class="h-9 w-9 shrink-0 rounded-full object-cover ring-1 ring-border/60" />
                    }.into_any(),
                    None => view! {
                        <div class=format!(
                            "flex h-9 w-9 shrink-0 items-center justify-center rounded-full bg-gradient-to-br {} text-xs font-semibold text-white shadow-xs",
                            gradient.get_value()
                        )>
                            {initial.get_value()}
                        </div>
                    }.into_any(),
                }}
                <div class="min-w-0 flex-1">
                    <div class="flex items-center justify-between gap-2">
                        <p class="truncate text-[13px] font-semibold leading-5">{move || title.get()}</p>
                        <time
                            datetime=machine_time.get_value()
                            title=full_time.get_value()
                            class="shrink-0 text-[10px] tabular-nums text-muted-foreground/80"
                        >
                            {time_str.get_value()}
                        </time>
                    </div>
                    <Show
                        when=move || is_generating.get()
                        fallback=move || view! {
                            <p class="mt-0.5 truncate text-xs leading-4 text-muted-foreground">
                                {last_message.get_value()}
                            </p>
                        }
                    >
                        <p class="mt-0.5 flex items-center gap-1.5 text-xs font-medium leading-4 text-primary" role="status">
                            <span class="h-2.5 w-2.5 shrink-0 animate-spin rounded-full border-2 border-primary/30 border-t-primary" aria-hidden="true"></span>
                            "Writing…"
                        </p>
                    </Show>
                </div>
            </A>

            <div class="absolute right-1.5 top-1/2 -translate-y-1/2">
                <DropdownMenu>
                    <DropdownMenuTrigger
                        class="flex h-7 w-7 items-center justify-center rounded-full text-muted-foreground opacity-0 transition-all \
                               hover:bg-background/90 hover:text-foreground hover:shadow-xs focus-visible:opacity-100 group-hover/row:opacity-100 \
                               group-focus-within/row:opacity-100 pointer-coarse:opacity-100"
                    >
                        <span class="sr-only">
                            {move || format!("Conversation actions for {}", title.get())}
                        </span>
                        <svg xmlns="http://www.w3.org/2000/svg" width="16" height="16" viewBox="0 0 24 24"
                             fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round"
                             stroke-linejoin="round" aria-hidden="true">
                            <circle cx="12" cy="12" r="1"/>
                            <circle cx="19" cy="12" r="1"/>
                            <circle cx="5" cy="12" r="1"/>
                        </svg>
                    </DropdownMenuTrigger>
                    <DropdownMenuContent align=DropdownAlign::End>
                        <DropdownMenuItem
                            disabled=Signal::derive(move || pending.get().is_some())
                            on_select=Callback::new(move |_| {
                                rename_value.set(title.get_untracked());
                                action_error.set(None);
                                rename_open.set(true);
                            })
                        >
                            <span class="flex items-center gap-2">
                                <svg xmlns="http://www.w3.org/2000/svg" width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M11 4H4a2 2 0 0 0-2 2v14a2 2 0 0 0 2 2h14a2 2 0 0 0 2-2v-7"/><path d="M18.5 2.5a2.12 2.12 0 0 1 3 3L12 15l-4 1 1-4Z"/></svg>
                                "Rename"
                            </span>
                        </DropdownMenuItem>
                        <DropdownMenuItem
                            disabled=Signal::derive(move || pending.get().is_some())
                            on_select=Callback::new(move |_| start_export.run(ChatExportFormat::Markdown))
                        >
                            <span class="flex items-center gap-2">
                                <svg xmlns="http://www.w3.org/2000/svg" width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M12 15V3"/><path d="m7 10 5 5 5-5"/><path d="M21 15v4a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2v-4"/></svg>
                                {move || if pending.get() == Some(PendingRowAction::Markdown) { "Exporting Markdown…" } else { "Export Markdown" }}
                            </span>
                        </DropdownMenuItem>
                        <DropdownMenuItem
                            disabled=Signal::derive(move || pending.get().is_some())
                            on_select=Callback::new(move |_| start_export.run(ChatExportFormat::Json))
                        >
                            <span class="flex items-center gap-2">
                                <svg xmlns="http://www.w3.org/2000/svg" width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M14 2H6a2 2 0 0 0-2 2v16a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2V8z"/><polyline points="14 2 14 8 20 8"/></svg>
                                {move || if pending.get() == Some(PendingRowAction::Json) { "Exporting JSON…" } else { "Export JSON" }}
                            </span>
                        </DropdownMenuItem>
                        <Show when=move || on_delete.is_some()>
                            <DropdownMenuSeparator />
                            <DropdownMenuItem
                                class="text-destructive focus:bg-destructive focus:text-destructive-foreground hover:bg-destructive hover:text-destructive-foreground"
                                disabled=Signal::derive(move || is_deleting.get() || pending.get().is_some())
                                on_select=request_delete
                            >
                                <span class="flex items-center gap-2">
                                    <svg xmlns="http://www.w3.org/2000/svg" width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M3 6h18"/><path d="M19 6v14c0 1-1 2-2 2H7c-1 0-2-1-2-2V6"/><path d="M8 6V4c0-1 1-2 2-2h4c1 0 2 1 2 2v2"/></svg>
                                    {move || if is_deleting.get() { "Deleting…" } else { "Delete" }}
                                </span>
                            </DropdownMenuItem>
                        </Show>
                    </DropdownMenuContent>
                </DropdownMenu>
            </div>

            <Modal
                open=rename_open
                label=Signal::derive(|| "Rename conversation".to_string())
                class="max-w-sm p-5 sm:p-6"
                compact=true
                on_close=close_rename
            >
                <div class="flex items-start justify-between gap-3">
                    <h2 class="text-base font-semibold tracking-tight">"Rename conversation"</h2>
                    <button
                        type="button"
                        class="-mr-1.5 -mt-1.5 inline-flex h-9 w-9 shrink-0 items-center justify-center rounded-xl text-muted-foreground transition-colors hover:bg-accent hover:text-foreground"
                        aria-label="Close"
                        on:click=move |_| close_rename.run(())
                    >
                        <svg xmlns="http://www.w3.org/2000/svg" width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M18 6 6 18"/><path d="m6 6 12 12"/></svg>
                    </button>
                </div>
                <form
                    class="mt-4"
                    on:submit=move |event| {
                        event.prevent_default();
                        save_rename.run(());
                    }
                >
                    <label for=format!("conversation-title-{session_id}") class="block text-xs font-medium text-muted-foreground">
                        "Conversation title"
                    </label>
                    <input
                        id=format!("conversation-title-{session_id}")
                        type="text"
                        required
                        autofocus
                        maxlength=MAX_CHAT_TITLE_CHARS
                        autocomplete="off"
                        class=format!("{} mt-1.5", INPUT)
                        prop:value=move || rename_value.get()
                        on:input=move |event| {
                            rename_value.set(event_target_value(&event));
                            action_error.set(None);
                        }
                        disabled=move || pending.get().is_some()
                    />
                    <p class="mt-1.5 text-xs text-muted-foreground">"Up to 100 characters."</p>
                    <Show when=move || action_error.get().is_some()>
                        <p role="alert" class="mt-3 break-words rounded-xl border border-destructive/30 bg-destructive/10 px-3 py-2 text-xs font-medium text-destructive">
                            {move || action_error.get().unwrap_or_default()}
                        </p>
                    </Show>
                    <div class="mt-5 flex flex-col-reverse gap-2 sm:flex-row sm:justify-end">
                        <button
                            type="button"
                            class=format!("{} min-h-10 w-full sm:w-auto", BTN_OUTLINE)
                            disabled=move || pending.get().is_some()
                            on:click=move |_| close_rename.run(())
                        >
                            "Cancel"
                        </button>
                        <button
                            type="submit"
                            class=format!("{} min-h-10 w-full sm:w-auto", BTN_PRIMARY)
                            disabled=move || pending.get().is_some()
                        >
                            {move || if pending.get() == Some(PendingRowAction::Rename) {
                                "Saving…"
                            } else {
                                "Save"
                            }}
                        </button>
                    </div>
                </form>
            </Modal>
        </div>
    }
}

#[cfg(test)]
mod tests {
    use super::format_elapsed;
    use chrono::TimeDelta;

    #[test]
    fn relative_time_handles_future_and_month_boundaries() {
        assert_eq!(format_elapsed(TimeDelta::seconds(-5)), "now");
        assert_eq!(format_elapsed(TimeDelta::days(27)), "3w");
        assert_eq!(format_elapsed(TimeDelta::days(29)), "1mo");
        assert_eq!(format_elapsed(TimeDelta::days(365)), "1y");
    }

    #[test]
    fn relative_time_uses_compact_short_units() {
        assert_eq!(format_elapsed(TimeDelta::minutes(4)), "4m");
        assert_eq!(format_elapsed(TimeDelta::hours(8)), "8h");
        assert_eq!(format_elapsed(TimeDelta::days(6)), "6d");
    }
}
