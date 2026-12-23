-- Add optional `animation` parameter to the built-in `draw_svg` (Canvas Sketch)
-- Prop so the model can pick an animated canvas presentation (ink reveal,
-- gentle float, arcane pulse, metallic shimmer, holographic scanline, or static).

UPDATE props
SET
    description = 'Draw a custom SVG illustration, tactical map, floor plan, arcane sigil, crest, clue sketch, or diagram and render it on an animated interactive canvas inside the chat. Provide clean, self-contained <svg viewBox="0 0 400 300" xmlns="http://www.w3.org/2000/svg">...</svg> markup using vector shapes, paths, gradients, and text (no external URLs or scripts).',
    parameters_json = '[{"name":"title","label":"Title","description":"Short title for the sketch, map, or illustration","kind":"text","required":true,"options":[]},{"name":"svg","label":"SVG Markup","description":"Self-contained <svg viewBox=\"0 0 400 300\" xmlns=\"http://www.w3.org/2000/svg\">...</svg> vector drawing","kind":"text","required":true,"options":[]},{"name":"background","label":"Backdrop","description":"Canvas backdrop style behind the drawing","kind":"enum","required":false,"options":["dark","light","parchment","blueprint","transparent"]},{"name":"animation","label":"Animation","description":"Short canvas reveal or subtle ambient motion effect","kind":"enum","required":false,"options":["reveal","shimmer","pulse","float","scan","none"]},{"name":"caption","label":"Caption","description":"Optional short caption or map legend shown under the canvas","kind":"text","required":false,"options":[]}]',
    updated_at = '2026-01-01T00:00:00Z'
WHERE id = '00000000-0000-4000-8000-000000000007' AND slug = 'draw_svg';
