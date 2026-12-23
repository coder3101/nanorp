-- Enhance `draw_svg` (Canvas Sketch) tool instructions so models know they can
-- author rich free-form animations like a vector GIF using native SVG SMIL
-- (`<animate>`, `<animateTransform>`, `<animateMotion>`) or `<style>@keyframes`.

UPDATE props
SET
    description = 'Draw a custom SVG illustration, animated scene, tactical map, floor plan, arcane sigil, crest, or diagram rendered live in the chat like a crisp vector GIF. You can freely animate elements with native SVG <animate>, <animateTransform>, <animateMotion>, or <style>@keyframes (e.g. flickering flames, rotating runes, pulsing radar blips, twinkling stars, drifting smoke). Always provide self-contained <svg viewBox="0 0 400 300" xmlns="http://www.w3.org/2000/svg">...</svg> markup with no external URLs or scripts.',
    parameters_json = '[{"name":"title","label":"Title","description":"Short title for the sketch, map, or animated scene","kind":"text","required":true,"options":[]},{"name":"svg","label":"SVG Markup","description":"Self-contained <svg viewBox=\"0 0 400 300\" xmlns=\"http://www.w3.org/2000/svg\">...</svg> drawing — supports native <animate>, <animateTransform>, <animateMotion>, and <style>@keyframes for GIF-like animation","kind":"text","required":true,"options":[]},{"name":"background","label":"Backdrop","description":"Canvas backdrop style behind the drawing","kind":"enum","required":false,"options":["dark","light","parchment","blueprint","transparent"]},{"name":"caption","label":"Caption","description":"Optional short caption or map legend shown under the canvas","kind":"text","required":false,"options":[]}]',
    updated_at = '2026-01-01T00:00:00Z'
WHERE id = '00000000-0000-4000-8000-000000000007' AND slug = 'draw_svg';
