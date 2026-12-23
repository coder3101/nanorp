//! Shared Tailwind class strings for common form controls and buttons.

pub const INPUT: &str = "flex h-10 w-full rounded-xl border border-input bg-background px-3.5 py-2 text-sm \
    shadow-xs transition-all placeholder:text-muted-foreground/75 \
    hover:border-muted-foreground/40 \
    focus-visible:outline-none focus-visible:border-ring focus-visible:ring-2 focus-visible:ring-ring/25";

pub const BTN_PRIMARY: &str = "inline-flex items-center justify-center gap-2 rounded-xl text-sm font-medium \
    transition-all active:scale-[0.98] focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring/50 \
    bg-primary text-primary-foreground shadow-sm hover:bg-primary/90 h-10 px-4 disabled:opacity-55 disabled:pointer-events-none";

pub const BTN_OUTLINE: &str = "inline-flex items-center justify-center gap-2 rounded-xl text-sm font-medium \
    transition-all active:scale-[0.98] focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring/50 \
    border border-input bg-background shadow-xs hover:bg-accent hover:text-accent-foreground h-10 px-4 disabled:opacity-55 disabled:pointer-events-none";

pub const BTN_DESTRUCTIVE: &str =
    "inline-flex items-center justify-center gap-2 rounded-xl text-sm font-medium \
    transition-all active:scale-[0.98] focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-destructive/50 \
    bg-destructive text-destructive-foreground shadow-sm hover:bg-destructive/90 h-10 px-4 disabled:opacity-55 disabled:pointer-events-none";
