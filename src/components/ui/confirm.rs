//! In-app accessible confirmation dialog, replacing blocking `window.confirm()`
//! prompts with a theme-aware modal that works cleanly across desktop, mobile,
//! and installed PWA WebViews.

use crate::components::ui::classes::{BTN_DESTRUCTIVE, BTN_OUTLINE, BTN_PRIMARY};
use crate::components::ui::modal::Modal;
use leptos::callback::Callable;
use leptos::prelude::*;
use std::sync::Arc;

#[derive(Clone)]
pub struct ConfirmRequest {
    pub title: String,
    pub description: String,
    pub confirm_label: String,
    pub cancel_label: String,
    pub destructive: bool,
    /// The action to run when confirmed. Stored as a plain `Arc` closure rather
    /// than a reactive `Callback`: confirmations are frequently opened from
    /// transient owners (e.g. a dropdown menu item), and a `Callback` created
    /// there would be disposed with that owner before the user can confirm,
    /// panicking on `run`. A plain closure has no reactive owner to dispose.
    pub on_confirm: Arc<dyn Fn() + Send + Sync>,
}

#[derive(Clone)]
pub struct ConfirmContext {
    request: RwSignal<Option<ConfirmRequest>>,
}

#[derive(Clone)]
pub struct UseConfirm {
    ctx: ConfirmContext,
}

impl UseConfirm {
    /// Show an in-app confirmation modal and invoke `on_confirm` if accepted.
    pub fn open(&self, request: ConfirmRequest) {
        self.ctx.request.set(Some(request));
    }

    /// Convenience helper for "Discard unsaved changes?" guards.
    pub fn discard(
        &self,
        description: impl Into<String>,
        on_confirm: impl Fn() + Send + Sync + 'static,
    ) {
        self.open(ConfirmRequest {
            title: "Discard unsaved changes?".to_string(),
            description: description.into(),
            confirm_label: "Discard".to_string(),
            cancel_label: "Keep editing".to_string(),
            destructive: true,
            on_confirm: Arc::new(on_confirm),
        });
    }

    /// Convenience helper for destructive actions with a custom title and CTA.
    pub fn destructive(
        &self,
        title: impl Into<String>,
        description: impl Into<String>,
        confirm_label: impl Into<String>,
        on_confirm: impl Fn() + Send + Sync + 'static,
    ) {
        self.open(ConfirmRequest {
            title: title.into(),
            description: description.into(),
            confirm_label: confirm_label.into(),
            cancel_label: "Cancel".to_string(),
            destructive: true,
            on_confirm: Arc::new(on_confirm),
        });
    }
}

pub fn use_confirm() -> UseConfirm {
    let ctx = expect_context::<ConfirmContext>();
    UseConfirm { ctx }
}

#[component]
pub fn ConfirmProvider(children: Children) -> impl IntoView {
    provide_context(ConfirmContext {
        request: RwSignal::new(None),
    });
    children()
}

#[component]
pub fn ConfirmDialog() -> impl IntoView {
    let ctx = expect_context::<ConfirmContext>();
    let open = RwSignal::new(false);

    Effect::new(move |_| {
        open.set(ctx.request.with(|r| r.is_some()));
    });

    let close = Callback::new(move |_: ()| {
        ctx.request.set(None);
    });

    let label = Signal::derive(move || {
        ctx.request
            .with(|r| r.as_ref().map(|req| req.title.clone()))
            .unwrap_or_else(|| "Confirm action".to_string())
    });

    view! {
        <Modal
            open=open
            label=label
            class="max-w-md p-5 sm:p-6"
            compact=true
            on_close=close
        >
            {move || ctx.request.get().map(|req| {
                let destructive = req.destructive;
                let on_confirm = req.on_confirm.clone();
                view! {
                    <div class="flex items-start gap-3.5">
                        <div class=format!(
                            "mt-0.5 flex h-10 w-10 shrink-0 items-center justify-center rounded-xl {}",
                            if destructive {
                                "bg-destructive/12 text-destructive"
                            } else {
                                "bg-primary/12 text-primary"
                            }
                        )>
                            {if destructive {
                                view! {
                                    <svg xmlns="http://www.w3.org/2000/svg" width="19" height="19" viewBox="0 0 24 24"
                                         fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round"
                                         stroke-linejoin="round" aria-hidden="true">
                                        <path d="m21.73 18-8-14a2 2 0 0 0-3.48 0l-8 14A2 2 0 0 0 4 21h16a1.73 1.73 0 0 0 1.73-3Z"/>
                                        <path d="M12 9v4"/>
                                        <path d="M12 17h.01"/>
                                    </svg>
                                }.into_any()
                            } else {
                                view! {
                                    <svg xmlns="http://www.w3.org/2000/svg" width="19" height="19" viewBox="0 0 24 24"
                                         fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round"
                                         stroke-linejoin="round" aria-hidden="true">
                                        <circle cx="12" cy="12" r="10"/>
                                        <path d="M12 16v-4"/>
                                        <path d="M12 8h.01"/>
                                    </svg>
                                }.into_any()
                            }}
                        </div>
                        <div class="min-w-0 flex-1">
                            <h2 class="text-base font-semibold tracking-tight text-foreground">{req.title}</h2>
                            <p class="mt-1.5 text-sm leading-relaxed text-muted-foreground">{req.description}</p>
                        </div>
                    </div>
                    <div class="mt-6 flex flex-col-reverse gap-2 sm:flex-row sm:justify-end">
                        <button
                            type="button"
                            class=format!("{} min-h-11 w-full sm:w-auto", BTN_OUTLINE)
                            on:click=move |_| close.run(())
                        >
                            {req.cancel_label}
                        </button>
                        <button
                            type="button"
                            class=format!(
                                "{} min-h-11 w-full sm:w-auto",
                                if destructive { BTN_DESTRUCTIVE } else { BTN_PRIMARY }
                            )
                            on:click=move |_| {
                                ctx.request.set(None);
                                on_confirm();
                            }
                        >
                            {req.confirm_label}
                        </button>
                    </div>
                }
            })}
        </Modal>
    }
}
