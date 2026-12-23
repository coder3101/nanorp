//! `/props` — browse curated built-in Props and create, AI-generate, duplicate,
//! import, or export custom visual Props for roleplay chats.

use crate::components::chat::model_selector::ModelSelector;
use crate::components::chat::prop_card::{accent_classes, prop_icon, sample_prop_call, PropCard};
use crate::components::chat::stage_effects::use_stage_effects;
use crate::components::ui::classes::{BTN_DESTRUCTIVE, BTN_OUTLINE, BTN_PRIMARY, INPUT};

const TEXTAREA: &str =
    "flex w-full rounded-xl border border-input bg-background px-3.5 py-2.5 text-sm \
    leading-relaxed shadow-xs transition-all placeholder:text-muted-foreground/75 \
    hover:border-muted-foreground/40 focus-visible:outline-none focus-visible:border-ring \
    focus-visible:ring-2 focus-visible:ring-ring/25";
use crate::components::ui::confirm::use_confirm;
use crate::components::ui::dropdown_menu::{
    DropdownAlign, DropdownMenu, DropdownMenuContent, DropdownMenuItem, DropdownMenuSeparator,
    DropdownMenuTrigger,
};
use crate::components::ui::modal::Modal;
use crate::components::ui::select::{Select, SelectOption};
use crate::components::ui::toast::use_toast;
use crate::models::prop::{
    slugify, NewProp, Prop, PropAccent, PropDraft, PropParam, PropParamKind, PropStyle,
    PropTemplate, UpdateProp, PROP_ICONS,
};
use crate::server::prop::{
    create_prop, delete_prop, duplicate_prop, generate_prop, list_props, update_prop,
};
use crate::server::settings::get_settings;
use leptos::prelude::*;
use leptos::wasm_bindgen::JsCast;
use uuid::Uuid;

#[derive(Clone, Copy, PartialEq, Eq)]
enum PropFilter {
    All,
    Builtin,
    Custom,
}

#[derive(Clone, PartialEq)]
struct EditableParam {
    id: Uuid,
    name: String,
    label: String,
    description: String,
    kind: PropParamKind,
    required: bool,
    options_csv: String,
}

impl EditableParam {
    fn from_param(p: &PropParam) -> Self {
        Self {
            id: Uuid::new_v4(),
            name: p.name.clone(),
            label: p.label.clone(),
            description: p.description.clone(),
            kind: p.kind,
            required: p.required,
            options_csv: p.options.join(", "),
        }
    }

    fn to_param(&self) -> PropParam {
        PropParam {
            name: self.name.clone(),
            label: self.label.clone(),
            description: self.description.clone(),
            kind: self.kind,
            required: self.required,
            options: self
                .options_csv
                .split(',')
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty())
                .collect(),
        }
    }
}

#[component]
pub fn PropsPage() -> impl IntoView {
    let toast = use_toast();
    let confirm = use_confirm();

    let refresh = RwSignal::new(0_u64);
    let props_res = LocalResource::new(move || {
        refresh.get();
        async move { list_props().await }
    });
    let settings_res = LocalResource::new(move || async move { get_settings().await });
    let preferred_model = Signal::derive(move || {
        settings_res
            .get()
            .and_then(|res| res.ok())
            .and_then(|s| s.default_model)
    });

    let search = RwSignal::new(String::new());
    let filter = RwSignal::new(PropFilter::All);
    let preview_prop = RwSignal::new(Option::<Prop>::None);
    let preview_open = RwSignal::new(false);

    // Editor modal state
    let editor_open = RwSignal::new(false);
    let editing_id = RwSignal::new(Option::<Uuid>::None);
    let editing_is_builtin = RwSignal::new(false);
    let slug_touched = RwSignal::new(false);
    let name_val = RwSignal::new(String::new());
    let slug_val = RwSignal::new(String::new());
    let desc_val = RwSignal::new(String::new());
    let template_val = RwSignal::new(PropTemplate::Card);
    let accent_val = RwSignal::new(PropAccent::Cyan);
    let icon_val = RwSignal::new("sparkles".to_string());
    let params_val = RwSignal::new(Vec::<EditableParam>::new());
    let dirty = RwSignal::new(false);
    let saving = RwSignal::new(false);

    // AI Generator modal state
    let gen_open = RwSignal::new(false);
    let gen_prompt = RwSignal::new(String::new());
    let gen_provider = RwSignal::new(Option::<Uuid>::None);
    let gen_model = RwSignal::new(Option::<String>::None);
    let generating = RwSignal::new(false);

    let import_input = NodeRef::<leptos::html::Input>::new();

    let open_new = Callback::new(move |_: ()| {
        editing_id.set(None);
        editing_is_builtin.set(false);
        slug_touched.set(false);
        name_val.set(String::new());
        slug_val.set(String::new());
        desc_val.set(String::new());
        template_val.set(PropTemplate::Card);
        accent_val.set(PropAccent::Cyan);
        icon_val.set("sparkles".to_string());
        params_val.set(vec![EditableParam {
            id: Uuid::new_v4(),
            name: "title".into(),
            label: "Title".into(),
            description: "Headline shown on the card".into(),
            kind: PropParamKind::Text,
            required: true,
            options_csv: String::new(),
        }]);
        dirty.set(false);
        editor_open.set(true);
    });

    let open_edit = Callback::new(move |prop: Prop| {
        editing_id.set(Some(prop.id));
        editing_is_builtin.set(prop.is_builtin);
        slug_touched.set(true);
        name_val.set(prop.name);
        slug_val.set(prop.slug);
        desc_val.set(prop.description);
        template_val.set(prop.style.template);
        accent_val.set(prop.style.accent);
        icon_val.set(prop.style.icon);
        params_val.set(
            prop.parameters
                .iter()
                .map(EditableParam::from_param)
                .collect(),
        );
        dirty.set(false);
        editor_open.set(true);
    });

    let open_draft = Callback::new(move |draft: PropDraft| {
        editing_id.set(None);
        editing_is_builtin.set(false);
        slug_touched.set(true);
        name_val.set(draft.name);
        slug_val.set(draft.slug);
        desc_val.set(draft.description);
        template_val.set(draft.style.template);
        accent_val.set(draft.style.accent);
        icon_val.set(draft.style.icon);
        params_val.set(
            draft
                .parameters
                .iter()
                .map(EditableParam::from_param)
                .collect(),
        );
        dirty.set(true);
        editor_open.set(true);
    });

    let request_close_editor = {
        let confirm = confirm.clone();
        Callback::new(move |_: ()| {
            if dirty.get_untracked() {
                confirm.discard("Discard unsaved changes to this Prop?", move || {
                    dirty.set(false);
                    editor_open.set(false);
                });
            } else {
                editor_open.set(false);
            }
        })
    };

    let save_prop = {
        let toast = toast.clone();
        Callback::new(move |_: ()| {
            if saving.get_untracked() {
                return;
            }
            let name = name_val.get_untracked().trim().to_string();
            let slug = slug_val.get_untracked().trim().to_string();
            let description = desc_val.get_untracked().trim().to_string();
            if name.is_empty() {
                toast.error("Name is required");
                return;
            }
            if description.is_empty() {
                toast.error("Description is required so the model knows when to use this prop");
                return;
            }
            let parameters: Vec<PropParam> = params_val
                .get_untracked()
                .iter()
                .map(EditableParam::to_param)
                .collect();
            let style = PropStyle {
                template: template_val.get_untracked(),
                accent: accent_val.get_untracked(),
                icon: icon_val.get_untracked(),
            };
            let existing = editing_id.get_untracked();
            saving.set(true);
            let toast = toast.clone();
            leptos::task::spawn_local(async move {
                let res = match existing {
                    Some(id) => update_prop(UpdateProp {
                        id,
                        slug: Some(slug),
                        name: Some(name),
                        description: Some(description),
                        parameters: Some(parameters),
                        style: Some(style),
                    })
                    .await
                    .map(|_| "Prop updated"),
                    None => create_prop(NewProp {
                        slug,
                        name,
                        description,
                        parameters,
                        style,
                    })
                    .await
                    .map(|_| "Prop created"),
                };
                let _ = saving.try_set(false);
                match res {
                    Ok(msg) => {
                        let _ = dirty.try_set(false);
                        let _ = editor_open.try_set(false);
                        let _ = refresh.try_update(|n| *n += 1);
                        toast.success(msg);
                    }
                    Err(e) => toast.error(e.to_string()),
                }
            });
        })
    };

    let on_duplicate = {
        let toast = toast.clone();
        Callback::new(move |id: Uuid| {
            let toast = toast.clone();
            leptos::task::spawn_local(async move {
                match duplicate_prop(id).await {
                    Ok(copy) => {
                        let _ = refresh.try_update(|n| *n += 1);
                        toast.success(format!("Duplicated as \"{}\"", copy.name));
                    }
                    Err(e) => toast.error(format!("Duplicate failed: {e}")),
                }
            });
        })
    };

    let on_delete = {
        let confirm = confirm.clone();
        let toast = toast.clone();
        Callback::new(move |prop: Prop| {
            let toast = toast.clone();
            let name = prop.name.clone();
            let id = prop.id;
            confirm.destructive(
                format!("Delete \"{name}\"?"),
                "This removes the custom Prop from your library and disables it in chats that used it. Existing cards already rendered in past messages stay intact.",
                "Delete prop",
                move || {
                    let toast = toast.clone();
                    let name = name.clone();
                    leptos::task::spawn_local(async move {
                        match delete_prop(id).await {
                            Ok(()) => {
                                let _ = refresh.try_update(|n| *n += 1);
                                toast.success(format!("Deleted \"{name}\""));
                            }
                            Err(e) => toast.error(format!("Delete failed: {e}")),
                        }
                    });
                },
            );
        })
    };

    let on_export = {
        let toast = toast.clone();
        Callback::new(move |prop: Prop| {
            #[cfg(feature = "hydrate")]
            {
                let draft = PropDraft {
                    slug: prop.slug.clone(),
                    name: prop.name.clone(),
                    description: prop.description.clone(),
                    parameters: prop.parameters.clone(),
                    style: prop.style.clone(),
                };
                if let Ok(json) = serde_json::to_string_pretty(&draft) {
                    let filename = format!("{}.prop.json", prop.slug);
                    download_json(&filename, &json);
                    toast.success(format!("Exported {filename}"));
                }
            }
            #[cfg(not(feature = "hydrate"))]
            {
                let _ = (&prop, &toast);
            }
        })
    };

    let run_generate = {
        let toast = toast.clone();
        Callback::new(move |_: ()| {
            if generating.get_untracked() {
                return;
            }
            let idea = gen_prompt.get_untracked().trim().to_string();
            if idea.is_empty() {
                toast.error("Describe the prop you want to build");
                return;
            }
            let (Some(provider_id), Some(model)) =
                (gen_provider.get_untracked(), gen_model.get_untracked())
            else {
                toast.error("Select a model first");
                return;
            };
            generating.set(true);
            let toast = toast.clone();
            leptos::task::spawn_local(async move {
                match generate_prop(idea, provider_id, model).await {
                    Ok(draft) => {
                        let _ = generating.try_set(false);
                        let _ = gen_open.try_set(false);
                        let _ = gen_prompt.try_set(String::new());
                        open_draft.try_run(draft);
                    }
                    Err(e) => {
                        let _ = generating.try_set(false);
                        toast.error(e.to_string());
                    }
                }
            });
        })
    };

    let all_props =
        Signal::derive(move || props_res.get().and_then(|res| res.ok()).unwrap_or_default());
    let filtered_props = Memo::new(move |_| {
        let q = search.get().trim().to_lowercase();
        let active_filter = filter.get();
        all_props
            .get()
            .into_iter()
            .filter(|p| match active_filter {
                PropFilter::All => true,
                PropFilter::Builtin => p.is_builtin,
                PropFilter::Custom => !p.is_builtin,
            })
            .filter(|p| {
                q.is_empty()
                    || p.name.to_lowercase().contains(&q)
                    || p.slug.to_lowercase().contains(&q)
                    || p.description.to_lowercase().contains(&q)
            })
            .collect::<Vec<_>>()
    });

    let live_preview_call = Signal::derive(move || {
        let params: Vec<PropParam> = params_val
            .get()
            .iter()
            .map(EditableParam::to_param)
            .collect();
        sample_prop_call(
            &name_val.get(),
            &slug_val.get(),
            PropStyle {
                template: template_val.get(),
                accent: accent_val.get(),
                icon: icon_val.get(),
            },
            &params,
        )
    });

    let template_str = RwSignal::new(PropTemplate::Card.as_str().to_string());
    let accent_str = RwSignal::new(PropAccent::Cyan.as_str().to_string());
    Effect::new(move |_| {
        template_str.set(template_val.get().as_str().to_string());
    });
    Effect::new(move |_| {
        accent_str.set(accent_val.get().as_str().to_string());
    });

    let template_options = StoredValue::new(
        [
            PropTemplate::Card,
            PropTemplate::Banner,
            PropTemplate::Meters,
            PropTemplate::Terminal,
            PropTemplate::Artifact,
            PropTemplate::Effect,
            PropTemplate::Canvas,
            PropTemplate::Scene,
            PropTemplate::Status,
            PropTemplate::Choices,
            PropTemplate::Dice,
        ]
        .into_iter()
        .map(|t| SelectOption::new(t.as_str(), t.label()))
        .collect::<Vec<_>>(),
    );

    let accent_options = StoredValue::new(
        [
            PropAccent::Cyan,
            PropAccent::Amber,
            PropAccent::Emerald,
            PropAccent::Rose,
            PropAccent::Violet,
            PropAccent::Slate,
        ]
        .into_iter()
        .map(|a| SelectOption::new(a.as_str(), a.label()))
        .collect::<Vec<_>>(),
    );

    let icon_options = StoredValue::new(
        PROP_ICONS
            .iter()
            .map(|(k, label)| SelectOption::new(*k, *label))
            .collect::<Vec<_>>(),
    );

    let kind_options = StoredValue::new(
        [
            PropParamKind::Text,
            PropParamKind::Number,
            PropParamKind::Boolean,
            PropParamKind::Enum,
            PropParamKind::List,
        ]
        .into_iter()
        .map(|k| SelectOption::new(k.as_str(), k.label()))
        .collect::<Vec<_>>(),
    );

    view! {
        <div class="h-full overflow-y-auto scroll-area">
            <div class="mx-auto w-full max-w-6xl px-4 py-6 sm:px-6 sm:py-8 lg:px-8">
                <header class="mb-6 space-y-4 sm:mb-8">
                    <div>
                        <div class="flex items-center gap-2.5">
                            <h1 class="text-2xl font-bold tracking-tight sm:text-3xl">"Props"</h1>
                            <Show when=move || !all_props.with(|l| l.is_empty())>
                                <span class="rounded-full bg-primary/12 px-2.5 py-0.5 text-xs font-semibold text-primary tabular-nums">
                                    {move || all_props.with(|l| l.len())}
                                </span>
                            </Show>
                        </div>
                        <p class="mt-1 text-sm text-muted-foreground">
                            "Immersive visual tools the model can invoke inside chat — toggle them per conversation in the chat header."
                        </p>
                    </div>

                    <input
                        type="file"
                        accept="application/json,.json"
                        class="hidden"
                        aria-label="Import a Prop JSON file"
                        node_ref=import_input
                        on:change={
                            let toast = toast.clone();
                            move |_ev| {
                                #[cfg(feature = "hydrate")]
                                {
                                    let input = _ev.target().unwrap().unchecked_into::<leptos::web_sys::HtmlInputElement>();
                                    if let Some(file) = input.files().and_then(|f| f.get(0)) {
                                        if let Ok(reader) = leptos::web_sys::FileReader::new() {
                                            let r = reader.clone();
                                            let toast = toast.clone();
                                            let onload = leptos::wasm_bindgen::closure::Closure::<dyn FnMut()>::new(move || {
                                                if let Some(text) = r.result().ok().and_then(|v| v.as_string()) {
                                                    match serde_json::from_str::<PropDraft>(&text) {
                                                        Ok(draft) => {
                                                            open_draft.try_run(draft);
                                                        }
                                                        Err(e) => toast.error(format!("Invalid prop JSON: {e}")),
                                                    }
                                                }
                                            });
                                            reader.set_onload(Some(onload.as_ref().unchecked_ref()));
                                            onload.forget();
                                            let _ = reader.read_as_text(&file);
                                        }
                                    }
                                    input.set_value("");
                                }
                                #[cfg(not(feature = "hydrate"))]
                                let _ = &toast;
                            }
                        }
                    />

                    // Balanced toolbar matching CharactersPage: search + filter on left, 2 crisp buttons on right.
                    <div class="flex flex-col gap-2.5 lg:flex-row lg:items-center lg:justify-between">
                        <div class="flex flex-col gap-2.5 sm:flex-row sm:items-center">
                            <div class="relative w-full sm:w-64">
                                <svg xmlns="http://www.w3.org/2000/svg" width="15" height="15" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" class="pointer-events-none absolute left-3.5 top-1/2 -translate-y-1/2 text-muted-foreground" aria-hidden="true"><circle cx="11" cy="11" r="8"/><path d="m21 21-4.3-4.3"/></svg>
                                <input
                                    type="text"
                                    placeholder="Search props…"
                                    aria-label="Search props"
                                    class=format!("{} h-10 pl-9.5 pr-9", INPUT)
                                    prop:value=move || search.get()
                                    on:input=move |ev| {
                                        let el = ev.target().unwrap().unchecked_into::<leptos::web_sys::HtmlInputElement>();
                                        search.set(el.value());
                                    }
                                />
                                <Show when=move || !search.get().is_empty()>
                                    <button
                                        type="button"
                                        class="absolute right-2 top-1/2 inline-flex min-h-7! h-7 w-7 -translate-y-1/2 items-center justify-center rounded-lg text-muted-foreground transition-colors hover:bg-accent hover:text-foreground"
                                        aria-label="Clear search"
                                        on:click=move |_| search.set(String::new())
                                    >
                                        <svg xmlns="http://www.w3.org/2000/svg" width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M18 6 6 18"/><path d="m6 6 12 12"/></svg>
                                    </button>
                                </Show>
                            </div>

                            <div class="flex h-10 w-full items-center rounded-xl border border-border bg-muted/40 p-1 text-xs font-medium sm:inline-flex sm:w-auto">
                                {[(PropFilter::All, "All"), (PropFilter::Builtin, "Built-in"), (PropFilter::Custom, "Custom")]
                                    .into_iter()
                                    .map(|(f, label)| {
                                        view! {
                                            <button
                                                type="button"
                                                class=move || format!(
                                                    "inline-flex min-h-8! h-8 flex-1 items-center justify-center whitespace-nowrap rounded-lg px-3 transition-colors sm:flex-none {}",
                                                    if filter.get() == f {
                                                        "bg-card text-foreground shadow-2xs"
                                                    } else {
                                                        "text-muted-foreground hover:text-foreground"
                                                    }
                                                )
                                                on:click=move |_| filter.set(f)
                                            >
                                                {label}
                                            </button>
                                        }
                                    })
                                    .collect_view()}
                            </div>
                        </div>

                        <div class="grid grid-cols-2 gap-2 sm:flex sm:shrink-0 sm:items-center">
                            <button
                                type="button"
                                class=format!("{} min-h-10 h-10 justify-center whitespace-nowrap px-3.5", BTN_OUTLINE)
                                title="Import a Prop from JSON"
                                on:click=move |_| {
                                    if let Some(input) = import_input.get() {
                                        input.click();
                                    }
                                }
                            >
                                <svg xmlns="http://www.w3.org/2000/svg" width="15" height="15" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M12 3v12"/><path d="m8 11 4 4 4-4"/><path d="M8 5H4a2 2 0 0 0-2 2v10a2 2 0 0 0 2 2h16a2 2 0 0 0 2-2V7a2 2 0 0 0-2-2h-4"/></svg>
                                <span>"Import"<span class="hidden xl:inline">" JSON"</span></span>
                            </button>
                            <button
                                type="button"
                                class=format!("{} min-h-10 h-10 justify-center whitespace-nowrap px-4", BTN_PRIMARY)
                                on:click=move |_| open_new.run(())
                            >
                                <svg xmlns="http://www.w3.org/2000/svg" width="15" height="15" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M5 12h14M12 5v14"/></svg>
                                <span>"New prop"</span>
                            </button>
                        </div>
                    </div>
                </header>

                // Grid
                <div>
                    <Show
                        when=move || props_res.get().is_some()
                        fallback=|| view! {
                            <div class="grid grid-cols-1 gap-4 sm:grid-cols-2 lg:grid-cols-3 xl:grid-cols-4">
                                <div class="h-64 animate-pulse rounded-2xl bg-muted" />
                                <div class="h-64 animate-pulse rounded-2xl bg-muted" />
                                <div class="h-64 animate-pulse rounded-2xl bg-muted" />
                                <div class="h-64 animate-pulse rounded-2xl bg-muted" />
                            </div>
                        }
                    >
                        <Show
                            when=move || !filtered_props.with(|list| list.is_empty())
                            fallback=move || view! {
                                <div class="rounded-3xl border border-dashed border-border bg-card/50 px-6 py-16 text-center">
                                    <p class="text-base font-semibold text-foreground">"No matching Props"</p>
                                    <p class="mt-1 text-sm text-muted-foreground">
                                        "Try clearing your search or create a custom Prop for your world."
                                    </p>
                                </div>
                            }
                        >
                            <div class="grid grid-cols-1 gap-4 sm:grid-cols-2 lg:grid-cols-3 xl:grid-cols-4">
                                <For
                                    each=move || filtered_props.get()
                                    key=|prop: &Prop| (prop.id, prop.updated_at)
                                    let:prop
                                >
                                    {
                                        let p_edit = prop.clone();
                                        let p_export = prop.clone();
                                        let p_del = prop.clone();
                                        let p_preview = prop.clone();
                                        let pid = prop.id;
                                        let is_builtin = prop.is_builtin;
                                        let param_count = prop.parameters.len();
                                        let acc = accent_classes(prop.style.accent);
                                        let is_effect = prop.style.template == PropTemplate::Effect;
                                        let is_canvas = prop.style.template == PropTemplate::Canvas;
                                        view! {
                                            <article class="group relative flex flex-col overflow-hidden rounded-2xl border border-border/80 bg-card text-card-foreground shadow-xs transition-all hover:-translate-y-0.5 hover:border-primary/35 hover:shadow-md">
                                                // Accent-matched top banner (mirrors CharacterCard)
                                                <div class="relative h-14 overflow-hidden sm:h-16">
                                                    <div class=format!("absolute inset-0 bg-gradient-to-br {} opacity-22 dark:opacity-28", acc.gradient) />
                                                    <div class="absolute inset-0 bg-gradient-to-t from-card via-card/25 to-transparent" />
                                                    <div class="absolute right-2.5 top-2.5 flex items-center gap-1">
                                                        <button
                                                            type="button"
                                                            class="inline-flex min-h-8! h-8 w-8 items-center justify-center rounded-lg border border-border/60 bg-card/85 text-muted-foreground shadow-xs backdrop-blur-xs transition-colors hover:bg-accent hover:text-foreground"
                                                            title="Edit prop"
                                                            aria-label="Edit prop"
                                                            on:click=move |_| open_edit.run(p_edit.clone())
                                                        >
                                                            <svg xmlns="http://www.w3.org/2000/svg" width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M11 4H4a2 2 0 0 0-2 2v14a2 2 0 0 0 2 2h14a2 2 0 0 0 2-2v-7"/><path d="M18.5 2.5a2.12 2.12 0 0 1 3 3L12 15l-4 1 1-4Z"/></svg>
                                                        </button>
                                                        <DropdownMenu>
                                                            <DropdownMenuTrigger class="inline-flex min-h-8! h-8 w-8 items-center justify-center rounded-lg border border-border/60 bg-card/85 text-muted-foreground shadow-xs backdrop-blur-xs transition-colors hover:bg-accent hover:text-foreground">
                                                                <span class="sr-only">"More prop actions"</span>
                                                                <svg xmlns="http://www.w3.org/2000/svg" width="15" height="15" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><circle cx="12" cy="12" r="1"/><circle cx="19" cy="12" r="1"/><circle cx="5" cy="12" r="1"/></svg>
                                                            </DropdownMenuTrigger>
                                                            <DropdownMenuContent align=DropdownAlign::End>
                                                                {
                                                                    let p_export = p_export.clone();
                                                                    let p_del = p_del.clone();
                                                                    view! {
                                                                        <DropdownMenuItem on_select=Callback::new(move |_| on_duplicate.run(pid))>
                                                                            <span class="flex items-center gap-2">
                                                                                <svg xmlns="http://www.w3.org/2000/svg" width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><rect width="14" height="14" x="8" y="8" rx="2" ry="2"/><path d="M4 16c-1.1 0-2-.9-2-2V4c0-1.1.9-2 2-2h10c1.1 0 2 .9 2 2"/></svg>
                                                                                "Duplicate"
                                                                            </span>
                                                                        </DropdownMenuItem>
                                                                        <DropdownMenuItem on_select=Callback::new(move |_| on_export.run(p_export.clone()))>
                                                                            <span class="flex items-center gap-2">
                                                                                <svg xmlns="http://www.w3.org/2000/svg" width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M12 15V3"/><path d="m7 10 5 5 5-5"/><path d="M21 15v4a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2v-4"/></svg>
                                                                                "Export JSON"
                                                                            </span>
                                                                        </DropdownMenuItem>
                                                                        {(!is_builtin).then(|| view! {
                                                                            <DropdownMenuSeparator />
                                                                            <DropdownMenuItem
                                                                                class="text-destructive focus:bg-destructive focus:text-destructive-foreground hover:bg-destructive hover:text-destructive-foreground"
                                                                                on_select=Callback::new(move |_| on_delete.run(p_del.clone()))
                                                                            >
                                                                                <span class="flex items-center gap-2">
                                                                                    <svg xmlns="http://www.w3.org/2000/svg" width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M3 6h18"/><path d="M19 6v14c0 1-1 2-2 2H7c-1 0-2-1-2-2V6"/><path d="M8 6V4c0-1 1-2 2-2h4c1 0 2 1 2 2v2"/></svg>
                                                                                    "Delete"
                                                                                </span>
                                                                            </DropdownMenuItem>
                                                                        })}
                                                                    }
                                                                }
                                                            </DropdownMenuContent>
                                                        </DropdownMenu>
                                                    </div>
                                                </div>

                                                <div class="relative flex flex-1 flex-col px-4 pb-4 pt-0">
                                                    // Overlapping gradient icon medallion (mirrors CharacterCard avatar)
                                                    <div class="-mt-8 mb-3 flex items-end justify-between gap-2">
                                                        <div class=format!(
                                                            "flex h-14 w-14 shrink-0 items-center justify-center rounded-2xl bg-gradient-to-br {} text-white shadow-md ring-4 ring-card",
                                                            acc.gradient
                                                        )>
                                                            {prop_icon(&prop.style.icon, 24)}
                                                        </div>
                                                        <span class=format!(
                                                            "mb-0.5 rounded-full border px-2 py-0.5 text-[10px] font-semibold {}",
                                                            if is_builtin {
                                                                acc.badge
                                                            } else {
                                                                "border-border bg-muted/70 text-muted-foreground"
                                                            }
                                                        )>
                                                            {if is_builtin { "Built-in" } else { "Custom" }}
                                                        </span>
                                                    </div>

                                                    <h3 class="truncate text-base font-semibold tracking-tight text-foreground" title=prop.name.clone()>
                                                        {prop.name.clone()}
                                                    </h3>
                                                    <p class="mt-0.5 truncate font-mono text-[11px] font-medium text-primary/85">
                                                        {prop.slug.clone()}
                                                    </p>

                                                    <p class="mt-2.5 line-clamp-3 flex-1 text-xs leading-relaxed text-muted-foreground">
                                                        {prop.description.clone()}
                                                    </p>

                                                    <div class="mt-3 flex flex-wrap items-center gap-1.5 text-[11px]">
                                                        <span class="rounded-lg border border-border/80 bg-muted/45 px-2 py-0.5 font-medium text-foreground/85">
                                                            {prop.style.template.label()}
                                                        </span>
                                                        <span class="rounded-lg border border-border/80 bg-muted/45 px-2 py-0.5 text-muted-foreground">
                                                            {if param_count == 1 {
                                                                "1 field".to_string()
                                                            } else {
                                                                format!("{param_count} fields")
                                                            }}
                                                        </span>
                                                    </div>

                                                    <div class="mt-4">
                                                        <button
                                                            type="button"
                                                            class="inline-flex min-h-9! h-9 w-full items-center justify-center gap-1.5 rounded-xl border border-input bg-background px-3 text-xs font-semibold text-foreground shadow-2xs transition-all hover:border-primary/45 hover:bg-primary/10 hover:text-primary active:scale-[0.98]"
                                                            on:click=move |_| {
                                                                preview_prop.set(Some(p_preview.clone()));
                                                                preview_open.set(true);
                                                            }
                                                        >
                                                            {if is_effect {
                                                                view! {
                                                                    {prop_icon("zap", 14)}
                                                                    <span>"Try effects"</span>
                                                                }.into_any()
                                                            } else if is_canvas {
                                                                view! {
                                                                    {prop_icon("palette", 14)}
                                                                    <span>"Watch demo"</span>
                                                                }.into_any()
                                                            } else {
                                                                view! {
                                                                    {prop_icon("eye", 14)}
                                                                    <span>"Preview card"</span>
                                                                }.into_any()
                                                            }}
                                                        </button>
                                                    </div>
                                                </div>
                                            </article>
                                        }
                                    }
                                </For>
                            </div>
                        </Show>
                    </Show>
                </div>
            </div>

            // Interactive Live Preview Showcase Modal
            <Modal
                open=preview_open
                label=Signal::derive(move || {
                    preview_prop
                        .get()
                        .map(|p| format!("{} preview", p.name))
                        .unwrap_or_else(|| "Prop preview".to_string())
                })
                class="max-w-lg p-5 sm:p-6"
                compact=true
            >
                {move || preview_prop.get().map(|prop| {
                    let is_effect = prop.style.template == PropTemplate::Effect;
                    let sample = sample_prop_call(&prop.name, &prop.slug, prop.style.clone(), &prop.parameters);
                    let prop_for_edit = prop.clone();
                    let bus = use_stage_effects();
                    let demos = [
                        ("confetti", "Confetti"),
                        ("hearts", "Hearts"),
                        ("bloodbath", "Bloodbath"),
                        ("shake", "Shake"),
                        ("flash", "Lightning"),
                        ("sparks", "Sparks"),
                        ("snow", "Snow"),
                        ("rain", "Rain"),
                        ("vibrate", "Vibrate"),
                    ];
                    view! {
                        <div class="flex items-start justify-between gap-3">
                            <div class="min-w-0">
                                <h2 class="truncate text-base font-bold tracking-tight">{prop.name.clone()}</h2>
                                <p class="mt-0.5 font-mono text-[11px] text-muted-foreground">{prop.slug.clone()}</p>
                            </div>
                            <button
                                type="button"
                                class="-mr-1.5 -mt-1.5 inline-flex min-h-8! h-8 w-8 shrink-0 items-center justify-center rounded-xl text-muted-foreground hover:bg-accent hover:text-foreground"
                                aria-label="Close"
                                on:click=move |_| preview_open.set(false)
                            >
                                <svg xmlns="http://www.w3.org/2000/svg" width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M18 6 6 18"/><path d="m6 6 12 12"/></svg>
                            </button>
                        </div>

                        <div class="mt-4">
                            <PropCard call=sample />
                        </div>

                        {is_effect.then(|| view! {
                            <div class="mt-4 rounded-2xl border border-border/80 bg-muted/35 p-3">
                                <p class="mb-2 text-[10px] font-bold uppercase tracking-wider text-muted-foreground">
                                    "Test all stage effects & haptics"
                                </p>
                                <div class="grid grid-cols-3 gap-1.5">
                                    {demos.into_iter().map(|(fx, label)| view! {
                                        <button
                                            type="button"
                                            class="inline-flex min-h-9! h-9 items-center justify-center rounded-xl border border-border/80 bg-card px-2 text-xs font-medium text-foreground shadow-2xs transition-all hover:border-primary/45 hover:bg-primary/10 hover:text-primary active:scale-[0.97]"
                                            on:click=move |_| {
                                                if let Some(bus) = bus {
                                                    bus.trigger(fx, "medium", true);
                                                }
                                            }
                                        >
                                            {label}
                                        </button>
                                    }).collect_view()}
                                </div>
                            </div>
                        })}

                        <div class="mt-5 flex items-center justify-end gap-2">
                            <button
                                type="button"
                                class=format!("{} min-h-9! h-9", BTN_OUTLINE)
                                on:click=move |_| {
                                    preview_open.set(false);
                                    open_edit.run(prop_for_edit.clone());
                                }
                            >
                                "Edit prop"
                            </button>
                            <button
                                type="button"
                                class=format!("{} min-h-9! h-9", BTN_PRIMARY)
                                on:click=move |_| preview_open.set(false)
                            >
                                "Done"
                            </button>
                        </div>
                    }
                })}
            </Modal>

            // Create / Edit Prop Modal with Live Preview
            <Modal
                open=editor_open
                label=Signal::derive(move || {
                    if editing_id.get().is_some() {
                        "Edit Prop".to_string()
                    } else {
                        "New Prop".to_string()
                    }
                })
                class="max-w-2xl p-5 sm:p-6"
                on_close=request_close_editor
            >
                <div class="flex items-start justify-between gap-3">
                    <div>
                        <h2 class="text-lg font-bold tracking-tight">
                            {move || if editing_id.get().is_some() { "Edit Prop" } else { "New Prop" }}
                        </h2>
                        <p class="mt-0.5 text-xs text-muted-foreground">
                            "Define what the model passes and how it renders inside the chat window."
                        </p>
                    </div>
                    <button
                        type="button"
                        class="-mr-1.5 -mt-1.5 inline-flex h-9 w-9 items-center justify-center rounded-xl text-muted-foreground hover:bg-accent hover:text-foreground"
                        aria-label="Close"
                        on:click=move |_| request_close_editor.run(())
                    >
                        <svg xmlns="http://www.w3.org/2000/svg" width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M18 6 6 18"/><path d="m6 6 12 12"/></svg>
                    </button>
                </div>

                // Draft with AI banner inside Create modal (mirrors CharactersPage)
                <Show when=move || editing_id.get().is_none()>
                    <button
                        type="button"
                        class="mt-4 inline-flex w-full items-center justify-center gap-2 rounded-xl border border-primary/30 bg-primary/8 px-4 py-2.5 text-xs font-semibold text-primary transition-colors hover:bg-primary/14 focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring"
                        on:click=move |_| {
                            editor_open.set(false);
                            gen_open.set(true);
                        }
                    >
                        {prop_icon("sparkles", 15)}
                        "Draft prop with AI"
                    </button>
                </Show>

                // Live preview
                <div class="mt-4 rounded-2xl border border-dashed border-border bg-muted/25 p-3.5">
                    <p class="mb-2 text-[10px] font-semibold uppercase tracking-widest text-muted-foreground">"Live chat preview"</p>
                    {move || view! { <PropCard call=live_preview_call.get() /> }}
                </div>

                <div class="mt-4 space-y-4">
                    <div class="grid gap-3 sm:grid-cols-2">
                        <div>
                            <label class="mb-1 block text-xs font-semibold text-foreground">"Display name"</label>
                            <input
                                type="text"
                                placeholder="e.g. Tavern Bounty"
                                class=INPUT
                                prop:value=move || name_val.get()
                                on:input=move |ev| {
                                    let val = ev.target().unwrap().unchecked_into::<leptos::web_sys::HtmlInputElement>().value();
                                    name_val.set(val.clone());
                                    if !slug_touched.get_untracked() && !editing_is_builtin.get_untracked() {
                                        slug_val.set(slugify(&val));
                                    }
                                    dirty.set(true);
                                }
                            />
                        </div>
                        <div>
                            <label class="mb-1 block text-xs font-semibold text-foreground">"Tool slug"</label>
                            <input
                                type="text"
                                placeholder="e.g. tavern_bounty"
                                class=format!("{} font-mono", INPUT)
                                disabled=move || editing_is_builtin.get()
                                prop:value=move || slug_val.get()
                                on:input=move |ev| {
                                    let val = ev.target().unwrap().unchecked_into::<leptos::web_sys::HtmlInputElement>().value();
                                    slug_touched.set(true);
                                    slug_val.set(val);
                                    dirty.set(true);
                                }
                            />
                        </div>
                    </div>

                    <div>
                        <label class="mb-1 block text-xs font-semibold text-foreground">"Model instructions (when to invoke)"</label>
                        <textarea
                            rows="2"
                            placeholder="Explain clearly when the AI should trigger this visual prop…"
                            class=TEXTAREA
                            prop:value=move || desc_val.get()
                            on:input=move |ev| {
                                let val = ev.target().unwrap().unchecked_into::<leptos::web_sys::HtmlTextAreaElement>().value();
                                desc_val.set(val);
                                dirty.set(true);
                            }
                        />
                    </div>

                    <div class="grid gap-3 sm:grid-cols-3">
                        <div>
                            <label class="mb-1 block text-xs font-semibold text-foreground">"Visual template"</label>
                            <Select
                                options=template_options.get_value()
                                value=template_str
                                on_change=Callback::new(move |v: String| {
                                    template_val.set(PropTemplate::parse(&v));
                                    dirty.set(true);
                                })
                            />
                        </div>
                        <div>
                            <label class="mb-1 block text-xs font-semibold text-foreground">"Accent color"</label>
                            <Select
                                options=accent_options.get_value()
                                value=accent_str
                                on_change=Callback::new(move |v: String| {
                                    accent_val.set(PropAccent::parse(&v));
                                    dirty.set(true);
                                })
                            />
                        </div>
                        <div>
                            <label class="mb-1 block text-xs font-semibold text-foreground">"Icon"</label>
                            <Select
                                options=icon_options.get_value()
                                value=icon_val
                                on_change=Callback::new(move |_v: String| {
                                    dirty.set(true);
                                })
                            />
                        </div>
                    </div>

                    // Parameter builder
                    <div>
                        <div class="mb-2 flex items-center justify-between">
                            <label class="text-xs font-semibold text-foreground">"Parameters"</label>
                            <button
                                type="button"
                                class="inline-flex h-7 items-center gap-1 rounded-lg border border-input bg-background px-2.5 text-[11px] font-medium hover:bg-accent"
                                on:click=move |_| {
                                    params_val.update(|list| {
                                        list.push(EditableParam {
                                            id: Uuid::new_v4(),
                                            name: format!("field_{}", list.len() + 1),
                                            label: format!("Field {}", list.len() + 1),
                                            description: String::new(),
                                            kind: PropParamKind::Text,
                                            required: false,
                                            options_csv: String::new(),
                                        });
                                    });
                                    dirty.set(true);
                                }
                            >
                                "+ Add field"
                            </button>
                        </div>

                        <div class="space-y-2.5">
                            <For
                                each=move || params_val.get()
                                key=|p: &EditableParam| p.id
                                let:param
                            >
                                {
                                    let pid = param.id;
                                    let kind_sig = RwSignal::new(param.kind.as_str().to_string());
                                    let kind_opts = kind_options.get_value();
                                    let is_enum = Signal::derive(move || {
                                        params_val.with(|list| {
                                            list.iter()
                                                .find(|p| p.id == pid)
                                                .is_some_and(|p| p.kind == PropParamKind::Enum)
                                        })
                                    });
                                    view! {
                                        <div class="rounded-xl border border-border bg-muted/25 p-3 space-y-2">
                                            <div class="grid gap-2 sm:grid-cols-3">
                                                <input
                                                    type="text"
                                                    placeholder="field_name"
                                                    class=format!("{} h-9 font-mono text-xs", INPUT)
                                                    prop:value=move || {
                                                        params_val.with(|l| l.iter().find(|p| p.id == pid).map(|p| p.name.clone()).unwrap_or_default())
                                                    }
                                                    on:input=move |ev| {
                                                        let val = ev.target().unwrap().unchecked_into::<leptos::web_sys::HtmlInputElement>().value();
                                                        params_val.update(|l| {
                                                            if let Some(p) = l.iter_mut().find(|p| p.id == pid) {
                                                                p.name = val;
                                                            }
                                                        });
                                                        dirty.set(true);
                                                    }
                                                />
                                                <input
                                                    type="text"
                                                    placeholder="Display label"
                                                    class=format!("{} h-9 text-xs", INPUT)
                                                    prop:value=move || {
                                                        params_val.with(|l| l.iter().find(|p| p.id == pid).map(|p| p.label.clone()).unwrap_or_default())
                                                    }
                                                    on:input=move |ev| {
                                                        let val = ev.target().unwrap().unchecked_into::<leptos::web_sys::HtmlInputElement>().value();
                                                        params_val.update(|l| {
                                                            if let Some(p) = l.iter_mut().find(|p| p.id == pid) {
                                                                p.label = val;
                                                            }
                                                        });
                                                        dirty.set(true);
                                                    }
                                                />
                                                <Select
                                                    options=kind_opts
                                                    value=kind_sig
                                                    on_change=Callback::new(move |v: String| {
                                                        params_val.update(|l| {
                                                            if let Some(p) = l.iter_mut().find(|p| p.id == pid) {
                                                                p.kind = PropParamKind::parse(&v);
                                                            }
                                                        });
                                                        dirty.set(true);
                                                    })
                                                />
                                            </div>
                                            <div class="flex flex-wrap items-center gap-2">
                                                <input
                                                    type="text"
                                                    placeholder="Hint for the model (e.g. Short summary of the bounty)"
                                                    class=format!("{} h-9 flex-1 min-w-[180px] text-xs", INPUT)
                                                    prop:value=move || {
                                                        params_val.with(|l| l.iter().find(|p| p.id == pid).map(|p| p.description.clone()).unwrap_or_default())
                                                    }
                                                    on:input=move |ev| {
                                                        let val = ev.target().unwrap().unchecked_into::<leptos::web_sys::HtmlInputElement>().value();
                                                        params_val.update(|l| {
                                                            if let Some(p) = l.iter_mut().find(|p| p.id == pid) {
                                                                p.description = val;
                                                            }
                                                        });
                                                        dirty.set(true);
                                                    }
                                                />
                                                <label class="inline-flex items-center gap-1.5 text-xs text-muted-foreground cursor-pointer select-none">
                                                    <input
                                                        type="checkbox"
                                                        prop:checked=move || {
                                                            params_val.with(|l| l.iter().find(|p| p.id == pid).is_some_and(|p| p.required))
                                                        }
                                                        on:change=move |ev| {
                                                            let checked = ev.target().unwrap().unchecked_into::<leptos::web_sys::HtmlInputElement>().checked();
                                                            params_val.update(|l| {
                                                                if let Some(p) = l.iter_mut().find(|p| p.id == pid) {
                                                                    p.required = checked;
                                                                }
                                                            });
                                                            dirty.set(true);
                                                        }
                                                    />
                                                    "Required"
                                                </label>
                                                <button
                                                    type="button"
                                                    class=format!("{} h-8 px-2 text-xs", BTN_DESTRUCTIVE)
                                                    aria-label="Remove parameter"
                                                    on:click=move |_| {
                                                        params_val.update(|l| l.retain(|p| p.id != pid));
                                                        dirty.set(true);
                                                    }
                                                >
                                                    "Remove"
                                                </button>
                                            </div>
                                            <Show when=move || is_enum.get()>
                                                <input
                                                    type="text"
                                                    placeholder="Comma-separated choices (e.g. calm, tense, eerie)"
                                                    class=format!("{} h-9 text-xs", INPUT)
                                                    prop:value=move || {
                                                        params_val.with(|l| l.iter().find(|p| p.id == pid).map(|p| p.options_csv.clone()).unwrap_or_default())
                                                    }
                                                    on:input=move |ev| {
                                                        let val = ev.target().unwrap().unchecked_into::<leptos::web_sys::HtmlInputElement>().value();
                                                        params_val.update(|l| {
                                                            if let Some(p) = l.iter_mut().find(|p| p.id == pid) {
                                                                p.options_csv = val;
                                                            }
                                                        });
                                                        dirty.set(true);
                                                    }
                                                />
                                            </Show>
                                        </div>
                                    }
                                }
                            </For>
                        </div>
                    </div>
                </div>

                <div class="mt-6 flex flex-col-reverse gap-2 border-t border-border/80 pt-4 sm:flex-row sm:justify-end">
                    <button
                        type="button"
                        class=format!("{} min-h-10", BTN_OUTLINE)
                        on:click=move |_| request_close_editor.run(())
                    >
                        "Cancel"
                    </button>
                    <button
                        type="button"
                        class=format!("{} min-h-10", BTN_PRIMARY)
                        disabled=move || saving.get()
                        on:click=move |_| save_prop.run(())
                    >
                        {move || if saving.get() { "Saving…" } else { "Save prop" }}
                    </button>
                </div>
            </Modal>

            // AI Prop Generator Modal
            <Modal
                open=gen_open
                label="Generate Prop with AI"
                class="max-w-lg p-5 sm:p-6"
                compact=true
            >
                <div class="flex items-start justify-between gap-3">
                    <div>
                        <h2 class="text-lg font-bold tracking-tight">"Generate a Prop with AI"</h2>
                        <p class="mt-0.5 text-xs text-muted-foreground">
                            "Describe an immersive visual card or game mechanic — you'll review and preview it before saving."
                        </p>
                    </div>
                    <button
                        type="button"
                        class="-mr-1.5 -mt-1.5 inline-flex h-8 w-8 items-center justify-center rounded-xl text-muted-foreground hover:bg-accent hover:text-foreground"
                        aria-label="Close"
                        on:click=move |_| gen_open.set(false)
                    >
                        <svg xmlns="http://www.w3.org/2000/svg" width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M18 6 6 18"/><path d="m6 6 12 12"/></svg>
                    </button>
                </div>

                <div class="mt-4 space-y-3">
                    <div>
                        <label class="mb-1 block text-xs font-semibold text-foreground">"Model"</label>
                        <ModelSelector
                            selected_provider=gen_provider
                            selected_model=gen_model
                            preferred_model=preferred_model
                        />
                    </div>
                    <div>
                        <label class="mb-1 block text-xs font-semibold text-foreground">"Describe your Prop"</label>
                        <textarea
                            rows="4"
                            placeholder="e.g. A cyberpunk netrunner hack readout with target system, signal strength meter, ICE threat level, and extracted files"
                            class=TEXTAREA
                            prop:value=move || gen_prompt.get()
                            on:input=move |ev| {
                                let val = ev.target().unwrap().unchecked_into::<leptos::web_sys::HtmlTextAreaElement>().value();
                                gen_prompt.set(val);
                            }
                        />
                    </div>
                </div>

                <div class="mt-5 flex flex-col-reverse gap-2 sm:flex-row sm:justify-end">
                    <button
                        type="button"
                        class=format!("{} min-h-10", BTN_OUTLINE)
                        on:click=move |_| gen_open.set(false)
                    >
                        "Cancel"
                    </button>
                    <button
                        type="button"
                        class=format!("{} min-h-10", BTN_PRIMARY)
                        disabled=move || generating.get() || gen_model.get().is_none()
                        on:click=move |_| run_generate.run(())
                    >
                        {prop_icon("sparkles", 15)}
                        {move || if generating.get() { "Generating…" } else { "Generate draft" }}
                    </button>
                </div>
            </Modal>
        </div>
    }
}

#[cfg(feature = "hydrate")]
fn download_json(filename: &str, contents: &str) {
    use leptos::wasm_bindgen::JsValue;
    let parts = js_sys::Array::of1(&JsValue::from_str(contents));
    let opts = leptos::web_sys::BlobPropertyBag::new();
    opts.set_type("application/json;charset=utf-8");
    if let Ok(blob) = leptos::web_sys::Blob::new_with_str_sequence_and_options(&parts, &opts) {
        if let Ok(url) = leptos::web_sys::Url::create_object_url_with_blob(&blob) {
            if let Some(doc) = leptos::web_sys::window().and_then(|w| w.document()) {
                if let Ok(el) = doc.create_element("a") {
                    let _ = el.set_attribute("href", &url);
                    let _ = el.set_attribute("download", filename);
                    if let Some(html) = el.dyn_ref::<leptos::web_sys::HtmlElement>() {
                        html.click();
                    }
                }
            }
            let _ = leptos::web_sys::Url::revoke_object_url(&url);
        }
    }
}
