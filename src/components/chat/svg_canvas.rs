//! Safe, GIF-like animated SVG Canvas renderer for model-generated vector
//! illustrations (`PropTemplate::Canvas` / `draw_svg`).
//!
//! Security & Animation Model:
//! 1. `sanitize_svg` tokenizes and filters SVG tags, attributes, and `<style>`
//!    blocks in pure Rust (zero extra WASM dependencies), stripping `<script>`,
//!    `<foreignObject>`, `<iframe>`, `<object>`, `<embed>`, all `on*` event
//!    handlers, `@import`, and external URLs — while preserving native vector
//!    animations (`<animate>`, `<animateTransform>`, `<animateMotion>`, and
//!    `<style>@keyframes`).
//! 2. The sanitized SVG is loaded exclusively via an `image/svg+xml` Blob URL
//!    inside an `<img>` element. Browsers completely sandbox SVG images
//!    (zero JS execution, zero external fetches, zero DOM access) while playing
//!    all SMIL & CSS `@keyframes` animations smoothly at 60fps like a crisp
//!    infinite-resolution animated GIF!
//! 3. HTML5 `<canvas>` powers one-click **Pause** (frozen frame) and **PNG**
//!    snapshot download, plus a full-screen lightbox modal.

use crate::components::chat::prop_card::prop_icon;
use crate::components::ui::modal::Modal;
use leptos::html;
use leptos::prelude::*;

const MAX_SVG_BYTES: usize = 48 * 1024;
const BLOCKED_TAGS: &[&str] = &["script", "foreignobject", "iframe", "object", "embed"];

/// Sanitize and normalize model-generated SVG so it is safe, preserves native
/// SMIL / CSS `@keyframes` animations, and carries explicit `xmlns`/`viewBox`.
pub fn sanitize_svg(raw: &str) -> Result<(String, f64, f64), String> {
    let trimmed = strip_code_fences(raw.trim());
    if trimmed.is_empty() {
        return Err("Empty SVG payload".to_string());
    }
    if trimmed.len() > MAX_SVG_BYTES {
        return Err("SVG exceeds maximum size (48 KB)".to_string());
    }

    let extracted = if let Some(start) = find_ascii_case_insensitive(trimmed, "<svg") {
        let slice = &trimmed[start..];
        if let Some(end) = rfind_ascii_case_insensitive(slice, "</svg>") {
            slice[..end + 6].to_string()
        } else {
            format!("{slice}</svg>")
        }
    } else if trimmed.starts_with('<') {
        format!(r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 400 300">{trimmed}</svg>"#)
    } else {
        return Err("Input does not contain SVG markup".to_string());
    };

    let mut svg = filter_svg_markup(&extracted);
    let (vw, vh) = extract_svg_dimensions(&svg);

    if let Some(tag_end) = svg.find('>') {
        let open_tag = svg[..tag_end].to_string();
        let rest = svg[tag_end..].to_string();
        let lower_open = open_tag.to_ascii_lowercase();

        let mut additions = String::new();
        if !lower_open.contains("xmlns=") {
            additions.push_str(r#" xmlns="http://www.w3.org/2000/svg""#);
        }
        if !lower_open.contains("viewbox=") {
            additions.push_str(&format!(r#" viewBox="0 0 {vw:.0} {vh:.0}""#));
        }
        if !has_attr(&lower_open, "width") {
            additions.push_str(&format!(r#" width="{vw:.0}""#));
        }
        if !has_attr(&lower_open, "height") {
            additions.push_str(&format!(r#" height="{vh:.0}""#));
        }

        if !additions.is_empty() {
            svg = format!("{open_tag}{additions}{rest}");
        }
    }

    Ok((svg, vw, vh))
}

/// Detect whether the SVG contains native SMIL or CSS `@keyframes` animations.
pub fn svg_has_animation(svg: &str) -> bool {
    let lower = svg.to_ascii_lowercase();
    lower.contains("<animate") || lower.contains("@keyframes") || lower.contains("animation:")
}

fn filter_svg_markup(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let mut rest = input;
    let mut skip_until_close: Option<String> = None;
    let mut in_style = false;

    while let Some(lt) = rest.find('<') {
        let text_before = &rest[..lt];
        if skip_until_close.is_none() {
            if in_style {
                out.push_str(&sanitize_style_text(text_before));
            } else {
                out.push_str(text_before);
            }
        }
        rest = &rest[lt..];

        if rest.starts_with("<!--") {
            if let Some(end) = rest.find("-->") {
                rest = &rest[end + 3..];
                continue;
            } else {
                break;
            }
        }

        if rest.starts_with("<?") || rest.starts_with("<!") {
            if let Some(end) = rest.find('>') {
                rest = &rest[end + 1..];
                continue;
            } else {
                break;
            }
        }

        let Some(gt) = find_tag_end(rest) else {
            break;
        };
        let raw_tag = &rest[1..gt];
        rest = &rest[gt + 1..];

        let trimmed = raw_tag.trim();
        if trimmed.is_empty() {
            continue;
        }

        if let Some(after_slash) = trimmed.strip_prefix('/') {
            let name = after_slash
                .split_whitespace()
                .next()
                .unwrap_or("")
                .to_ascii_lowercase();
            if name == "style" {
                in_style = false;
            }
            if let Some(ref skipping) = skip_until_close {
                if *skipping == name {
                    skip_until_close = None;
                }
                continue;
            }
            if !BLOCKED_TAGS.contains(&name.as_str()) {
                out.push_str("</");
                out.push_str(after_slash.trim());
                out.push('>');
            }
            continue;
        }

        let self_closing = trimmed.ends_with('/');
        let inner = if self_closing {
            trimmed[..trimmed.len() - 1].trim_end()
        } else {
            trimmed
        };

        let name_end = inner
            .find(|c: char| c.is_ascii_whitespace())
            .unwrap_or(inner.len());
        let tag_name = &inner[..name_end];
        let tag_lower = tag_name.to_ascii_lowercase();
        let attrs_raw = inner[name_end..].trim();

        if skip_until_close.is_some() {
            continue;
        }
        if BLOCKED_TAGS.contains(&tag_lower.as_str()) {
            if !self_closing {
                skip_until_close = Some(tag_lower);
            }
            continue;
        }
        if tag_lower == "style" && !self_closing {
            in_style = true;
        }

        out.push('<');
        out.push_str(tag_name);
        for (attr_name, attr_val) in parse_attributes(attrs_raw) {
            if let Some(clean_val) = sanitize_attribute(&attr_name, &attr_val) {
                out.push(' ');
                out.push_str(&attr_name);
                out.push_str("=\"");
                out.push_str(&escape_attr_double_quoted(&clean_val));
                out.push('"');
            }
        }
        if self_closing {
            out.push_str("/>");
        } else {
            out.push('>');
        }
    }

    if skip_until_close.is_none() {
        out.push_str(rest);
    }

    out
}

/// Strip `@import`, `expression()`, `javascript:`, and external `url(http...)`
/// from `<style>` blocks while preserving safe `@keyframes` and CSS animations.
fn sanitize_style_text(css: &str) -> String {
    let mut cleaned = String::with_capacity(css.len());
    for line in css.lines() {
        let lower = line.to_ascii_lowercase();
        if lower.contains("@import")
            || lower.contains("javascript:")
            || lower.contains("vbscript:")
            || lower.contains("expression(")
            || (lower.contains("url(")
                && (lower.contains("http:")
                    || lower.contains("https:")
                    || lower.contains("//")
                    || lower.contains("data:")))
        {
            continue;
        }
        cleaned.push_str(line);
        cleaned.push('\n');
    }
    cleaned
}

fn find_tag_end(s: &str) -> Option<usize> {
    let mut quote: Option<char> = None;
    for (idx, ch) in s.char_indices() {
        match quote {
            Some(q) if ch == q => quote = None,
            Some(_) => {}
            None if ch == '"' || ch == '\'' => quote = Some(ch),
            None if ch == '>' => return Some(idx),
            None => {}
        }
    }
    None
}

fn parse_attributes(mut s: &str) -> Vec<(String, String)> {
    let mut attrs = Vec::new();
    loop {
        s = s.trim_start();
        if s.is_empty() {
            break;
        }
        let name_end = s
            .find(|c: char| c.is_ascii_whitespace() || c == '=')
            .unwrap_or(s.len());
        let name = s[..name_end].trim().to_string();
        s = s[name_end..].trim_start();
        if name.is_empty() {
            break;
        }
        if let Some(after_eq) = s.strip_prefix('=') {
            s = after_eq.trim_start();
            let val = if let Some(after_q) = s.strip_prefix('"') {
                if let Some(end) = after_q.find('"') {
                    let v = after_q[..end].to_string();
                    s = &after_q[end + 1..];
                    v
                } else {
                    let v = after_q.to_string();
                    s = "";
                    v
                }
            } else if let Some(after_q) = s.strip_prefix('\'') {
                if let Some(end) = after_q.find('\'') {
                    let v = after_q[..end].to_string();
                    s = &after_q[end + 1..];
                    v
                } else {
                    let v = after_q.to_string();
                    s = "";
                    v
                }
            } else {
                let end = s.find(|c: char| c.is_ascii_whitespace()).unwrap_or(s.len());
                let v = s[..end].to_string();
                s = &s[end..];
                v
            };
            attrs.push((name, val));
        } else {
            attrs.push((name, String::new()));
        }
    }
    attrs
}

fn sanitize_attribute(name: &str, value: &str) -> Option<String> {
    let lower_name = name.to_ascii_lowercase();
    if lower_name.starts_with("on") {
        return None;
    }

    let trimmed_val = value.trim();
    let lower_val = trimmed_val.to_ascii_lowercase();

    if lower_val.contains("javascript:") || lower_val.contains("vbscript:") {
        return None;
    }

    if matches!(lower_name.as_str(), "href" | "xlink:href" | "src") && !trimmed_val.starts_with('#')
    {
        return None;
    }

    if lower_val.contains("url(")
        && (lower_val.contains("http:")
            || lower_val.contains("https:")
            || lower_val.contains("//")
            || lower_val.contains("data:"))
    {
        return None;
    }

    Some(value.to_string())
}

fn escape_attr_double_quoted(val: &str) -> String {
    val.replace('"', "&quot;")
}

fn strip_code_fences(raw: &str) -> &str {
    let s = raw.trim();
    if let Some(after_open) = s.strip_prefix("```") {
        let body = match after_open.find('\n') {
            Some(nl) => &after_open[nl + 1..],
            None => after_open,
        };
        body.trim_end().strip_suffix("```").unwrap_or(body).trim()
    } else {
        s
    }
}

fn find_ascii_case_insensitive(haystack: &str, needle: &str) -> Option<usize> {
    haystack
        .to_ascii_lowercase()
        .find(&needle.to_ascii_lowercase())
}

fn rfind_ascii_case_insensitive(haystack: &str, needle: &str) -> Option<usize> {
    haystack
        .to_ascii_lowercase()
        .rfind(&needle.to_ascii_lowercase())
}

fn has_attr(lower_open_tag: &str, attr: &str) -> bool {
    let pattern = format!(" {attr}=");
    lower_open_tag.contains(&pattern)
}

fn extract_svg_dimensions(svg: &str) -> (f64, f64) {
    let Some(gt) = find_tag_end(svg) else {
        return (400.0, 300.0);
    };
    let inner = svg[1..gt].trim();
    let name_end = inner
        .find(|c: char| c.is_ascii_whitespace())
        .unwrap_or(inner.len());
    let attrs = parse_attributes(inner[name_end..].trim());

    let mut width_attr: Option<f64> = None;
    let mut height_attr: Option<f64> = None;

    for (k, v) in attrs {
        match k.to_ascii_lowercase().as_str() {
            "viewbox" => {
                let nums: Vec<f64> = v
                    .split(|c: char| c.is_ascii_whitespace() || c == ',')
                    .filter(|p| !p.is_empty())
                    .filter_map(|p| p.parse::<f64>().ok())
                    .collect();
                if nums.len() == 4 && nums[2] > 0.0 && nums[3] > 0.0 {
                    return clamp_dimensions(nums[2], nums[3]);
                }
            }
            "width" => {
                width_attr = v.trim().trim_end_matches("px").parse::<f64>().ok();
            }
            "height" => {
                height_attr = v.trim().trim_end_matches("px").parse::<f64>().ok();
            }
            _ => {}
        }
    }

    if let (Some(w), Some(h)) = (width_attr, height_attr) {
        if w > 0.0 && h > 0.0 {
            return clamp_dimensions(w, h);
        }
    }

    (400.0, 300.0)
}

fn clamp_dimensions(w: f64, h: f64) -> (f64, f64) {
    let aspect = (w / h).clamp(0.55, 2.4);
    let out_w = 640.0;
    let out_h = (out_w / aspect).round();
    (out_w, out_h)
}

fn canvas_backdrop_css(background: &str) -> &'static str {
    match background.trim().to_lowercase().as_str() {
        "light" => "bg-white",
        "parchment" => "bg-[#f6eedc]",
        "blueprint" => {
            "bg-[#0b2545] bg-[linear-gradient(rgba(125,211,252,0.12)_1px,transparent_1px),linear-gradient(90deg,rgba(125,211,252,0.12)_1px,transparent_1px)] [background-size:24px_24px]"
        }
        "transparent" => {
            "bg-[radial-gradient(hsl(var(--border))_1px,transparent_1px)] [background-size:12px_12px] bg-card"
        }
        _ => "bg-[#0b1220]",
    }
}

#[cfg(feature = "hydrate")]
fn paint_backdrop(
    ctx: &leptos::web_sys::CanvasRenderingContext2d,
    background: &str,
    w: f64,
    h: f64,
) {
    match background.trim().to_lowercase().as_str() {
        "transparent" => {
            ctx.clear_rect(0.0, 0.0, w, h);
        }
        "light" => {
            ctx.set_fill_style_str("#ffffff");
            ctx.fill_rect(0.0, 0.0, w, h);
        }
        "parchment" => {
            ctx.set_fill_style_str("#f6eedc");
            ctx.fill_rect(0.0, 0.0, w, h);
        }
        "blueprint" => {
            ctx.set_fill_style_str("#0b2545");
            ctx.fill_rect(0.0, 0.0, w, h);
            ctx.set_stroke_style_str("rgba(125, 211, 252, 0.14)");
            ctx.set_line_width(1.0);
            let step = 32.0;
            let mut x = step;
            while x < w {
                ctx.begin_path();
                ctx.move_to(x, 0.0);
                ctx.line_to(x, h);
                ctx.stroke();
                x += step;
            }
            let mut y = step;
            while y < h {
                ctx.begin_path();
                ctx.move_to(0.0, y);
                ctx.line_to(w, y);
                ctx.stroke();
                y += step;
            }
        }
        _ => {
            ctx.set_fill_style_str("#0b1220");
            ctx.fill_rect(0.0, 0.0, w, h);
        }
    }
}

#[component]
pub fn SvgCanvasCard(
    title: String,
    svg: String,
    background: String,
    #[prop(default = "reveal".to_string())] animation: String,
    caption: Option<String>,
    icon: String,
) -> impl IntoView {
    let _ = animation;
    let img_ref = NodeRef::<html::Img>::new();
    let freeze_canvas_ref = NodeRef::<html::Canvas>::new();
    let blob_url = RwSignal::new(Option::<String>::None);
    let paused = RwSignal::new(false);
    let show_source = RwSignal::new(false);
    let lightbox_open = RwSignal::new(false);
    let replay_tick = RwSignal::new(0u64);
    let render_error = RwSignal::new(Option::<String>::None);
    let loaded = RwSignal::new(false);

    let sanitized = sanitize_svg(&svg);
    let (clean_svg_opt, logical_w, logical_h, is_animated, initial_err) = match sanitized {
        Ok((s, w, h)) => {
            let anim = svg_has_animation(&s);
            (Some(s), w, h, anim, None)
        }
        Err(e) => (None, 400.0, 300.0, false, Some(e)),
    };
    if let Some(err) = initial_err {
        render_error.set(Some(err));
    }

    let svg_for_blob = StoredValue::new(clean_svg_opt.clone());
    let bg_for_canvas = StoredValue::new(background.clone());

    // Create a fresh sandboxed `image/svg+xml` Blob URL whenever rendered or replayed.
    // Using `<img src=blob_url>` plays native SMIL & CSS `@keyframes` animations
    // smoothly at 60fps like a crisp vector GIF with zero JavaScript execution!
    Effect::new(move |_| {
        let _tick = replay_tick.get();
        let Some(clean_svg) = svg_for_blob.get_value() else {
            return;
        };
        #[cfg(feature = "hydrate")]
        {
            use leptos::wasm_bindgen::JsValue;
            use leptos::web_sys::{Blob, BlobPropertyBag, Url};

            if let Some(prev) = blob_url.get_untracked() {
                let _ = Url::revoke_object_url(&prev);
            }
            let parts = js_sys::Array::of1(&JsValue::from_str(&clean_svg));
            let bag = BlobPropertyBag::new();
            bag.set_type("image/svg+xml;charset=utf-8");
            match Blob::new_with_str_sequence_and_options(&parts, &bag)
                .ok()
                .and_then(|b| Url::create_object_url_with_blob(&b).ok())
            {
                Some(url) => {
                    loaded.set(false);
                    render_error.set(None);
                    blob_url.set(Some(url));
                }
                None => {
                    render_error.set(Some("Couldn't create SVG image blob.".to_string()));
                }
            }
        }
        #[cfg(not(feature = "hydrate"))]
        let _ = clean_svg;
    });

    on_cleanup(move || {
        #[cfg(feature = "hydrate")]
        if let Some(prev) = blob_url.try_get_untracked().flatten() {
            let _ = leptos::web_sys::Url::revoke_object_url(&prev);
        }
    });

    // Helper: snapshot the live SVG `<img>` onto the hidden/freeze `<canvas>`.
    let snapshot_to_canvas = Callback::new(move |_: ()| {
        #[cfg(feature = "hydrate")]
        {
            use leptos::wasm_bindgen::JsCast;
            use leptos::web_sys::CanvasRenderingContext2d;
            if let (Some(img), Some(canvas)) = (img_ref.get(), freeze_canvas_ref.get()) {
                let dpr = leptos::web_sys::window()
                    .map(|w| w.device_pixel_ratio().clamp(1.0, 2.0))
                    .unwrap_or(2.0);
                let px_w = (logical_w * dpr).round() as u32;
                let px_h = (logical_h * dpr).round() as u32;
                canvas.set_width(px_w);
                canvas.set_height(px_h);
                if let Ok(Some(ctx_obj)) = canvas.get_context("2d") {
                    if let Ok(ctx) = ctx_obj.dyn_into::<CanvasRenderingContext2d>() {
                        let w = px_w as f64;
                        let h = px_h as f64;
                        paint_backdrop(&ctx, &bg_for_canvas.get_value(), w, h);
                        let _ = ctx
                            .draw_image_with_html_image_element_and_dw_and_dh(&img, 0.0, 0.0, w, h);
                    }
                }
            }
        }
        #[cfg(not(feature = "hydrate"))]
        let _ = (logical_w, logical_h, &bg_for_canvas);
    });

    let toggle_pause = move |_| {
        let next = !paused.get_untracked();
        if next {
            snapshot_to_canvas.run(());
        }
        paused.set(next);
    };

    let title_for_dl = title.clone();
    let download_png = move |_| {
        snapshot_to_canvas.run(());
        #[cfg(feature = "hydrate")]
        {
            use leptos::wasm_bindgen::JsCast;
            if let Some(canvas) = freeze_canvas_ref.get() {
                if let Ok(data_url) = canvas.to_data_url_with_type("image/png") {
                    if let Some(doc) = leptos::web_sys::window().and_then(|w| w.document()) {
                        if let Ok(el) = doc.create_element("a") {
                            let safe_name = crate::models::prop::slugify(&title_for_dl);
                            let filename = if safe_name.is_empty() {
                                "nanorp-sketch.png".to_string()
                            } else {
                                format!("{safe_name}.png")
                            };
                            let _ = el.set_attribute("href", &data_url);
                            let _ = el.set_attribute("download", &filename);
                            let anchor: leptos::web_sys::HtmlElement = el.unchecked_into();
                            anchor.click();
                        }
                    }
                }
            }
        }
        #[cfg(not(feature = "hydrate"))]
        let _ = &title_for_dl;
    };

    let backdrop_cls = canvas_backdrop_css(&background);
    let source_text = clean_svg_opt.unwrap_or(svg);
    let title_for_modal = title.clone();
    let caption_for_modal = caption.clone();

    view! {
        <div class="group overflow-hidden rounded-2xl border border-cyan-500/25 bg-card shadow-sm transition-colors hover:border-cyan-500/40 animate-fade-in">
            <div class="flex items-center justify-between gap-2 border-b border-border/70 bg-gradient-to-r from-cyan-500/[0.08] via-cyan-500/[0.03] to-transparent px-3 py-2 sm:px-4">
                <div class="flex min-w-0 items-center gap-2">
                    <span class="inline-flex h-6 w-6 shrink-0 items-center justify-center rounded-lg bg-gradient-to-br from-cyan-500 to-blue-600 text-white shadow-2xs">
                        {prop_icon(&icon, 13)}
                    </span>
                    <p class="truncate text-xs font-bold tracking-tight text-foreground">{title.clone()}</p>
                    {is_animated.then(|| view! {
                        <span class="hidden shrink-0 items-center gap-1 rounded-full border border-cyan-500/30 bg-cyan-500/12 px-1.5 py-0.5 text-[9px] font-bold uppercase tracking-wider text-cyan-700 dark:text-cyan-300 sm:inline-flex">
                            <span class="h-1.5 w-1.5 animate-pulse rounded-full bg-cyan-500" />
                            "Animated"
                        </span>
                    })}
                </div>
                <div class="flex shrink-0 items-center gap-1">
                    {is_animated.then(|| view! {
                        <button
                            type="button"
                            class="inline-flex min-h-7! h-7 items-center gap-1 rounded-lg border border-border/80 bg-background/85 px-2 text-[10px] font-semibold text-muted-foreground transition-colors hover:border-primary/40 hover:bg-primary/10 hover:text-primary"
                            title=move || if paused.get() { "Resume animation" } else { "Pause animation" }
                            on:click=toggle_pause
                        >
                            {move || if paused.get() { "Play" } else { "Pause" }}
                        </button>
                        <button
                            type="button"
                            class="inline-flex min-h-7! h-7 w-7 items-center justify-center rounded-lg border border-border/80 bg-background/85 text-muted-foreground transition-colors hover:border-primary/40 hover:bg-primary/10 hover:text-primary"
                            title="Restart animation"
                            aria-label="Restart animation"
                            on:click=move |_| {
                                paused.set(false);
                                show_source.set(false);
                                replay_tick.update(|n| *n = n.wrapping_add(1));
                            }
                        >
                            <svg xmlns="http://www.w3.org/2000/svg" width="12" height="12" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M3 12a9 9 0 1 0 9-9 9.75 9.75 0 0 0-6.74 2.74L3 8"/><path d="M3 3v5h5"/></svg>
                        </button>
                    })}
                    <button
                        type="button"
                        class="inline-flex min-h-7! h-7 items-center rounded-lg border border-border/80 bg-background/85 px-2 text-[10px] font-semibold text-muted-foreground transition-colors hover:bg-accent hover:text-foreground"
                        on:click=move |_| show_source.update(|v| *v = !*v)
                    >
                        {move || if show_source.get() { "Canvas" } else { "SVG" }}
                    </button>
                    <button
                        type="button"
                        class="inline-flex min-h-7! h-7 items-center rounded-lg border border-border/80 bg-background/85 px-2 text-[10px] font-semibold text-foreground transition-colors hover:border-primary/40 hover:bg-primary/10 hover:text-primary disabled:opacity-45"
                        disabled=move || !loaded.get()
                        title="Download current frame as PNG"
                        on:click=download_png
                    >
                        "PNG"
                    </button>
                    <button
                        type="button"
                        class="inline-flex min-h-7! h-7 w-7 items-center justify-center rounded-lg border border-border/80 bg-background/85 text-muted-foreground transition-colors hover:bg-accent hover:text-foreground disabled:opacity-45"
                        disabled=move || !loaded.get()
                        title="Expand canvas"
                        aria-label="Expand canvas"
                        on:click=move |_| lightbox_open.set(true)
                    >
                        <svg xmlns="http://www.w3.org/2000/svg" width="12" height="12" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M15 3h6v6"/><path d="M9 21H3v-6"/><path d="M21 3l-7 7"/><path d="M3 21l7-7"/></svg>
                    </button>
                </div>
            </div>

            <div class=move || format!("relative {} {}", backdrop_cls, if show_source.get() { "hidden" } else { "block" })>
                // Live sandboxed SVG image — plays native SMIL & CSS @keyframes smoothly like a crisp vector GIF.
                <img
                    node_ref=img_ref
                    src=move || blob_url.get().unwrap_or_default()
                    alt=title.clone()
                    class=move || format!(
                        "block h-auto w-full cursor-zoom-in {}",
                        if paused.get() || blob_url.get().is_none() { "hidden" } else { "block" }
                    )
                    style=format!("aspect-ratio: {} / {};", logical_w.round(), logical_h.round())
                    on:load=move |_| {
                        loaded.set(true);
                        render_error.set(None);
                    }
                    on:error=move |_| {
                        if blob_url.get_untracked().is_some() {
                            render_error.set(Some(
                                "The model returned malformed SVG markup — tap SVG to inspect it."
                                    .to_string(),
                            ));
                        }
                    }
                    on:click=move |_| {
                        if loaded.get_untracked() {
                            lightbox_open.set(true);
                        }
                    }
                />
                // Frozen `<canvas>` snapshot used when Paused (and for HiDPI PNG downloads).
                <canvas
                    node_ref=freeze_canvas_ref
                    class=move || format!(
                        "block h-auto w-full cursor-zoom-in {}",
                        if paused.get() { "block" } else { "hidden" }
                    )
                    style=format!("aspect-ratio: {} / {};", logical_w.round(), logical_h.round())
                    on:click=move |_| {
                        if loaded.get_untracked() {
                            lightbox_open.set(true);
                        }
                    }
                />
                <Show when=move || render_error.get().is_some()>
                    <div class="border-t border-destructive/25 bg-destructive/10 px-3 py-2 text-[11px] text-destructive">
                        {move || render_error.get().unwrap_or_default()}
                    </div>
                </Show>
            </div>

            <Show when=move || show_source.get()>
                <pre class="max-h-64 overflow-auto bg-[#070d17] p-3 font-mono text-[11px] leading-relaxed text-cyan-100/90">
                    {source_text.clone()}
                </pre>
            </Show>

            {caption.map(|cap| view! {
                <p class="border-t border-border/60 bg-muted/30 px-3 py-2 text-xs italic text-muted-foreground sm:px-4">
                    {cap}
                </p>
            })}

            <Modal
                open=lightbox_open
                label=title_for_modal.clone()
                class="max-w-3xl overflow-hidden p-0"
                compact=true
            >
                <div class="flex items-center justify-between gap-2 border-b border-border/80 px-4 py-3">
                    <p class="truncate text-sm font-bold text-foreground">{title_for_modal.clone()}</p>
                    <button
                        type="button"
                        class="inline-flex min-h-8! h-8 w-8 shrink-0 items-center justify-center rounded-lg text-muted-foreground transition-colors hover:bg-accent hover:text-foreground"
                        aria-label="Close"
                        on:click=move |_| lightbox_open.set(false)
                    >
                        <svg xmlns="http://www.w3.org/2000/svg" width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M18 6 6 18"/><path d="m6 6 12 12"/></svg>
                    </button>
                </div>
                <div class=format!("p-2 sm:p-4 {}", backdrop_cls)>
                    <img
                        src=move || blob_url.get().unwrap_or_default()
                        alt=title_for_modal.clone()
                        class="mx-auto block max-h-[70dvh] w-full rounded-xl object-contain"
                        style=format!("aspect-ratio: {} / {};", logical_w.round(), logical_h.round())
                    />
                </div>
                {caption_for_modal.clone().map(|cap| view! {
                    <p class="border-t border-border/70 bg-muted/30 px-4 py-2.5 text-xs italic text-muted-foreground">
                        {cap}
                    </p>
                })}
            </Modal>
        </div>
    }
}

/// Built-in animated sample SVG used in `/props` Live Preview for `PropTemplate::Canvas`
/// — showcases native GIF-like SMIL animation (rotating outer ring, oscillating compass
/// needle, pulsing astral core, and twinkling stars).
pub const SAMPLE_CANVAS_SVG: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 400 260">
  <defs>
    <radialGradient id="sky" cx="50%" cy="48%" r="62%">
      <stop offset="0%" stop-color="#164e63" stop-opacity="0.95"/>
      <stop offset="100%" stop-color="#0b1220" stop-opacity="1"/>
    </radialGradient>
    <linearGradient id="gold" x1="0%" y1="0%" x2="100%" y2="100%">
      <stop offset="0%" stop-color="#fef08a"/>
      <stop offset="100%" stop-color="#f59e0b"/>
    </linearGradient>
    <radialGradient id="coreGlow" cx="50%" cy="50%" r="50%">
      <stop offset="0%" stop-color="#67e8f9" stop-opacity="0.9"/>
      <stop offset="100%" stop-color="#22d3ee" stop-opacity="0"/>
    </radialGradient>
  </defs>
  <rect width="400" height="260" fill="url(#sky)"/>
  <circle cx="200" cy="126" r="46" fill="url(#coreGlow)">
    <animate attributeName="r" values="38;54;38" dur="3.2s" repeatCount="indefinite"/>
    <animate attributeName="opacity" values="0.35;0.75;0.35" dur="3.2s" repeatCount="indefinite"/>
  </circle>
  <g>
    <circle cx="200" cy="126" r="88" fill="none" stroke="#22d3ee" stroke-width="1.5" stroke-dasharray="6 6" opacity="0.7"/>
    <circle cx="200" cy="38" r="3" fill="#67e8f9"/>
    <circle cx="200" cy="214" r="3" fill="#67e8f9"/>
    <circle cx="112" cy="126" r="3" fill="#67e8f9"/>
    <circle cx="288" cy="126" r="3" fill="#67e8f9"/>
    <animateTransform attributeName="transform" type="rotate" from="0 200 126" to="360 200 126" dur="28s" repeatCount="indefinite"/>
  </g>
  <circle cx="200" cy="126" r="64" fill="none" stroke="url(#gold)" stroke-width="2" opacity="0.9"/>
  <g>
    <polygon points="200,30 214,112 296,126 214,140 200,222 186,140 104,126 186,112" fill="url(#gold)" opacity="0.94"/>
    <polygon points="200,66 208,118 260,126 208,134 200,186 192,134 140,126 192,118" fill="#0b1220"/>
    <animateTransform attributeName="transform" type="rotate" values="-10 200 126;12 200 126;-10 200 126" dur="5.4s" repeatCount="indefinite"/>
  </g>
  <circle cx="200" cy="126" r="9" fill="#22d3ee">
    <animate attributeName="r" values="8;11;8" dur="2.2s" repeatCount="indefinite"/>
  </circle>
  <circle cx="68" cy="52" r="2.2" fill="#e0f2fe"><animate attributeName="opacity" values="0.2;1;0.2" dur="2.1s" repeatCount="indefinite"/></circle>
  <circle cx="334" cy="64" r="2.6" fill="#fde68a"><animate attributeName="opacity" values="1;0.25;1" dur="2.8s" repeatCount="indefinite"/></circle>
  <circle cx="316" cy="206" r="2" fill="#e0f2fe"><animate attributeName="opacity" values="0.3;1;0.3" dur="1.9s" repeatCount="indefinite"/></circle>
  <circle cx="84" cy="198" r="2" fill="#22d3ee"><animate attributeName="opacity" values="0.9;0.2;0.9" dur="2.5s" repeatCount="indefinite"/></circle>
  <text x="200" y="246" text-anchor="middle" fill="#a5f3fc" font-family="ui-monospace, monospace" font-size="11" letter-spacing="3">ASTRAL COMPASS</text>
</svg>"##;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sanitizer_strips_scripts_events_and_external_links_while_keeping_smil() {
        let dirty = r##"```svg
        <svg viewBox="0 0 200 100" onload="alert(1)">
            <style>
              @import url("https://evil.test/x.css");
              @keyframes spin { from { opacity: 0.5; } to { opacity: 1; } }
            </style>
            <script>fetch("https://evil.test")</script>
            <foreignObject><div>nope</div></foreignObject>
            <defs><linearGradient id="g"><stop offset="0%" stop-color="#fff"/></linearGradient></defs>
            <a href="javascript:alert(2)">
              <rect width="200" height="100" fill="url(#g)" onclick="boom()">
                <animate attributeName="opacity" values="0.5;1;0.5" dur="2s" repeatCount="indefinite"/>
              </rect>
            </a>
            <image href="https://evil.test/track.png" width="10" height="10"/>
        </svg>
        ```"##;

        let (clean, w, h) = sanitize_svg(dirty).unwrap();
        assert!(!clean.to_lowercase().contains("<script"));
        assert!(!clean.to_lowercase().contains("foreignobject"));
        assert!(!clean.to_lowercase().contains("onload"));
        assert!(!clean.to_lowercase().contains("onclick"));
        assert!(!clean.to_lowercase().contains("javascript:"));
        assert!(!clean.to_lowercase().contains("https://evil.test"));
        assert!(!clean.to_lowercase().contains("@import"));
        assert!(clean.contains("xmlns=\"http://www.w3.org/2000/svg\""));
        assert!(clean.contains("fill=\"url(#g)\""));
        assert!(clean.contains("<animate"));
        assert!(clean.contains("@keyframes spin"));
        assert!(svg_has_animation(&clean));
        assert_eq!(w, 640.0);
        assert_eq!(h, 320.0);
    }

    #[test]
    fn wraps_bare_svg_elements_and_injects_viewbox() {
        let (clean, w, h) =
            sanitize_svg(r#"<circle cx="50" cy="50" r="40" fill="cyan"/>"#).unwrap();
        assert!(clean.starts_with("<svg"));
        assert!(clean.contains("viewBox=\"0 0 400 300\""));
        assert!(!svg_has_animation(&clean));
        assert_eq!((w, h), (640.0, 480.0));
    }
}
