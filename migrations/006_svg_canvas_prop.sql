-- Seed the built-in Canvas Sketch prop so the model can generate self-contained
-- SVG illustrations, maps, sigils, or diagrams that NanoRP safely rasterizes
-- onto an interactive HTML5 <canvas> inside the chat window.

INSERT OR IGNORE INTO props (id, slug, name, description, is_builtin, parameters_json, style_json, created_at, updated_at) VALUES
(
    '00000000-0000-4000-8000-000000000007',
    'draw_svg',
    'Canvas Sketch',
    'Draw a custom SVG illustration, tactical map, floor plan, arcane sigil, crest, clue sketch, or diagram and render it on an interactive canvas inside the chat. Provide clean, self-contained <svg viewBox="0 0 400 300" xmlns="http://www.w3.org/2000/svg">...</svg> markup using vector shapes, paths, gradients, and text (no external URLs or scripts).',
    1,
    '[{"name":"title","label":"Title","description":"Short title for the sketch, map, or illustration","kind":"text","required":true,"options":[]},{"name":"svg","label":"SVG Markup","description":"Self-contained <svg viewBox=\"0 0 400 300\" xmlns=\"http://www.w3.org/2000/svg\">...</svg> vector drawing","kind":"text","required":true,"options":[]},{"name":"background","label":"Backdrop","description":"Canvas backdrop style behind the drawing","kind":"enum","required":false,"options":["dark","light","parchment","blueprint","transparent"]},{"name":"caption","label":"Caption","description":"Optional short caption or map legend shown under the canvas","kind":"text","required":false,"options":[]}]',
    '{"template":"canvas","accent":"cyan","icon":"palette"}',
    '2026-01-01T00:00:00Z',
    '2026-01-01T00:00:00Z'
);
