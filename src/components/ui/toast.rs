use leptos::prelude::*;
use std::time::Duration;

#[derive(Debug, Clone, PartialEq)]
pub enum ToastVariant {
    Default,
    Success,
    Error,
    Warning,
}

impl ToastVariant {
    fn classes(&self) -> &'static str {
        match self {
            ToastVariant::Default => {
                "border-border bg-popover/95 text-popover-foreground"
            }
            ToastVariant::Success => {
                "border-emerald-500/35 bg-emerald-50/95 text-emerald-950 dark:bg-emerald-950/90 dark:text-emerald-50"
            }
            ToastVariant::Error => {
                "border-destructive/40 bg-red-50/95 text-red-950 dark:bg-red-950/90 dark:text-red-50"
            }
            ToastVariant::Warning => {
                "border-amber-500/40 bg-amber-50/95 text-amber-950 dark:bg-amber-950/90 dark:text-amber-50"
            }
        }
    }

    fn icon_color(&self) -> &'static str {
        match self {
            ToastVariant::Default => "text-primary",
            ToastVariant::Success => "text-emerald-600 dark:text-emerald-400",
            ToastVariant::Error => "text-destructive",
            ToastVariant::Warning => "text-amber-600 dark:text-amber-400",
        }
    }
}

#[derive(Debug, Clone)]
pub struct ToastData {
    pub id: u64,
    pub title: String,
    pub description: Option<String>,
    pub variant: ToastVariant,
    pub duration_ms: u64,
}

#[derive(Clone)]
pub struct ToastContext {
    pub toasts: RwSignal<Vec<ToastData>>,
    next_id: RwSignal<u64>,
}

impl ToastContext {
    fn add(
        &self,
        title: String,
        description: Option<String>,
        variant: ToastVariant,
        duration_ms: u64,
    ) -> u64 {
        let id = self.next_id.with(|n| *n);
        self.next_id.update(|n| *n += 1);
        let toast = ToastData {
            id,
            title,
            description,
            variant,
            duration_ms,
        };
        self.toasts.update(|t| {
            // Cap visible stack so rapid notifications never flood the screen.
            if t.len() >= 4 {
                t.remove(0);
            }
            t.push(toast);
        });
        id
    }

    fn dismiss(&self, id: u64) {
        let _ = self.toasts.try_update(|t| t.retain(|toast| toast.id != id));
    }
}

#[derive(Clone)]
pub struct UseToast {
    ctx: ToastContext,
}

impl UseToast {
    pub fn show(&self, title: impl Into<String>, variant: ToastVariant) {
        self.ctx.add(title.into(), None, variant, 4500);
    }

    pub fn success(&self, title: impl Into<String>) {
        self.show(title, ToastVariant::Success);
    }

    pub fn error(&self, title: impl Into<String>) {
        self.show(title, ToastVariant::Error);
    }

    pub fn warning(&self, title: impl Into<String>) {
        self.show(title, ToastVariant::Warning);
    }

    pub fn custom(
        &self,
        title: impl Into<String>,
        description: Option<String>,
        variant: ToastVariant,
        duration_ms: u64,
    ) -> u64 {
        self.ctx
            .add(title.into(), description, variant, duration_ms)
    }

    pub fn dismiss(&self, id: u64) {
        self.ctx.dismiss(id);
    }
}

pub fn use_toast() -> UseToast {
    let ctx = expect_context::<ToastContext>();
    UseToast { ctx }
}

#[component]
pub fn ToastProvider(children: Children) -> impl IntoView {
    let ctx = ToastContext {
        toasts: RwSignal::new(Vec::new()),
        next_id: RwSignal::new(1),
    };
    provide_context(ctx);
    children()
}

#[component]
pub fn Toaster() -> impl IntoView {
    let ctx = expect_context::<ToastContext>();

    view! {
        <div
            class="toast-viewport fixed z-[100] mx-auto flex max-w-[400px] flex-col gap-2.5 pointer-events-none sm:mx-0"
            aria-live="polite"
            aria-atomic="false"
        >
            <For
                each=move || ctx.toasts.get()
                key=|toast| toast.id
                let:toast
            >
                <ToastItem toast=toast.clone() />
            </For>
        </div>
    }
}

#[component]
fn ToastItem(toast: ToastData) -> impl IntoView {
    let ctx = expect_context::<ToastContext>();
    let id = toast.id;
    let duration = toast.duration_ms;

    if duration > 0 {
        let ctx_clone = ctx.clone();
        let handle = leptos::leptos_dom::helpers::set_timeout_with_handle(
            move || ctx_clone.dismiss(id),
            Duration::from_millis(duration),
        )
        .ok();
        on_cleanup(move || {
            if let Some(handle) = handle {
                handle.clear();
            }
        });
    }

    let variant_classes = toast.variant.classes().to_string();
    let icon_color = toast.variant.icon_color();

    let icon = match toast.variant {
        ToastVariant::Success => view! {
            <svg xmlns="http://www.w3.org/2000/svg" width="17" height="17" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M22 11.08V12a10 10 0 1 1-5.93-9.14"/><path d="m9 11 3 3L22 4"/></svg>
        }.into_any(),
        ToastVariant::Error => view! {
            <svg xmlns="http://www.w3.org/2000/svg" width="17" height="17" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><circle cx="12" cy="12" r="10"/><path d="m15 9-6 6"/><path d="m9 9 6 6"/></svg>
        }.into_any(),
        ToastVariant::Warning => view! {
            <svg xmlns="http://www.w3.org/2000/svg" width="17" height="17" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="m21.73 18-8-14a2 2 0 0 0-3.48 0l-8 14A2 2 0 0 0 4 21h16a1.73 1.73 0 0 0 1.73-3Z"/><path d="M12 9v4"/><path d="M12 17h.01"/></svg>
        }.into_any(),
        ToastVariant::Default => view! {
            <svg xmlns="http://www.w3.org/2000/svg" width="17" height="17" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><circle cx="12" cy="12" r="10"/><path d="M12 16v-4"/><path d="M12 8h.01"/></svg>
        }.into_any(),
    };

    view! {
        <div
            class=format!(
                "group pointer-events-auto relative flex w-full items-start gap-3 \
                 overflow-hidden rounded-xl border p-3.5 pr-11 shadow-xl backdrop-blur-md \
                 transition-all animate-slide-in-from-top {}",
                variant_classes
            )
            role=if toast.variant == ToastVariant::Error { "alert" } else { "status" }
        >
            <span class=format!("mt-0.5 shrink-0 {}", icon_color)>{icon}</span>
            <div class="min-w-0 flex-1 flex-col gap-0.5 break-words">
                <p class="text-sm font-semibold leading-snug">{toast.title.clone()}</p>
                {move || toast.description.clone().map(|desc| view! {
                    <p class="mt-0.5 text-xs leading-relaxed opacity-85">{desc}</p>
                })}
            </div>
            <button
                type="button"
                class="absolute right-1 top-1 inline-flex h-9 w-9 items-center justify-center rounded-lg \
                       opacity-60 transition-opacity hover:opacity-100 focus-visible:opacity-100 \
                       pointer-coarse:opacity-80 hover:bg-black/10 dark:hover:bg-white/10"
                aria-label="Dismiss notification"
                on:click=move |_| ctx.dismiss(id)
            >
                <svg xmlns="http://www.w3.org/2000/svg" width="15" height="15" viewBox="0 0 24 24"
                     fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round"
                     stroke-linejoin="round">
                    <path d="M18 6 6 18"/>
                    <path d="m6 6 12 12"/>
                </svg>
            </button>
        </div>
    }
}
