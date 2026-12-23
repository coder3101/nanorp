use crate::components::avatar::{gradient as avatar_gradient, initial};
use crate::models::chat::ChatSummary;
use crate::server::character::list_characters;
use crate::server::chat::list_chat_sessions;
use crate::server::provider::list_providers;
use crate::server::update::check_for_update;
use leptos::callback::Callable;
use leptos::prelude::*;
use leptos_router::components::A;

/// A lightweight landing page that reflects what is already configured. New
/// users get their next useful step; returning users get back into a recent
/// conversation without being taken through a wizard.
#[component]
pub fn HomePage() -> impl IntoView {
    let refresh = RwSignal::new(0u32);
    let home_data = Resource::new(
        move || refresh.get(),
        |_| async move {
            futures::join!(
                list_providers(),
                list_characters(),
                list_chat_sessions(None, None, 6, 0),
            )
        },
    );
    let update_check = Resource::new(|| (), |_| check_for_update());

    view! {
        <div class="h-full overflow-y-auto scroll-area">
            <div class="mx-auto flex w-full max-w-5xl flex-col px-4 py-6 sm:px-6 sm:py-10 lg:px-8">
                <Suspense fallback=|| view! { <HomeSkeleton /> }>
                    {move || home_data.get().map(|(providers, characters, chats)| {
                        view! {
                            <HomeContent
                                provider_count=providers.map(|items| items.len()).map_err(|e| e.to_string())
                                character_count=characters.map(|items| items.len()).map_err(|e| e.to_string())
                                chats=chats.map_err(|e| e.to_string())
                                on_retry=Callback::new(move |_| refresh.update(|value| *value += 1))
                            />
                        }
                    })}
                </Suspense>

                <footer class="mt-12 flex flex-col items-center gap-2 border-t border-border/80 pt-6 text-center">
                    <p class="text-xs text-muted-foreground">
                        {concat!("NanoRP v", env!("CARGO_PKG_VERSION"), " · Local-first AI roleplay")}
                    </p>

                    <Suspense fallback=|| ()>
                        {move || {
                            update_check.get().map(|result| {
                                match result {
                                    Ok(Some(info)) if info.update_available => {
                                        view! {
                                            <a
                                                href={info.release_url}
                                                target="_blank"
                                                rel="noopener noreferrer"
                                                class="inline-flex min-h-9 items-center gap-1.5 rounded-full border border-primary/25 bg-primary/10 px-3.5 text-xs font-medium text-primary no-underline transition-colors hover:bg-primary/15"
                                            >
                                                <svg xmlns="http://www.w3.org/2000/svg" width="13" height="13"
                                                     viewBox="0 0 24 24" fill="none" stroke="currentColor"
                                                     stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
                                                    <path d="M21 15v4a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2v-4"/>
                                                    <polyline points="7 10 12 15 17 10"/>
                                                    <line x1="12" x2="12" y1="15" y2="3"/>
                                                </svg>
                                                {format!("{} available", info.latest_tag)}
                                            </a>
                                        }.into_any()
                                    }
                                    _ => view! { <span/> }.into_any(),
                                }
                            })
                        }}
                    </Suspense>
                </footer>
            </div>
        </div>
    }
}

#[component]
fn HomeContent(
    provider_count: Result<usize, String>,
    character_count: Result<usize, String>,
    chats: Result<Vec<ChatSummary>, String>,
    on_retry: Callback<()>,
) -> impl IntoView {
    let prov_n = provider_count.as_ref().copied().unwrap_or(0);
    let char_n = character_count.as_ref().copied().unwrap_or(0);
    let has_providers = prov_n > 0;
    let has_characters = char_n > 0;
    let setup_known = provider_count.is_ok() && character_count.is_ok();
    let recent = chats.as_ref().ok().cloned().unwrap_or_default();
    let latest_href = recent
        .first()
        .map(|chat| format!("/chat/{}", chat.session_id))
        .unwrap_or_else(|| "/characters".to_string());
    let errors = [provider_count.err(), character_count.err(), chats.err()]
        .into_iter()
        .flatten()
        .collect::<Vec<_>>();
    let has_errors = !errors.is_empty();
    let error_text = errors.join(" · ");
    let has_recent = !recent.is_empty();
    let recent = StoredValue::new(recent);
    let show_setup = setup_known && (!has_providers || !has_characters);
    let completed_steps =
        usize::from(has_providers) + usize::from(has_characters) + usize::from(has_recent);

    view! {
        // Hero card
        <section class="relative overflow-hidden rounded-3xl border border-border/80 bg-card p-6 shadow-sm sm:p-8">
            <div
                class="pointer-events-none absolute -right-24 -top-24 h-64 w-64 rounded-full bg-primary/10 blur-3xl"
                aria-hidden="true"
            />
            <div class="relative flex flex-col gap-5">
                <div class="flex items-center gap-4">
                    <img
                        src="/logo.png"
                        alt="NanoRP"
                        class="h-14 w-14 shrink-0 rounded-2xl object-cover shadow-md ring-1 ring-border/60 sm:h-16 sm:w-16"
                    />
                    <div class="min-w-0">
                        <p class="text-xs font-semibold uppercase tracking-wider text-primary">
                            {if !has_recent { "Local-first AI Roleplay" } else { "Welcome back" }}
                        </p>
                        <h1 class="mt-0.5 text-2xl font-bold tracking-tight sm:text-3xl">
                            {if !has_recent { "Make yourself at home" } else { "Jump back into the story" }}
                        </h1>
                    </div>
                </div>

                <p class="max-w-2xl text-sm leading-relaxed text-muted-foreground sm:text-base">
                    {if !has_recent {
                        "Create your own characters, connect Ollama or any OpenAI-compatible model, and start talking. Everything stays on your machine."
                    } else {
                        "Pick up right where you left off, or choose a character to start a fresh story."
                    }}
                </p>

                <Show when=move || setup_known>
                    <div class="flex flex-wrap items-center gap-2 text-xs">
                        <A
                            href="/characters"
                            attr:class="inline-flex items-center gap-1.5 rounded-full border border-border bg-muted/60 px-3 py-1 font-medium text-foreground no-underline transition-colors hover:bg-accent"
                        >
                            <span class=format!(
                                "h-1.5 w-1.5 rounded-full {}",
                                if has_characters { "bg-emerald-500" } else { "bg-amber-400" }
                            ) />
                            {format!("{char_n} character{}", if char_n == 1 { "" } else { "s" })}
                        </A>
                        <A
                            href="/settings"
                            attr:class="inline-flex items-center gap-1.5 rounded-full border border-border bg-muted/60 px-3 py-1 font-medium text-foreground no-underline transition-colors hover:bg-accent"
                        >
                            <span class=format!(
                                "h-1.5 w-1.5 rounded-full {}",
                                if has_providers { "bg-emerald-500" } else { "bg-amber-400" }
                            ) />
                            {format!("{prov_n} provider{}", if prov_n == 1 { "" } else { "s" })}
                        </A>
                        <A
                            href="/props"
                            attr:class="inline-flex items-center gap-1.5 rounded-full border border-primary/25 bg-primary/8 px-3 py-1 font-medium text-primary no-underline transition-colors hover:bg-primary/14"
                        >
                            <svg xmlns="http://www.w3.org/2000/svg" width="12" height="12" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="m12 3-1.912 5.813a2 2 0 0 1-1.275 1.275L3 12l5.813 1.912a2 2 0 0 1 1.275 1.275L12 21l1.912-5.813a2 2 0 0 1 1.275-1.275L21 12l-5.813-1.912a2 2 0 0 1-1.275-1.275L12 3Z"/></svg>
                            "Visual Props"
                        </A>
                    </div>
                </Show>

                <div class="flex flex-col gap-2.5 pt-1 sm:flex-row">
                    <A
                        href=latest_href
                        attr:class="inline-flex min-h-11 items-center justify-center gap-2 rounded-xl bg-primary px-5 text-sm font-medium text-primary-foreground shadow-sm transition-all active:scale-[0.98] hover:bg-primary/90 focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring no-underline"
                    >
                        {if !has_recent { "Choose a character" } else { "Continue latest chat" }}
                        <svg xmlns="http://www.w3.org/2000/svg" width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M5 12h14"/><path d="m12 5 7 7-7 7"/></svg>
                    </A>
                    <A
                        href="/characters"
                        attr:class="inline-flex min-h-11 items-center justify-center rounded-xl border border-input bg-background px-5 text-sm font-medium text-foreground shadow-xs transition-all active:scale-[0.98] hover:bg-accent focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring no-underline"
                    >
                        {if !has_recent { "Browse characters" } else { "Start a new chat" }}
                    </A>
                </div>
            </div>
        </section>

        <Show when=move || has_errors>
            <div role="alert" class="mt-6 flex flex-col gap-3 rounded-2xl border border-destructive/30 bg-destructive/8 p-4 sm:flex-row sm:items-center sm:justify-between">
                <div>
                    <p class="text-sm font-semibold text-destructive">"Some information couldn't be loaded"</p>
                    <p class="mt-1 break-words text-xs text-muted-foreground">{error_text.clone()}</p>
                </div>
                <button
                    type="button"
                    class="inline-flex min-h-10 shrink-0 items-center justify-center rounded-xl border border-input bg-background px-4 text-sm font-medium shadow-xs hover:bg-accent"
                    on:click=move |_| on_retry.run(())
                >
                    "Try again"
                </button>
            </div>
        </Show>

        <Show when=move || has_recent>
            <section class="mt-8" aria-labelledby="recent-heading">
                <div class="mb-3.5 flex items-center justify-between gap-3">
                    <h2 id="recent-heading" class="text-lg font-semibold tracking-tight">"Recent conversations"</h2>
                    <A href="/characters" attr:class="text-xs font-medium text-primary no-underline hover:underline">
                        "New chat →"
                    </A>
                </div>
                <div class="grid gap-3 sm:grid-cols-2 lg:grid-cols-3">
                    {recent.get_value().into_iter().map(|chat| view! { <RecentConversation chat=chat /> }).collect::<Vec<_>>()}
                </div>
            </section>
        </Show>

        <Show when=move || show_setup>
            <section class="mt-8 rounded-2xl border border-border/80 bg-card p-5 shadow-xs sm:p-6" aria-labelledby="setup-heading">
                <div class="flex flex-wrap items-center justify-between gap-2">
                    <div>
                        <h2 id="setup-heading" class="text-lg font-semibold tracking-tight">"Quick setup"</h2>
                        <p class="mt-0.5 text-sm text-muted-foreground">"Finish these steps in any order to start chatting."</p>
                    </div>
                    <span class="rounded-full bg-primary/10 px-3 py-1 text-xs font-semibold text-primary">
                        {format!("{completed_steps} of 3 ready")}
                    </span>
                </div>
                <div class="mt-5 grid gap-3 md:grid-cols-3">
                    <SetupStep
                        number="1"
                        title="Add a provider"
                        body="Connect Ollama or an OpenAI-compatible API endpoint."
                        action="Open settings"
                        href="/settings"
                        complete=has_providers
                        current=!has_providers
                    />
                    <SetupStep
                        number="2"
                        title="Create a character"
                        body="Build manually, generate with AI, or import from JSON."
                        action="Manage characters"
                        href="/characters"
                        complete=has_characters
                        current=has_providers && !has_characters
                    />
                    <SetupStep
                        number="3"
                        title="Start chatting"
                        body="Pick a character and begin your first conversation."
                        action="Choose a character"
                        href="/characters"
                        complete=has_recent
                        current=has_providers && has_characters
                    />
                </div>
            </section>
        </Show>

        <Show when=move || setup_known && has_providers && has_characters && !has_recent>
            <section class="mt-8 flex flex-col gap-3 rounded-2xl border border-primary/25 bg-primary/5 p-5 sm:flex-row sm:items-center sm:justify-between sm:p-6">
                <div>
                    <h2 class="text-base font-semibold">"Everything is ready"</h2>
                    <p class="mt-1 text-sm text-muted-foreground">"Your provider and characters are configured. Pick a character to start your first story."</p>
                </div>
                <A
                    href="/characters"
                    attr:class="inline-flex min-h-10 shrink-0 items-center justify-center gap-1.5 rounded-xl bg-primary px-4 text-sm font-medium text-primary-foreground shadow-xs no-underline hover:bg-primary/90"
                >
                    "Choose a character →"
                </A>
            </section>
        </Show>
    }
}

#[component]
fn SetupStep(
    number: &'static str,
    title: &'static str,
    body: &'static str,
    action: &'static str,
    href: &'static str,
    complete: bool,
    current: bool,
) -> impl IntoView {
    view! {
        <div class=move || format!(
            "flex flex-col rounded-xl border p-4 transition-colors {}",
            if current {
                "border-primary/40 bg-primary/6"
            } else if complete {
                "border-emerald-500/25 bg-emerald-500/5"
            } else {
                "border-border bg-background/60"
            }
        )>
            <div class="flex items-center gap-2.5">
                <span class=move || format!(
                    "flex h-7 w-7 shrink-0 items-center justify-center rounded-full text-xs font-bold {}",
                    if complete {
                        "bg-emerald-500/15 text-emerald-600 dark:text-emerald-400"
                    } else if current {
                        "bg-primary text-primary-foreground"
                    } else {
                        "bg-muted text-muted-foreground"
                    }
                )>
                    {if complete { "✓".to_string() } else { number.to_string() }}
                </span>
                <h3 class="text-sm font-semibold">{title}</h3>
            </div>
            <p class="mt-2.5 flex-1 text-xs leading-relaxed text-muted-foreground">{body}</p>
            <A
                href=href
                attr:class="mt-3 inline-flex min-h-9 items-center text-xs font-semibold text-primary no-underline hover:underline"
            >
                {if complete { "Review →" } else { action }}
            </A>
        </div>
    }
}

#[component]
fn RecentConversation(chat: ChatSummary) -> impl IntoView {
    let title = chat
        .title
        .clone()
        .filter(|title| !title.trim().is_empty())
        .unwrap_or_else(|| chat.character_name.clone());
    let preview = chat
        .last_message
        .clone()
        .filter(|message| !message.trim().is_empty())
        .unwrap_or_else(|| "No messages yet — pick up where you left off.".to_string());
    let av_initial = initial(&chat.character_name);
    let avatar = chat
        .character_avatar_path
        .clone()
        .map(|path| format!("/{path}"));
    let timestamp = chat.updated_at.format("%b %d").to_string();

    view! {
        <A
            href=format!("/chat/{}", chat.session_id)
            attr:class="group flex min-h-28 gap-3.5 rounded-2xl border border-border/80 bg-card p-4 no-underline shadow-xs transition-all hover:-translate-y-0.5 hover:border-primary/40 hover:shadow-md focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring"
        >
            {match avatar {
                Some(url) => view! {
                    <img src=url alt="" class="h-11 w-11 shrink-0 rounded-full object-cover ring-1 ring-border/70" />
                }.into_any(),
                None => view! {
                    <span class=format!("flex h-11 w-11 shrink-0 items-center justify-center rounded-full bg-gradient-to-br {} text-sm font-semibold text-white shadow-xs", avatar_gradient(&chat.character_name))>
                        {av_initial}
                    </span>
                }.into_any(),
            }}
            <div class="min-w-0 flex-1">
                <div class="flex items-baseline justify-between gap-2">
                    <h3 class="truncate text-sm font-semibold text-foreground group-hover:text-primary transition-colors">{title}</h3>
                    <time class="shrink-0 text-[11px] tabular-nums text-muted-foreground">{timestamp}</time>
                </div>
                <p class="mt-0.5 truncate text-xs font-medium text-muted-foreground">{chat.character_name.clone()}</p>
                <p class="mt-2 line-clamp-2 text-xs leading-relaxed text-muted-foreground/90">{preview}</p>
            </div>
        </A>
    }
}

#[component]
fn HomeSkeleton() -> impl IntoView {
    view! {
        <div class="animate-pulse space-y-8" aria-label="Loading home">
            <div class="h-56 rounded-3xl bg-muted"></div>
            <div class="grid gap-3 sm:grid-cols-2 lg:grid-cols-3">
                {(0..3).map(|_| view! { <div class="h-32 rounded-2xl bg-muted"></div> }).collect::<Vec<_>>()}
            </div>
        </div>
    }
}
