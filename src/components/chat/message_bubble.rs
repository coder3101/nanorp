use crate::components::avatar::{gradient as avatar_gradient, initial};
use crate::components::chat::prop_card::PropCard;
use crate::components::ui::confirm::use_confirm;
use crate::models::message::{Attachment, EditPayload, ImageUpload, Message, MessageRole};
use crate::models::prop::{PropCall, PropTemplate};
use leptos::callback::Callable;
use leptos::prelude::*;
use leptos::wasm_bindgen::JsCast;
use uuid::Uuid;

/// A newly-picked image (during message edit) held in memory before saving.
#[derive(Clone, PartialEq)]
struct PendingImg {
    id: Uuid,
    data: String,
    content_type: String,
    original_name: Option<String>,
    file_size: u64,
}

#[cfg(feature = "hydrate")]
fn read_image_file(
    file: leptos::web_sys::File,
    pending: RwSignal<Vec<PendingImg>>,
    kept: Vec<Attachment>,
    toast: &crate::components::ui::toast::UseToast,
) {
    use crate::models::message::{MAX_IMAGES_PER_MESSAGE, MAX_IMAGE_BYTES, MAX_TOTAL_IMAGE_BYTES};
    use leptos::wasm_bindgen::closure::Closure;

    let content_type = file.type_();
    if !matches!(
        content_type.as_str(),
        "image/png" | "image/jpeg" | "image/jpg" | "image/webp" | "image/gif"
    ) {
        toast.warning(format!(
            "\"{}\" isn't supported here — choose PNG, JPEG, WebP, or GIF",
            file.name()
        ));
        return;
    }
    if file.size() as u64 > MAX_IMAGE_BYTES as u64 {
        toast.warning(format!("\"{}\" is too large (max 10 MB)", file.name()));
        return;
    }
    let pending_bytes = pending
        .get_untracked()
        .iter()
        .map(|image| image.file_size)
        .sum::<u64>();
    let kept_bytes = kept.iter().map(|image| image.file_size).sum::<u64>();
    let total_bytes = kept_bytes
        .saturating_add(pending_bytes)
        .saturating_add(file.size() as u64);
    if kept.len() + pending.get_untracked().len() >= MAX_IMAGES_PER_MESSAGE
        || total_bytes > MAX_TOTAL_IMAGE_BYTES as u64
    {
        toast.warning(format!(
            "Attachments are limited to {MAX_IMAGES_PER_MESSAGE} images and {} MB in total",
            MAX_TOTAL_IMAGE_BYTES / (1024 * 1024)
        ));
        return;
    }
    let name = file.name();
    let size = file.size() as u64;
    let Ok(reader) = leptos::web_sys::FileReader::new() else {
        toast.error("Couldn't read image file");
        return;
    };
    let reader_clone = reader.clone();
    let onload = Closure::wrap(Box::new(move |_: leptos::web_sys::Event| {
        if let Ok(result) = reader_clone.result() {
            if let Some(data_url) = result.as_string() {
                let base64 = data_url.split(',').nth(1).unwrap_or("").to_string();
                let _ = pending.try_update(|v| {
                    let total = kept.iter().map(|image| image.file_size).sum::<u64>()
                        + v.iter().map(|image| image.file_size).sum::<u64>()
                        + size;
                    if kept.len() + v.len() < MAX_IMAGES_PER_MESSAGE
                        && total <= MAX_TOTAL_IMAGE_BYTES as u64
                    {
                        v.push(PendingImg {
                            id: Uuid::new_v4(),
                            data: base64,
                            content_type: content_type.clone(),
                            original_name: Some(name.clone()),
                            file_size: size,
                        });
                    }
                });
            }
        }
    }) as Box<dyn FnMut(_)>);
    reader.set_onload(Some(onload.as_ref().unchecked_ref()));
    onload.forget();
    let _ = reader.read_as_data_url(&file);
}

fn format_time(dt: &chrono::DateTime<chrono::Utc>) -> String {
    dt.with_timezone(&chrono::Local)
        .format("%-I:%M %p")
        .to_string()
}

fn short_model_name(model_id: &str) -> &str {
    model_id
        .rsplit('/')
        .next()
        .filter(|s| !s.is_empty())
        .unwrap_or(model_id)
}

/// Resolve an attachment's `file_path` to an `<img src>` URL. Supports both
/// persisted server paths (`attachments/...`) and optimistic in-memory `data:`
/// URLs used while a message is being uploaded.
fn attachment_src(file_path: &str) -> String {
    if file_path.starts_with("data:") || file_path.starts_with('/') {
        file_path.to_string()
    } else {
        format!("/{file_path}")
    }
}

/// The parsed pieces of an assistant message: an optional reasoning ("thinking")
/// segment and the visible answer.
#[derive(Clone, PartialEq)]
struct Parsed {
    reasoning: Option<String>,
    /// True while a `<think>` block is still open (reasoning is streaming and
    /// the answer hasn't started yet).
    reasoning_open: bool,
    answer: String,
}

/// Split reasoning models' `<think>...</think>` prefix from the answer. Handles
/// the in-progress case where the closing tag hasn't streamed in yet.
fn parse_thinking(text: &str) -> Parsed {
    let trimmed_start = text.trim_start();
    if let Some(rest) = trimmed_start.strip_prefix("<think>") {
        if let Some(end) = rest.find("</think>") {
            let reasoning = rest[..end].trim().to_string();
            let answer = rest[end + "</think>".len()..].trim_start().to_string();
            Parsed {
                reasoning: (!reasoning.is_empty()).then_some(reasoning),
                reasoning_open: false,
                answer,
            }
        } else {
            Parsed {
                reasoning: Some(rest.trim_start().to_string()),
                reasoning_open: true,
                answer: String::new(),
            }
        }
    } else {
        Parsed {
            reasoning: None,
            reasoning_open: false,
            answer: text.to_string(),
        }
    }
}

#[component]
pub fn MessageBubble(
    message: Message,
    #[prop(into)] character_name: Signal<String>,
    #[prop(into)] character_avatar: Signal<Option<String>>,
    #[prop(optional)] is_streaming: Signal<bool>,
    #[prop(optional)] streaming_content: Signal<String>,
    /// Live Prop cards emitted by the model while this assistant turn is streaming.
    #[prop(optional)]
    streaming_props: Signal<Vec<PropCall>>,
    /// True when this message is the latest message in the conversation (used to
    /// enable clickable story choices only on the current turn).
    #[prop(optional, into)]
    is_latest: Signal<bool>,
    /// Whether to render the model's reasoning block.
    #[prop(into)]
    render_thinking: Signal<bool>,
    /// Reactive flag controlling whether this user message can currently be edited.
    #[prop(into)]
    can_edit: Signal<bool>,
    /// Reactive count of later turns that edit-and-submit will remove.
    #[prop(into)]
    later_message_count: Signal<usize>,
    /// Reactive flag controlling whether this assistant message can be regenerated.
    #[prop(into)]
    can_regenerate: Signal<bool>,
    /// Called with the edit payload when a user message edit is saved.
    on_edit: Option<Callback<EditPayload>>,
    /// Called with the latest eligible assistant message id to regenerate it.
    on_regenerate: Option<Callback<Uuid>>,
    /// Called when the user clicks an interactive Choice Prop button.
    #[prop(default = None)]
    on_select_choice: Option<Callback<String>>,
) -> impl IntoView {
    let is_user = message.role == MessageRole::User;
    let content = message.content.clone();
    let attachments = message.attachments.clone();
    let persisted_props = StoredValue::new(message.prop_calls.clone());
    let model_used = message.model_used.clone();
    let time = StoredValue::new(format_time(&message.created_at));
    let msg_id = message.id;

    if is_user {
        let toast = crate::components::ui::toast::use_toast();
        let confirm = use_confirm();
        let editing = RwSignal::new(false);
        let draft = RwSignal::new(content.clone());
        let content_for_view = content.clone();
        let has_text = !content.trim().is_empty();
        let content_for_copy = Signal::derive({
            let c = content.clone();
            move || c.clone()
        });
        let original = StoredValue::new(content.clone());
        let original_attachments = StoredValue::new(attachments.clone());

        let kept = RwSignal::new(Vec::<Attachment>::new());
        let pending = RwSignal::new(Vec::<PendingImg>::new());
        let file_input = NodeRef::<leptos::html::Input>::new();
        let edit_textarea_ref = NodeRef::<leptos::html::Textarea>::new();

        let can_save_edit = Signal::derive(move || {
            !draft.get().trim().is_empty() || !kept.get().is_empty() || !pending.get().is_empty()
        });
        let edit_image_count = Signal::derive(move || kept.with(Vec::len) + pending.with(Vec::len));

        // Auto-focus and auto-size the inline edit textarea when edit mode opens.
        Effect::new(move |_| {
            if !editing.get() {
                return;
            }
            if let Some(ta) = edit_textarea_ref.get() {
                let el: &leptos::web_sys::HtmlElement = ta.as_ref();
                let _ = el.style().set_property("height", "auto");
                let h = ta.scroll_height().max(72);
                let _ = el.style().set_property("height", &format!("{h}px"));
                let _ = ta.focus();
                let len = ta.value().len() as u32;
                let _ = ta.set_selection_range(len, len);
            }
        });

        let start_edit = move || {
            if !can_edit.get_untracked() {
                return;
            }
            draft.set(original.get_value());
            kept.set(original_attachments.get_value());
            pending.set(Vec::new());
            editing.set(true);
        };

        let confirm_cancel = confirm.clone();
        let cancel_edit = move || {
            let kept_ids: Vec<Uuid> = kept.get_untracked().iter().map(|a| a.id).collect();
            let original_ids: Vec<Uuid> = original_attachments
                .get_value()
                .iter()
                .map(|a| a.id)
                .collect();
            let dirty = draft.get_untracked() != original.get_value()
                || kept_ids != original_ids
                || !pending.get_untracked().is_empty();
            if !dirty {
                editing.set(false);
            } else {
                confirm_cancel.discard(
                    "Your unsaved edits to this message will be lost.",
                    move || {
                        editing.set(false);
                    },
                );
            }
        };

        let commit_edit = move || {
            let text = draft.get_untracked();
            let keep_ids: Vec<Uuid> = kept.get_untracked().iter().map(|a| a.id).collect();
            let new_images: Vec<ImageUpload> = pending
                .get_untracked()
                .into_iter()
                .map(|p| ImageUpload {
                    data: p.data,
                    content_type: p.content_type,
                    original_name: p.original_name,
                })
                .collect();
            let has_content =
                !text.trim().is_empty() || !keep_ids.is_empty() || !new_images.is_empty();
            if has_content {
                if let Some(cb) = on_edit {
                    cb.run(EditPayload {
                        message_id: msg_id,
                        content: text,
                        keep_attachment_ids: keep_ids,
                        new_images,
                    });
                }
                editing.set(false);
            }
        };

        let confirm_submit = confirm.clone();
        let submit_edit = move || {
            if !can_save_edit.get_untracked() {
                return;
            }
            let later = later_message_count.get_untracked();
            if later > 0 {
                confirm_submit.destructive(
                    "Save edit and regenerate?",
                    format!(
                        "This permanently removes {later} later message{} and generates a fresh reply from here.",
                        if later == 1 { "" } else { "s" }
                    ),
                    "Save & regenerate",
                    commit_edit,
                );
            } else {
                commit_edit();
            }
        };

        let toast_for_paste = toast.clone();
        let handle_edit_paste = move |_ev: leptos::web_sys::ClipboardEvent| {
            #[cfg(feature = "hydrate")]
            {
                if let Some(data) = _ev.clipboard_data() {
                    let items = data.items();
                    let kept_images = kept.get_untracked();
                    for i in 0..items.length() {
                        if let Some(item) = items.get(i) {
                            if item.type_().starts_with("image/") {
                                _ev.prevent_default();
                                if let Ok(Some(blob)) = item.get_as_file() {
                                    read_image_file(
                                        blob,
                                        pending,
                                        kept_images.clone(),
                                        &toast_for_paste,
                                    );
                                }
                            }
                        }
                    }
                }
            }
            #[cfg(not(feature = "hydrate"))]
            let _ = &toast_for_paste;
        };

        view! {
            <div class="group flex animate-fade-in justify-end px-2.5 py-1.5 sm:px-4 sm:py-2">
                <div class=move || format!(
                    "flex min-w-0 flex-col items-end {}",
                    if editing.get() {
                        "w-full max-w-2xl"
                    } else {
                        "max-w-[88%] sm:max-w-[78%]"
                    }
                )>
                    <Show
                        when=move || editing.get()
                        fallback={
                            let content_for_view = content_for_view.clone();
                            move || view! {
                                <div class="rounded-[22px] rounded-br-md bg-primary px-4 py-2.5 text-primary-foreground shadow-sm">
                                    <ImageGrid attachments=attachments.clone() is_user=true has_text=has_text />
                                    {has_text.then(|| view! {
                                        <p class="whitespace-pre-wrap break-words text-[15px] leading-relaxed sm:text-sm">
                                            {content_for_view.clone()}
                                        </p>
                                    })}
                                </div>
                            }
                        }
                    >
                        // Elevated inline edit card matching the floating composer design.
                        <div class="w-full overflow-hidden rounded-[22px] border border-primary/45 bg-card/95 \
                                    shadow-[0_10px_34px_rgb(0,0,0,0.08)] dark:shadow-[0_10px_34px_rgb(0,0,0,0.34)] \
                                    ring-4 ring-primary/10 backdrop-blur-md animate-fade-in">
                            // Subtle header bar with rewind notice when editing earlier turns.
                            <div class="flex flex-wrap items-center justify-between gap-2 border-b border-border/60 bg-muted/30 px-3.5 py-2">
                                <div class="flex flex-wrap items-center gap-2">
                                    <span class="inline-flex items-center gap-1.5 text-xs font-semibold text-foreground">
                                        <svg xmlns="http://www.w3.org/2000/svg" width="12" height="12" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.2" stroke-linecap="round" stroke-linejoin="round" class="text-primary" aria-hidden="true"><path d="M17 3a2.85 2.83 0 1 1 4 4L7.5 20.5 2 22l1.5-5.5Z"/></svg>
                                        "Editing message"
                                    </span>
                                    <Show when=move || later_message_count.get() != 0>
                                        <span class="inline-flex items-center gap-1 rounded-full border border-amber-500/30 bg-amber-500/10 px-2 py-0.5 text-[10px] font-semibold text-amber-700 dark:text-amber-300">
                                            <svg xmlns="http://www.w3.org/2000/svg" width="10" height="10" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.4" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M3 12a9 9 0 1 0 9-9 9.75 9.75 0 0 0-6.74 2.74L3 8"/><path d="M3 3v5h5"/></svg>
                                            {move || {
                                                let n = later_message_count.get();
                                                format!("Rewinds {n} later turn{}", if n == 1 { "" } else { "s" })
                                            }}
                                        </span>
                                    </Show>
                                </div>
                                <span class="hidden rounded-md border border-border/70 bg-background/80 px-1.5 py-0.5 font-mono text-[10px] text-muted-foreground sm:inline">
                                    "Esc to cancel"
                                </span>
                            </div>

                            // Tucked-in attachment tray inside the edit card.
                            <Show when=move || edit_image_count.get() != 0>
                                <div class="flex gap-2 overflow-x-auto border-b border-border/50 bg-muted/20 px-3.5 py-2.5">
                                    <For each=move || kept.get() key=|a| a.id let:att>
                                        {
                                            let att_id = att.id;
                                            let src = attachment_src(&att.file_path);
                                            view! {
                                                <div class="relative shrink-0">
                                                    <img src=src alt="Message attachment" class="h-14 w-14 rounded-xl border border-border/80 object-cover shadow-xs" />
                                                    <button
                                                        type="button"
                                                        class="absolute -right-1.5 -top-1.5 flex h-5 w-5 items-center justify-center rounded-full bg-foreground text-[10px] font-bold text-background shadow-sm transition-transform hover:scale-110 hover:bg-destructive hover:text-destructive-foreground"
                                                        title="Remove image"
                                                        aria-label="Remove image"
                                                        on:click=move |_| kept.update(|v| v.retain(|a| a.id != att_id))
                                                    >
                                                        "✕"
                                                    </button>
                                                </div>
                                            }
                                        }
                                    </For>
                                    <For each=move || pending.get() key=|p| p.id let:p>
                                        {
                                            let pid = p.id;
                                            let src = format!("data:{};base64,{}", p.content_type, p.data);
                                            view! {
                                                <div class="relative shrink-0">
                                                    <img src=src alt="Message attachment" class="h-14 w-14 rounded-xl border border-primary/40 object-cover shadow-xs" />
                                                    <button
                                                        type="button"
                                                        class="absolute -right-1.5 -top-1.5 flex h-5 w-5 items-center justify-center rounded-full bg-foreground text-[10px] font-bold text-background shadow-sm transition-transform hover:scale-110 hover:bg-destructive hover:text-destructive-foreground"
                                                        title="Remove image"
                                                        aria-label="Remove image"
                                                        on:click=move |_| pending.update(|v| v.retain(|x| x.id != pid))
                                                    >
                                                        "✕"
                                                    </button>
                                                </div>
                                            }
                                        }
                                    </For>
                                </div>
                            </Show>

                            // Unobstructed full-width auto-growing textarea.
                            <textarea
                                node_ref=edit_textarea_ref
                                class="block max-h-[36dvh] min-h-[72px] w-full resize-none overflow-y-auto scroll-area border-0 bg-transparent \
                                       px-4 py-3 text-base leading-relaxed text-foreground placeholder:text-muted-foreground/70 \
                                       sm:max-h-[260px] sm:text-sm focus:outline-none focus-visible:outline-none"
                                placeholder="Edit your message…"
                                aria-label="Edit message"
                                prop:value=move || draft.get()
                                on:input=move |ev| {
                                    let ta = ev.target().unwrap().unchecked_into::<leptos::web_sys::HtmlTextAreaElement>();
                                    draft.set(ta.value());
                                    let el: &leptos::web_sys::HtmlElement = ta.as_ref();
                                    let _ = el.style().set_property("height", "auto");
                                    let h = ta.scroll_height().max(72);
                                    let _ = el.style().set_property("height", &format!("{h}px"));
                                }
                                on:paste=handle_edit_paste.clone()
                                on:keydown={
                                    let cancel_edit = cancel_edit.clone();
                                    let submit_edit = submit_edit.clone();
                                    move |ev: leptos::web_sys::KeyboardEvent| {
                                        if ev.key() == "Escape" {
                                            ev.prevent_default();
                                            cancel_edit();
                                        } else if ev.key() == "Enter" && (ev.meta_key() || ev.ctrl_key()) {
                                            ev.prevent_default();
                                            submit_edit();
                                        }
                                    }
                                }
                            />

                            <input
                                type="file"
                                accept="image/png,image/jpeg,image/webp,image/gif"
                                multiple=true
                                class="hidden"
                                node_ref=file_input
                                on:change={
                                    let toast = toast.clone();
                                    move |_ev| {
                                        #[cfg(feature = "hydrate")]
                                        {
                                            let input = _ev.target().unwrap().unchecked_into::<leptos::web_sys::HtmlInputElement>();
                                            if let Some(files) = input.files() {
                                                let kept_images = kept.get_untracked();
                                                for i in 0..files.length() {
                                                    if let Some(file) = files.get(i) {
                                                        read_image_file(file, pending, kept_images.clone(), &toast);
                                                    }
                                                }
                                            }
                                            input.set_value("");
                                        }
                                        #[cfg(not(feature = "hydrate"))]
                                        let _ = &toast;
                                    }
                                }
                            />

                            // Bottom composer toolbar inside the edit card.
                            <div class="flex flex-wrap items-center justify-between gap-2 border-t border-border/50 bg-muted/15 px-2.5 py-2">
                                <button
                                    type="button"
                                    class="inline-flex h-8 items-center gap-1.5 rounded-full px-2.5 text-xs font-medium text-muted-foreground transition-colors hover:bg-accent hover:text-foreground focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring"
                                    title="Attach image (or paste)"
                                    on:click=move |_| { if let Some(i) = file_input.get() { i.click(); } }
                                >
                                    <svg xmlns="http://www.w3.org/2000/svg" width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="m21.44 11.05-9.19 9.19a6 6 0 0 1-8.49-8.49l8.57-8.57A4 4 0 1 1 18 8.84l-8.59 8.57a2 2 0 0 1-2.83-2.83l8.49-8.48"/></svg>
                                    <span>"Attach"</span>
                                    <Show when=move || edit_image_count.get() != 0>
                                        <span class="inline-flex h-4 min-w-4 items-center justify-center rounded-full bg-foreground/10 px-1 text-[10px] font-semibold text-foreground">
                                            {move || edit_image_count.get()}
                                        </span>
                                    </Show>
                                </button>

                                <div class="flex items-center gap-1.5">
                                    <span class="hidden select-none pr-1 text-[11px] text-muted-foreground/60 sm:inline">
                                        "⌘↵ to save"
                                    </span>
                                    <button
                                        type="button"
                                        class="inline-flex h-8 items-center rounded-full px-3 text-xs font-medium text-muted-foreground transition-colors hover:bg-accent hover:text-foreground focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring"
                                        on:click={
                                            let cancel_edit = cancel_edit.clone();
                                            move |_| cancel_edit()
                                        }
                                    >
                                        "Cancel"
                                    </button>
                                    <button
                                        type="button"
                                        class="inline-flex h-8 items-center gap-1.5 rounded-full bg-primary px-3.5 text-xs font-semibold text-primary-foreground shadow-xs transition-all hover:brightness-110 active:scale-95 disabled:cursor-not-allowed disabled:opacity-45 focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring"
                                        disabled=move || !can_save_edit.get()
                                        on:click={
                                            let submit_edit = submit_edit.clone();
                                            move |_| submit_edit()
                                        }
                                    >
                                        <svg xmlns="http://www.w3.org/2000/svg" width="13" height="13" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.4" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="m5 12 7-7 7 7"/><path d="M12 19V5"/></svg>
                                        <span>"Save & send"</span>
                                    </button>
                                </div>
                            </div>
                        </div>
                    </Show>

                    <Show when=move || !editing.get()>
                        <div class="mt-1 flex max-w-full flex-wrap items-center justify-end gap-1 px-1 opacity-0 transition-opacity \
                                    group-hover:opacity-100 focus-within:opacity-100 pointer-coarse:opacity-100">
                            <span class="px-1 text-[11px] tabular-nums text-muted-foreground/75">{time.get_value()}</span>
                            <Show when=move || has_text>
                                <CopyButton text=content_for_copy />
                            </Show>
                            <Show when=move || on_edit.is_some() && can_edit.get()>
                                <button
                                    type="button"
                                    class="inline-flex h-7 items-center gap-1 rounded-full px-2.5 text-[11px] font-medium text-muted-foreground transition-colors hover:bg-accent/80 hover:text-foreground pointer-coarse:h-9"
                                    title="Edit message"
                                    on:click=move |_| start_edit()
                                >
                                    <svg xmlns="http://www.w3.org/2000/svg" width="11" height="11" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M17 3a2.85 2.83 0 1 1 4 4L7.5 20.5 2 22l1.5-5.5Z"/></svg>
                                    "Edit"
                                </button>
                            </Show>
                        </div>
                    </Show>
                </div>
            </div>
        }.into_any()
    } else {
        let has_attachments = !attachments.is_empty();
        let content_stored = StoredValue::new(content);
        let parsed = Memo::new(move |_| {
            let raw = if is_streaming.get() {
                streaming_content.get()
            } else {
                content_stored.get_value()
            };
            parse_thinking(&raw)
        });

        let has_reasoning =
            Memo::new(move |_| render_thinking.get() && parsed.with(|p| p.reasoning.is_some()));
        let reasoning_text =
            Signal::derive(move || parsed.with(|p| p.reasoning.clone().unwrap_or_default()));
        let reasoning_streaming =
            Signal::derive(move || is_streaming.get() && parsed.with(|p| p.reasoning_open));
        let copy_text = Signal::derive(move || parsed.with(|p| p.answer.clone()));
        let has_answer = Signal::derive(move || parsed.with(|p| !p.answer.is_empty()));
        let all_props = Signal::derive(move || {
            if is_streaming.get() {
                streaming_props.get()
            } else {
                persisted_props.get_value()
            }
        });
        let lead_props = Signal::derive(move || {
            all_props
                .get()
                .into_iter()
                .filter(|p| p.style.template != PropTemplate::Choices)
                .collect::<Vec<_>>()
        });
        let choice_props = Signal::derive(move || {
            all_props
                .get()
                .into_iter()
                .filter(|p| p.style.template == PropTemplate::Choices)
                .collect::<Vec<_>>()
        });
        let choices_interactive =
            Signal::derive(move || is_latest.get() && !is_streaming.get() && can_edit.get());
        let show_text_card = Signal::derive(move || {
            has_answer.get()
                || has_reasoning.get()
                || is_streaming.get()
                || has_attachments
                || all_props.with(|p| p.is_empty())
        });

        let avatar = move || {
            let name = character_name.get();
            let display_name = if name.is_empty() {
                "Assistant".to_string()
            } else {
                name
            };
            match character_avatar.get().filter(|s| !s.is_empty()) {
                Some(rel) => view! {
                    <img
                        src=format!("/{rel}")
                        alt=""
                        class="mt-0.5 h-7 w-7 shrink-0 rounded-full object-cover ring-1 ring-border/60 shadow-xs sm:h-8 sm:w-8"
                    />
                }
                .into_any(),
                None => view! {
                    <div class=format!(
                        "mt-0.5 flex h-7 w-7 shrink-0 items-center justify-center rounded-full bg-gradient-to-br {} text-[10px] font-semibold text-white shadow-xs sm:h-8 sm:w-8 sm:text-xs",
                        avatar_gradient(&display_name)
                    )>
                        {initial(&display_name)}
                    </div>
                }
                .into_any(),
            }
        };

        view! {
            <div class="group flex animate-fade-in items-start gap-2.5 px-2.5 py-1.5 sm:gap-3 sm:px-4 sm:py-2">
                {avatar}
                <div class="flex min-w-0 max-w-[calc(100%_-_2.5rem)] flex-col items-start sm:max-w-[84%]">
                    <Show when=move || !character_name.get().is_empty()>
                        <span class="mb-1 ml-1 text-[11px] font-semibold tracking-tight text-muted-foreground">
                            {move || character_name.get()}
                        </span>
                    </Show>

                    // Visual Props (Scene, Dice, Status, Artifact, Stage Effect, Canvas Sketch)
                    <Show when=move || !lead_props.with(|p| p.is_empty())>
                        <div class="mb-2 flex w-full flex-col gap-2">
                            <For
                                each=move || lead_props.get()
                                key=|call| call.id
                                let:call
                            >
                                <PropCard call=call />
                            </For>
                        </div>
                    </Show>

                    <Show when=move || show_text_card.get()>
                        <div class="w-full rounded-[22px] rounded-tl-md border border-border/70 bg-card px-4 py-3 text-card-foreground shadow-xs">
                            <ImageGrid attachments=attachments.clone() is_user=false has_text=true />

                            // Reasoning ("thinking") block — mounted once when reasoning
                            // appears so streaming tokens never remount/flicker it.
                            <Show when=move || has_reasoning.get()>
                                <ThinkingBlock
                                    text=reasoning_text
                                    streaming=reasoning_streaming
                                />
                            </Show>

                            // The visible answer, rendered from markdown.
                            <Show when=move || has_answer.get() || (!is_streaming.get() && !has_attachments && all_props.with(|p| p.is_empty()))>
                                <div
                                    class="prose max-w-none break-words text-[15px] sm:text-sm"
                                    inner_html=move || parsed.with(|p| crate::markdown::render_markdown(&p.answer))
                                ></div>
                            </Show>

                            // Streaming indicator: subtle pulsing dot after text, or
                            // bouncing dots while waiting for the first visible token.
                            {move || {
                                if !is_streaming.get() {
                                    return None;
                                }
                                let (has_r, r_open, ans_non_empty) = parsed.with(|p| {
                                    (p.reasoning.is_some(), p.reasoning_open, !p.answer.is_empty())
                                });
                                if ans_non_empty {
                                    return Some(view! {
                                        <span class="mt-1 inline-flex items-center gap-1.5 text-[11px] text-primary/80" aria-hidden="true">
                                            <span class="inline-block h-2 w-2 animate-pulse rounded-full bg-primary" />
                                        </span>
                                    }.into_any());
                                }
                                if has_r && render_thinking.get() {
                                    return None;
                                }
                                Some(if r_open {
                                    view! { <StreamingDots label="Thinking" /> }.into_any()
                                } else {
                                    view! { <StreamingDots /> }.into_any()
                                })
                            }}
                        </div>
                    </Show>

                    // Interactive Story Choices appear right underneath the reply
                    <Show when=move || !choice_props.with(|p| p.is_empty())>
                        <div class="mt-2 flex w-full flex-col gap-2">
                            <For
                                each=move || choice_props.get()
                                key=|call| call.id
                                let:call
                            >
                                <PropCard
                                    call=call
                                    interactive=choices_interactive
                                    on_select_choice=on_select_choice
                                />
                            </For>
                        </div>
                    </Show>

                    // Meta row: compact pill actions + concise model badge + timestamp.
                    <Show when=move || !is_streaming.get()>
                        <div class="mt-1 flex max-w-full flex-wrap items-center gap-1 px-1 opacity-0 transition-opacity \
                                    group-hover:opacity-100 focus-within:opacity-100 pointer-coarse:opacity-100">
                            <CopyButton text=copy_text />
                            <Show when=move || on_regenerate.is_some() && can_regenerate.get()>
                                <button
                                    type="button"
                                    class="inline-flex h-7 items-center gap-1 rounded-full px-2.5 text-[11px] font-medium text-muted-foreground transition-colors hover:bg-accent/80 hover:text-foreground pointer-coarse:h-9"
                                    title="Regenerate response"
                                    on:click=move |_| {
                                        if let Some(cb) = on_regenerate {
                                            cb.run(msg_id);
                                        }
                                    }
                                >
                                    <svg xmlns="http://www.w3.org/2000/svg" width="11" height="11" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M3 12a9 9 0 0 1 9-9 9.75 9.75 0 0 1 6.74 2.74L21 8"/><path d="M21 3v5h-5"/><path d="M21 12a9 9 0 0 1-9 9 9.75 9.75 0 0 1-6.74-2.74L3 16"/><path d="M8 16H3v5"/></svg>
                                    "Regenerate"
                                </button>
                            </Show>
                            {model_used.clone().map(|m| {
                                let short = short_model_name(&m).to_string();
                                view! {
                                    <span
                                        class="max-w-44 truncate rounded-full border border-border/60 bg-muted/60 px-2 py-0.5 font-mono text-[10px] text-muted-foreground"
                                        title=m
                                    >
                                        {short}
                                    </span>
                                }
                            })}
                            <span class="px-1 text-[11px] tabular-nums text-muted-foreground/75">{time.get_value()}</span>
                        </div>
                    </Show>
                </div>
            </div>
        }.into_any()
    }
}

/// Copy-to-clipboard button with clean timeout cleanup.
#[component]
fn CopyButton(#[prop(into)] text: Signal<String>) -> impl IntoView {
    let copied = RwSignal::new(false);
    let toast = crate::components::ui::toast::use_toast();
    let timer = StoredValue::new_local(None::<leptos::leptos_dom::helpers::TimeoutHandle>);
    on_cleanup(move || {
        if let Some(handle) = timer.get_value() {
            handle.clear();
        }
    });

    view! {
        <button
            type="button"
            class="inline-flex h-7 items-center gap-1 rounded-full px-2.5 text-[11px] font-medium text-muted-foreground transition-colors hover:bg-accent/80 hover:text-foreground pointer-coarse:h-9"
            title="Copy"
            on:click=move |_| {
                #[cfg(feature = "hydrate")]
                {
                    let value = text.get_untracked();
                    let toast = toast.clone();
                    leptos::task::spawn_local(async move {
                        let Some(win) = leptos::web_sys::window() else { return };
                        let promise = win.navigator().clipboard().write_text(&value);
                        match wasm_bindgen_futures::JsFuture::from(promise).await {
                            Ok(_) => {
                                let _ = copied.try_set(true);
                                if let Some(prev) = timer.try_get_value().flatten() {
                                    prev.clear();
                                }
                                let handle = leptos::leptos_dom::helpers::set_timeout_with_handle(
                                    move || {
                                        let _ = copied.try_set(false);
                                    },
                                    std::time::Duration::from_millis(1400),
                                )
                                .ok();
                                let _ = timer.try_set_value(handle);
                            }
                            Err(_) => toast.error("Couldn't copy to clipboard"),
                        }
                    });
                }
                #[cfg(not(feature = "hydrate"))]
                {
                    let _ = (&text, &toast);
                }
            }
        >
            {move || if copied.get() {
                view! {
                    <svg xmlns="http://www.w3.org/2000/svg" width="11" height="11" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.5" stroke-linecap="round" stroke-linejoin="round" class="text-emerald-500" aria-hidden="true"><path d="M20 6 9 17l-5-5"/></svg>
                    <span class="text-emerald-600 dark:text-emerald-400">"Copied"</span>
                }.into_any()
            } else {
                view! {
                    <svg xmlns="http://www.w3.org/2000/svg" width="11" height="11" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><rect width="14" height="14" x="8" y="8" rx="2" ry="2"/><path d="M4 16c-1.1 0-2-.9-2-2V4c0-1.1.9-2 2-2h10c1.1 0 2 .9 2 2"/></svg>
                    "Copy"
                }.into_any()
            }}
        </button>
    }
}

#[component]
fn StreamingDots(#[prop(optional)] label: Option<&'static str>) -> impl IntoView {
    view! {
        <div
            class="flex items-center gap-2 py-1"
            role="status"
            aria-label=label.unwrap_or("Generating response")
        >
            {label.map(|l| view! {
                <span class="text-xs font-medium text-muted-foreground">{l}</span>
            })}
            <div class="flex items-center gap-1">
                <div class="h-1.5 w-1.5 rounded-full bg-primary/70 animate-bounce [animation-delay:0ms]" />
                <div class="h-1.5 w-1.5 rounded-full bg-primary/70 animate-bounce [animation-delay:150ms]" />
                <div class="h-1.5 w-1.5 rounded-full bg-primary/70 animate-bounce [animation-delay:300ms]" />
            </div>
        </div>
    }
}

/// Collapsible reasoning panel. Stays mounted across streaming tokens so
/// toggling it mid-stream never resets, and auto-collapses once the answer
/// starts unless the user manually interacted with it.
#[component]
fn ThinkingBlock(
    #[prop(into)] text: Signal<String>,
    #[prop(into)] streaming: Signal<bool>,
) -> impl IntoView {
    let expanded = RwSignal::new(streaming.get_untracked());
    let user_toggled = StoredValue::new(false);
    let was_streaming = StoredValue::new(streaming.get_untracked());

    Effect::new(move |_| {
        let now = streaming.get();
        if was_streaming.get_value() && !now && !user_toggled.get_value() {
            expanded.set(false);
        }
        was_streaming.set_value(now);
    });

    view! {
        <div class="mb-3 overflow-hidden rounded-2xl border border-border/60 bg-muted/35">
            <button
                type="button"
                class="flex w-full items-center gap-2 px-3 py-2 text-left text-xs font-medium text-muted-foreground transition-colors hover:bg-accent/50 hover:text-foreground"
                aria-expanded=move || expanded.get().to_string()
                on:click=move |_| {
                    user_toggled.set_value(true);
                    expanded.update(|e| *e = !*e);
                }
            >
                <span class=move || format!(
                    "flex h-5 w-5 shrink-0 items-center justify-center rounded-full {}",
                    if streaming.get() { "bg-primary/15 text-primary" } else { "bg-muted text-muted-foreground" }
                )>
                    <svg xmlns="http://www.w3.org/2000/svg" width="11" height="11" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M12 2a7 7 0 0 0-7 7c0 2.38 1.19 4.47 3 5.74V17a1 1 0 0 0 1 1h6a1 1 0 0 0 1-1v-2.26c1.81-1.27 3-3.36 3-5.74a7 7 0 0 0-7-7Z"/><path d="M9 21h6"/></svg>
                </span>
                <span class="font-semibold">{move || if streaming.get() { "Thinking…" } else { "Thought process" }}</span>
                <Show when=move || streaming.get()>
                    <span class="h-1.5 w-1.5 animate-pulse rounded-full bg-primary" aria-hidden="true" />
                </Show>
                <svg
                    xmlns="http://www.w3.org/2000/svg" width="13" height="13" viewBox="0 0 24 24"
                    fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"
                    aria-hidden="true"
                    class=move || {
                        let base = "ml-auto transition-transform duration-150";
                        if expanded.get() { format!("{base} rotate-180") } else { base.to_string() }
                    }
                >
                    <path d="m6 9 6 6 6-6"/>
                </svg>
            </button>
            <Show when=move || expanded.get()>
                <div class="max-h-72 overflow-y-auto scroll-area border-t border-border/50 px-3.5 py-2.5">
                    <p class="whitespace-pre-wrap break-words border-l-2 border-primary/25 pl-3 text-xs leading-relaxed text-muted-foreground">
                        {move || text.get()}
                    </p>
                </div>
            </Show>
        </div>
    }
}

#[component]
fn ImageGrid(attachments: Vec<Attachment>, is_user: bool, has_text: bool) -> impl IntoView {
    if attachments.is_empty() {
        return None;
    }

    let lightbox = RwSignal::new(Option::<String>::None);

    let border_class = if is_user {
        "border-primary-foreground/20"
    } else {
        "border-border"
    };

    let mb = if has_text { "mb-2" } else { "" };
    let count = attachments.len();
    let grid_class = if count == 1 {
        mb.to_string()
    } else if count <= 4 {
        format!("grid grid-cols-2 gap-1.5 {mb}")
    } else {
        format!("grid grid-cols-3 gap-1.5 {mb}")
    };

    let imgs: Vec<_> = attachments
        .iter()
        .map(|att| {
            let src = attachment_src(&att.file_path);
            let alt = att
                .original_name
                .clone()
                .unwrap_or_else(|| "attached image".to_string());
            let img_class = if count == 1 {
                format!(
                    "rounded-xl max-w-full max-h-64 object-contain border {}",
                    border_class
                )
            } else {
                format!(
                    "rounded-xl w-full h-32 object-cover border {}",
                    border_class
                )
            };
            let src_for_click = src.clone();
            view! {
                <button
                    type="button"
                    class="block cursor-zoom-in rounded-xl focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring"
                    aria-label="View image full size"
                    on:click=move |_| lightbox.set(Some(src_for_click.clone()))
                >
                    <img src=src alt=alt class=img_class />
                </button>
            }
        })
        .collect();

    Some(view! {
        <div class=grid_class>
            {imgs}
        </div>
        <Show when=move || lightbox.get().is_some()>
            <Lightbox
                src=Signal::derive(move || lightbox.get().unwrap_or_default())
                on_close=Callback::new(move |_| lightbox.set(None))
            />
        </Show>
    })
}

/// Fullscreen image overlay. Portaled to `<body>` so it never clips inside scroll areas.
#[component]
fn Lightbox(#[prop(into)] src: Signal<String>, on_close: Callback<()>) -> impl IntoView {
    use leptos::portal::Portal;

    let close_ref = NodeRef::<leptos::html::Button>::new();
    let previously_focused = StoredValue::new_local(
        leptos::web_sys::window()
            .and_then(|window| window.document())
            .and_then(|document| document.active_element()),
    );
    Effect::new(move |_| {
        if let Some(close) = close_ref.get() {
            let _ = close.focus();
        }
    });
    on_cleanup(move || {
        if let Some(element) = previously_focused.get_value() {
            if let Some(html) = element.dyn_ref::<leptos::web_sys::HtmlElement>() {
                let _ = html.focus();
            }
        }
    });

    let handle = leptos::leptos_dom::helpers::window_event_listener(
        leptos::ev::keydown,
        move |event: leptos::web_sys::KeyboardEvent| {
            if event.key() == "Escape" {
                on_close.run(());
            } else if event.key() == "Tab" {
                event.prevent_default();
                if let Some(close) = close_ref.get_untracked() {
                    let _ = close.focus();
                }
            }
        },
    );
    on_cleanup(move || handle.remove());

    view! {
        <Portal>
            <div
                class="fixed inset-0 z-[90] flex cursor-zoom-out items-center justify-center bg-black/85 backdrop-blur-xs p-[max(1rem,env(safe-area-inset-top))_max(1rem,env(safe-area-inset-right))_max(1rem,env(safe-area-inset-bottom))_max(1rem,env(safe-area-inset-left))] animate-fade-in"
                role="dialog"
                aria-modal="true"
                aria-label="Image preview"
                on:click=move |_| on_close.run(())
            >
                <img
                    src=move || src.get()
                    alt="Full size preview"
                    class="max-h-[90dvh] max-w-[92vw] rounded-2xl object-contain shadow-2xl"
                />
                <button
                    node_ref=close_ref
                    type="button"
                    class="absolute right-[max(1rem,env(safe-area-inset-right))] top-[max(1rem,env(safe-area-inset-top))] flex h-11 w-11 items-center justify-center rounded-full \
                           bg-black/60 text-white transition-colors hover:bg-black/80 focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-white"
                    aria-label="Close preview"
                    on:click=move |ev| {
                        ev.stop_propagation();
                        on_close.run(());
                    }
                >
                    <svg xmlns="http://www.w3.org/2000/svg" width="18" height="18" viewBox="0 0 24 24"
                         fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">
                        <path d="M18 6 6 18"/>
                        <path d="m6 6 12 12"/>
                    </svg>
                </button>
            </div>
        </Portal>
    }
}

#[cfg(test)]
mod tests {
    use super::{attachment_src, parse_thinking};

    #[test]
    fn plain_text_has_no_reasoning() {
        let p = parse_thinking("Hello there!");
        assert!(p.reasoning.is_none());
        assert!(!p.reasoning_open);
        assert_eq!(p.answer, "Hello there!");
    }

    #[test]
    fn completed_think_block_is_split() {
        let p = parse_thinking("<think>pondering deeply</think>The answer is 42.");
        assert_eq!(p.reasoning.as_deref(), Some("pondering deeply"));
        assert!(!p.reasoning_open);
        assert_eq!(p.answer, "The answer is 42.");
    }

    #[test]
    fn unclosed_think_block_is_streaming() {
        let p = parse_thinking("<think>still thinking");
        assert_eq!(p.reasoning.as_deref(), Some("still thinking"));
        assert!(p.reasoning_open);
        assert!(p.answer.is_empty());
    }

    #[test]
    fn empty_reasoning_is_dropped() {
        let p = parse_thinking("<think>  </think>Answer.");
        assert!(p.reasoning.is_none());
        assert_eq!(p.answer, "Answer.");
    }

    #[test]
    fn attachment_src_handles_relative_and_data_urls() {
        assert_eq!(
            attachment_src("attachments/abc.png"),
            "/attachments/abc.png"
        );
        assert_eq!(
            attachment_src("data:image/png;base64,AAA"),
            "data:image/png;base64,AAA"
        );
    }
}
