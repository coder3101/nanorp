-- Seed the built-in Stage Effect prop for full-screen visual & haptic effects
-- (confetti, hearts, bloodbath, screen shake, lightning flash, sparks, snow,
-- rain, and device vibration).

INSERT OR IGNORE INTO props (id, slug, name, description, is_builtin, parameters_json, style_json, created_at, updated_at) VALUES
(
    '00000000-0000-4000-8000-000000000006',
    'trigger_effect',
    'Stage Effect',
    'Trigger a brief full-screen visual effect and optional mobile vibration (haptics) for dramatic, celebratory, romantic, tense, or visceral story moments — such as confetti, floating hearts, bloodbath crimson splatter, screen shake, lightning flash, glowing sparks, snowfall, rain, or a haptic pulse. Use sparingly at emotional peaks.',
    1,
    '[{"name":"effect","label":"Effect","description":"Which on-screen visual/haptic effect to trigger","kind":"enum","required":true,"options":["confetti","hearts","bloodbath","shake","flash","sparks","snow","rain","vibrate"]},{"name":"intensity","label":"Intensity","description":"Strength and density of the effect","kind":"enum","required":false,"options":["subtle","medium","dramatic"]},{"name":"vibrate","label":"Vibrate","description":"Trigger mobile device vibration/haptics alongside the visual effect when supported","kind":"boolean","required":false,"options":[]},{"name":"caption","label":"Cue","description":"Optional short evocative cue shown on the inline effect badge","kind":"text","required":false,"options":[]}]',
    '{"template":"effect","accent":"rose","icon":"zap"}',
    '2026-01-01T00:00:00Z',
    '2026-01-01T00:00:00Z'
);
