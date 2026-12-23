use crate::components::layout::{CurrentSession, MainLayout};
use crate::components::ui::confirm::{ConfirmDialog, ConfirmProvider};
use crate::components::ui::toast::{ToastProvider, Toaster};
use crate::pages::characters_page::CharactersPage;
use crate::pages::chat_page::ChatPage;
use crate::pages::home_page::HomePage;
use crate::pages::props_page::PropsPage;
use crate::pages::settings_page::SettingsPage;
use crate::services::generation_tracker::GenerationTracker;
use leptos::prelude::*;
use leptos_meta::{provide_meta_context, MetaTags, Stylesheet, Title};
use leptos_router::{
    components::{ParentRoute, Route, Router, Routes, A},
    ParamSegment, StaticSegment,
};
use uuid::Uuid;

pub fn shell(options: LeptosOptions) -> impl IntoView {
    view! {
        <!DOCTYPE html>
        <html lang="en">
            <head>
                <meta charset="utf-8"/>
                <meta name="viewport" content="width=device-width, initial-scale=1, viewport-fit=cover, interactive-widget=resizes-content"/>
                <meta name="description" content="A lightweight, self-hosted AI roleplay chat — bring your own characters and models."/>
                <meta name="theme-color" content=crate::theme::THEME_COLOR_DARK/>
                <meta name="mobile-web-app-capable" content="yes"/>
                <meta name="apple-mobile-web-app-capable" content="yes"/>
                <meta name="apple-mobile-web-app-status-bar-style" content="black-translucent"/>
                <meta name="apple-mobile-web-app-title" content="NanoRP"/>
                <link rel="manifest" href="/manifest.webmanifest"/>
                <link rel="icon" href="/favicon.ico" sizes="any"/>
                <link rel="icon" type="image/png" sizes="192x192" href="/icon-192.png"/>
                <link rel="apple-touch-icon" sizes="180x180" href="/apple-touch-icon.png"/>
                // Apply persisted theme and register PWA service worker before first paint.
                <script>{crate::theme::theme_init_script()}</script>
                <AutoReload options=options.clone() />
                <HydrationScripts options/>
                <MetaTags/>
            </head>
            <body class="min-h-viewport bg-background font-sans antialiased selection:bg-primary/20 selection:text-foreground">
                <App/>
            </body>
        </html>
    }
}

#[component]
pub fn App() -> impl IntoView {
    provide_meta_context();

    // One app-scoped listener follows OS theme changes only while the saved
    // preference is `system`; its DOM callback is removed on app disposal.
    let _system_theme = StoredValue::new_local(crate::theme::listen_system_theme());

    view! {
        <Stylesheet id="leptos" href="/pkg/nanorp.css"/>
        <Title text="NanoRP"/>

        <ToastProvider>
            <ConfirmProvider>
                <AppRoutes/>
            </ConfirmProvider>
        </ToastProvider>
    }
}

/// App routes plus the app-scoped services that must survive page navigation:
/// the current-session marker and the streaming-generation tracker, whose
/// stream-consumption tasks outlive individual pages.
#[component]
fn AppRoutes() -> impl IntoView {
    let viewing = RwSignal::new(None::<Uuid>);
    provide_context(CurrentSession(viewing));
    provide_context(GenerationTracker::new(viewing));

    view! {
        <Router>
            <Routes fallback=|| view! {
                <div class="flex h-viewport flex-col items-center justify-center gap-4 px-6 text-center">
                    <img src="/logo.png" alt="NanoRP" class="h-14 w-14 rounded-2xl shadow-md" />
                    <div>
                        <h1 class="text-xl font-bold tracking-tight">"Page not found"</h1>
                        <p class="mt-1 text-sm text-muted-foreground">"That route doesn't exist in NanoRP."</p>
                    </div>
                    <A
                        href="/"
                        attr:class="inline-flex min-h-11 items-center gap-2 rounded-xl bg-primary px-5 text-sm font-medium text-primary-foreground shadow-sm transition-colors hover:bg-primary/90 no-underline"
                    >
                        "Back to Home"
                    </A>
                </div>
            }>
                <ParentRoute path=StaticSegment("") view=MainLayout>
                    <Route path=StaticSegment("") view=HomePage/>
                    <Route path=(StaticSegment("chat"), ParamSegment("id")) view=ChatPage/>
                    <Route path=StaticSegment("characters") view=CharactersPage/>
                    <Route path=StaticSegment("props") view=PropsPage/>
                    <Route path=StaticSegment("settings") view=SettingsPage/>
                </ParentRoute>
            </Routes>
        </Router>
        <ConfirmDialog/>
        <Toaster/>
    }
}
