use crate::components::avatar::{gradient as avatar_gradient, initial};
use crate::components::chat::model_selector::ModelSelector;
use crate::components::chat::props_picker::PropsPicker;
use crate::components::ui::classes::{BTN_OUTLINE, BTN_PRIMARY};
use crate::components::ui::modal::Modal;
use crate::components::ui::toast::use_toast;
use crate::models::character::Character;
use crate::server::chat::create_chat_session;
use leptos::prelude::*;
use uuid::Uuid;

#[component]
pub fn ChatHeader(
    session_id: Uuid,
    #[prop(into)] character: Signal<Option<Character>>,
    selected_provider: RwSignal<Option<Uuid>>,
    selected_model: RwSignal<Option<String>>,
    enabled_prop_ids: RwSignal<Vec<Uuid>>,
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
                    starting_new.set(false);
                    info_open.set(false);
                    navigate(format!("/chat/{}", session.id).as_str(), Default::default());
                }
                Err(e) => {
                    starting_new.set(false);
                    toast.error(format!("Couldn't start chat: {e}"));
                }
            }
        });
    });

    let avatar = move || {
        let name = char_name();
        match character.get().and_then(|c| c.avatar_path) {
            Some(rel) => view! {
                <img
                    src=format!("/{rel}")
                    alt=""
                    class="h-9 w-9 shrink-0 rounded-full object-cover ring-1 ring-border/70 shadow-xs"
                />
            }
            .into_any(),
            None => view! {
                <div class=format!(
                    "flex h-9 w-9 shrink-0 items-center justify-center rounded-full \
                     bg-gradient-to-br {} text-xs font-semibold text-white shadow-xs",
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
                    border-b border-border/80 bg-background/85 px-2 pt-safe backdrop-blur-md sm:px-4">
            <div class="flex min-w-0 flex-1 items-center gap-1.5 sm:gap-2.5">
                {sidebar.map(|s| {
                    let open = s.open;
                    view! {
                        <button
                            type="button"
                            class="inline-flex h-10 w-10 shrink-0 items-center justify-center rounded-xl \
                                   text-foreground transition-colors hover:bg-accent lg:hidden"
                            aria-label="Open menu"
                            on:click=move |_| open.set(true)
                        >
                            <svg xmlns="http://www.w3.org/2000/svg" width="20" height="20" viewBox="0 0 24 24"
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
                    class="flex min-w-0 items-center gap-2.5 rounded-xl px-1.5 py-1 text-left transition-colors hover:bg-accent/70 focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring"
                    title="View character details"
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
                        <div class="flex items-center gap-1.5">
                            <p class="truncate text-sm font-semibold leading-tight text-foreground">{char_name}</p>
                            <Show when=move || is_generating.get()>
                                <span class="hidden shrink-0 rounded-full bg-primary/12 px-1.5 py-0.5 text-[10px] font-medium text-primary sm:inline-flex">
                                    "Replying"
                                </span>
                            </Show>
                        </div>
                        {move || char_role().filter(|r| !r.trim().is_empty()).map(|role| view! {
                            <p class="hidden truncate text-xs text-muted-foreground min-[420px]:block">{role}</p>
                        })}
                    </div>
                </button>
            </div>

            <div class="flex min-w-0 max-w-[58vw] shrink-0 items-center gap-1 sm:max-w-none sm:gap-2">
                <PropsPicker
                    session_id=session_id
                    enabled_prop_ids=enabled_prop_ids
                />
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
