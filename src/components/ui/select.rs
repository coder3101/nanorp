use leptos::callback::Callable;
use leptos::prelude::*;
use leptos::wasm_bindgen::JsCast;

#[derive(Debug, Clone)]
pub struct SelectOption {
    pub value: String,
    pub label: String,
    pub disabled: bool,
}

impl SelectOption {
    pub fn new(value: impl Into<String>, label: impl Into<String>) -> Self {
        Self {
            value: value.into(),
            label: label.into(),
            disabled: false,
        }
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }
}

#[component]
pub fn Select(
    value: RwSignal<String>,
    #[prop(optional)] on_change: Option<Callback<String>>,
    options: Vec<SelectOption>,
    #[prop(into, optional)] placeholder: MaybeProp<String>,
    #[prop(into, optional)] disabled: MaybeProp<bool>,
    #[prop(into, optional)] class: MaybeProp<String>,
    /// `id` for associating an external `<label for=...>`.
    #[prop(optional)]
    id: &'static str,
) -> impl IntoView {
    let handle_change = move |ev: leptos::web_sys::Event| {
        let target = ev.target().unwrap();
        let input = target.unchecked_into::<leptos::web_sys::HtmlSelectElement>();
        let new_val = input.value();
        value.set(new_val.clone());
        if let Some(cb) = on_change {
            cb.run(new_val);
        }
    };

    let base = "flex h-10 w-full appearance-none items-center justify-between whitespace-nowrap \
                rounded-xl border border-input bg-background pl-3.5 pr-9 py-2 text-sm \
                shadow-xs transition-all hover:border-muted-foreground/40 \
                focus-visible:outline-none focus-visible:border-ring focus-visible:ring-2 focus-visible:ring-ring/25 \
                disabled:cursor-not-allowed disabled:opacity-50 \
                [&>option]:bg-popover [&>option]:text-popover-foreground";
    let classes = move || {
        let extra = class.get().unwrap_or_default();
        format!("{} {}", base, extra)
    };

    let placeholder_text = placeholder.get_untracked().unwrap_or_default();

    view! {
        <div class="relative w-full">
            <select
                id=id
                class=classes
                prop:value=move || value.get()
                on:change=handle_change
                disabled=move || disabled.get().unwrap_or(false)
            >
                {if !placeholder_text.is_empty() {
                    let ph = placeholder_text.clone();
                    Some(view! {
                        <option value="" disabled prop:selected=move || value.get().is_empty()>{ph}</option>
                    })
                } else {
                    None
                }}
                {options.into_iter().map(|opt| {
                    let opt_val = opt.value.clone();
                    let opt_val_for_sel = opt.value.clone();
                    view! {
                        <option
                            value=opt_val
                            disabled=opt.disabled
                            prop:selected=move || value.get() == opt_val_for_sel
                        >
                            {opt.label}
                        </option>
                    }
                }).collect::<Vec<_>>()}
            </select>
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
                class="pointer-events-none absolute right-3 top-1/2 -translate-y-1/2 text-muted-foreground"
            >
                <path d="m6 9 6 6 6-6"/>
            </svg>
        </div>
    }
}
