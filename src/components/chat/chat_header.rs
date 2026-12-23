use crate::components::avatar::{gradient as avatar_gradient, initial};
use crate::components::chat::model_selector::ModelSelector;
use crate::components::ui::classes::{BTN_OUTLINE, BTN_PRIMARY};
use crate::components::ui::modal::Modal;
use crate::components::ui::toast::use_toast;
use crate::models::character::Character;
use crate::server::chat::create_chat_session;
use leptos::prelude::*;
use uuid::Uuid;

#[component]
pub fn ChatHeader(
    #[prop(into)] character: Signal<Option<Character>>,
    selected_provider: RwSignal<Option<Uuid>>,
    selected_model: RwSignal<Option<String>>,
    #[prop(optional, into)] preferred_model: MaybeProp<String>,
    #[prop(optional)] is_generating: Signal<bool>,
    #[prop(optional)] has_any_provider: Option<RwSignal<Option<bool>>>,
) -> impl IntoView {
    let toast = use_toast();
    let info_open = RwSignal::new(false);
    let starting_new = RwSignal::new(false);

    let char_name = move || character.get().map(|c| c.name).unwrap_or_default();
    let char_role = move || character.get().and_then(|c| c.role);

    // Open the app sidebar drawer on mobile (context provided by MainLayout).
    let sidebar = use_context::<crate::components::layout::SidebarState>();

    let navigate = leptos_router::hooks::use_navigate();
    let start_new_chat = Callback::new(move |_: ()| {
        let Some(c) = character.get_untracked() else {
            return;
        };
        if starting_new.get_untracked() {
            return;
        }
        starting_new.set(true);
        let toast = toast.clone();
        let navigate = navigate.clone();
        leptos::task::spawn_local(async move {
            match create_chat_session(c.id).await {
                Ok(session) => {
                    let _ = starting_new.try_set(false);
                    let _ = info_open.try_set(false);
                    navigate(format!("/chat/{}", session.id).as_str(), Default::default());
                }
                Err(e) => {
                    let _ = starting_new.try_set(false);
                    toast.error(format!("Couldn't start chat: {e}"));
                }
            }
        });
    });

    let avatar = move || {
        let name = char_name();
        let ring = if is_generating.get() {
            "ring-2 ring-primary/50"
        } else {
            "ring-1 ring-border/70"
        };
        match character.get().and_then(|c| c.avatar_path) {
            Some(rel) => view! {
                <img
                    src=format!("/{rel}")
                    alt=""
                    class=format!("h-8 w-8 shrink-0 rounded-full object-cover shadow-xs transition-all sm:h-9 sm:w-9 {ring}")
                />
            }
            .into_any(),
            None => view! {
                <div class=format!(
                    "flex h-8 w-8 shrink-0 items-center justify-center rounded-full \
                     bg-gradient-to-br {} text-xs font-semibold text-white shadow-xs transition-all sm:h-9 sm:w-9 {ring}",
                    avatar_gradient(&name)
                )>
                    {initial(&name)}
                </div>
            }
            .into_any(),
        }
    };

    view! {
        <header class="sticky top-0 z-30 flex min-h-14 shrink-0 items-center justify-between gap-2 \
                    border-b border-border/50 bg-background/80 px-2.5 pt-safe backdrop-blur-xl sm:px-5">
            <div class="flex min-w-0 flex-1 items-center gap-1.5 sm:gap-2">
                {sidebar.map(|s| {
                    let open = s.open;
                    view! {
                        <button
                            type="button"
                            class="inline-flex h-9 w-9 shrink-0 items-center justify-center rounded-full \
                                   text-muted-foreground transition-colors hover:bg-accent hover:text-foreground lg:hidden"
                            aria-label="Open menu"
                            on:click=move |_| open.set(true)
                        >
                            <svg xmlns="http://www.w3.org/2000/svg" width="19" height="19" viewBox="0 0 24 24"
                                 fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round"
                                 stroke-linejoin="round" aria-hidden="true">
                                <line x1="4" x2="20" y1="6" y2="6"/>
                                <line x1="4" x2="20" y1="12" y2="12"/>
                                <line x1="4" x2="20" y1="18" y2="18"/>
                            </svg>
                        </button>
                    }
                })}

                <button
                    type="button"
                    class="group flex min-w-0 items-center gap-2.5 rounded-2xl py-1 pl-1 pr-2.5 text-left transition-colors hover:bg-accent/65 focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring"
                    title="Character details & persona"
                    on:click=move |_| {
                        if character.get_untracked().is_some() {
                            info_open.set(true);
                        }
                    }
                >
                    <div class="relative shrink-0">
                        {avatar}
                        <Show when=move || is_generating.get()>
                            <span
                                class="absolute -bottom-0.5 -right-0.5 flex h-3 w-3 items-center justify-center rounded-full bg-background"
                                aria-hidden="true"
                            >
                                <span class="h-2 w-2 animate-pulse rounded-full bg-primary" />
                            </span>
                        </Show>
                    </div>
                    <div class="min-w-0">
                        <div class="flex items-center gap-1">
                            <p class="truncate text-sm font-semibold leading-tight tracking-tight text-foreground">{char_name}</p>
                            <svg
                                xmlns="http://www.w3.org/2000/svg"
                                width="13"
                                height="13"
                                viewBox="0 0 24 24"
                                fill="none"
                                stroke="currentColor"
                                stroke-width="2.2"
                                stroke-linecap="round"
                                stroke-linejoin="round"
                                class="shrink-0 text-muted-foreground/55 transition-colors group-hover:text-foreground"
                                aria-hidden="true"
                            >
                                <path d="m6 9 6 6 6-6"/>
                            </svg>
                        </div>
                        <Show
                            when=move || is_generating.get()
                            fallback=move || {
                                char_role().filter(|r| !r.trim().is_empty()).map(|role| view! {
                                    <p class="hidden truncate text-[11px] leading-tight text-muted-foreground min-[420px]:block">{role}</p>
                                })
                            }
                        >
                            <p class="flex items-center gap-1 text-[11px] font-medium leading-tight text-primary">
                                <span>"Writing"</span>
                                <span class="inline-flex gap-0.5" aria-hidden="true">
                                    <span class="h-1 w-1 animate-bounce rounded-full bg-primary [animation-delay:0ms]" />
                                    <span class="h-1 w-1 animate-bounce rounded-full bg-primary [animation-delay:120ms]" />
                                    <span class="h-1 w-1 animate-bounce rounded-full bg-primary [animation-delay:240ms]" />
                                </span>
                            </p>
                        </Show>
                    </div>
                </button>
            </div>

            <div class="flex min-w-0 shrink-0 items-center gap-1.5 sm:gap-2">
                {match has_any_provider {
                    Some(sig) => view! {
                        <ModelSelector
                            selected_provider=selected_provider
                            selected_model=selected_model
                            preferred_model=preferred_model
                            has_any_provider=sig
                        />
                    }.into_any(),
                    None => view! {
                        <ModelSelector
                            selected_provider=selected_provider
                            selected_model=selected_model
                            preferred_model=preferred_model
                        />
                    }.into_any(),
                }}

                <Show when=move || character.get().is_some()>
                    <button
                        type="button"
                        class="hidden h-9 w-9 shrink-0 items-center justify-center rounded-full border border-border/70 \
                               bg-card/85 text-muted-foreground shadow-xs backdrop-blur-sm transition-all \
                               hover:border-border hover:bg-accent/70 hover:text-foreground disabled:opacity-50 \
                               focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring sm:inline-flex"
                        title=move || format!("Start a new chat with {}", char_name())
                        aria-label="Start new chat"
                        disabled=move || starting_new.get()
                        on:click=move |_| start_new_chat.run(())
                    >
                        <Show
                            when=move || starting_new.get()
                            fallback=|| view! {
                                <svg xmlns="http://www.w3.org/2000/svg" width="15" height="15" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
                                    <path d="M12 3H5a2 2 0 0 0-2 2v14a2 2 0 0 0 2 2h14a2 2 0 0 0 2-2v-7"/>
                                    <path d="M18.375 2.625a1 1 0 0 1 3 3l-9.013 9.014a2 2 0 0 1-.853.505l-2.873.84a.5.5 0 0 1-.62-.62l.84-2.873a2 2 0 0 1 .506-.852z"/>
                                </svg>
                            }
                        >
                            <svg class="h-4 w-4 animate-spin" xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.2" aria-hidden="true">
                                <path d="M21 12a9 9 0 1 1-6.219-8.56"/>
                            </svg>
                        </Show>
                    </button>
                </Show>
            </div>

            // Character info modal
            <Modal
                open=info_open
                label=Signal::derive(move || {
                    character
                        .get()
                        .map(|c| format!("About {}", c.name))
                        .unwrap_or_else(|| "Character details".to_string())
                })
                class="max-w-md p-5 sm:p-6"
                compact=true
            >
                {move || character.get().map(|c| {
                    let grad = avatar_gradient(&c.name);
                    let init = initial(&c.name);
                    let avatar_url = c.avatar_path.clone().map(|p| format!("/{p}"));
                    view! {
                        <div class="flex items-start justify-between gap-3">
                            <div class="flex items-center gap-3.5 min-w-0">
                                {match avatar_url {
                                    Some(url) => view! {
                                        <img src=url alt="" class="h-14 w-14 shrink-0 rounded-2xl object-cover shadow-sm ring-1 ring-border" />
                                    }.into_any(),
                                    None => view! {
                                        <div class=format!("flex h-14 w-14 shrink-0 items-center justify-center rounded-2xl bg-gradient-to-br {} text-xl font-bold text-white shadow-sm", grad)>
                                            {init}
                                        </div>
                                    }.into_any(),
                                }}
                                <div class="min-w-0">
                                    <h2 class="truncate text-lg font-bold tracking-tight">{c.name.clone()}</h2>
                                    {c.role.clone().filter(|r| !r.trim().is_empty()).map(|role| view! {
                                        <p class="mt-0.5 text-sm text-muted-foreground">{role}</p>
                                    })}
                                </div>
                            </div>
                            <button
                                type="button"
                                class="-mr-1.5 -mt-1.5 inline-flex h-9 w-9 shrink-0 items-center justify-center rounded-xl text-muted-foreground transition-colors hover:bg-accent hover:text-foreground"
                                aria-label="Close"
                                on:click=move |_| info_open.set(false)
                            >
                                <svg xmlns="http://www.w3.org/2000/svg" width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M18 6 6 18"/><path d="m6 6 12 12"/></svg>
                            </button>
                        </div>

                        {c.personality.clone().filter(|p| !p.trim().is_empty()).map(|personality| view! {
                            <div class="mt-4 rounded-xl border border-border/80 bg-muted/40 p-3.5">
                                <p class="text-[11px] font-semibold uppercase tracking-wider text-muted-foreground">"Personality"</p>
                                <p class="mt-1.5 whitespace-pre-wrap text-sm leading-relaxed text-foreground/90">{personality}</p>
                            </div>
                        })}

                        <div class="mt-5 flex flex-col-reverse gap-2 sm:flex-row sm:justify-end">
                            <button
                                type="button"
                                class=format!("{} min-h-10 w-full sm:w-auto", BTN_OUTLINE)
                                on:click=move |_| info_open.set(false)
                            >
                                "Close"
                            </button>
                            <button
                                type="button"
                                class=format!("{} min-h-10 w-full sm:w-auto", BTN_PRIMARY)
                                disabled=move || starting_new.get()
                                on:click=move |_| start_new_chat.run(())
                            >
                                <svg xmlns="http://www.w3.org/2000/svg" width="15" height="15" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M5 12h14M12 5v14"/></svg>
                                {move || if starting_new.get() { "Starting…" } else { "New chat" }}
                            </button>
                        </div>
                    }
                })}
            </Modal>
        </header>
    }
}
