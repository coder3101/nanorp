-- Props (immersive chat tools) library, per-session opt-in bindings, and
-- persisted prop invocations on assistant messages.

CREATE TABLE props (
    id              TEXT PRIMARY KEY,
    slug            TEXT NOT NULL UNIQUE,
    name            TEXT NOT NULL,
    description     TEXT NOT NULL,
    is_builtin      INTEGER NOT NULL DEFAULT 0,
    parameters_json TEXT NOT NULL,
    style_json      TEXT NOT NULL,
    created_at      TEXT NOT NULL,
    updated_at      TEXT NOT NULL
);

CREATE TABLE chat_session_props (
    session_id TEXT NOT NULL REFERENCES chat_sessions(id) ON DELETE CASCADE,
    prop_id    TEXT NOT NULL REFERENCES props(id) ON DELETE CASCADE,
    PRIMARY KEY (session_id, prop_id)
);

CREATE TABLE message_prop_calls (
    id             TEXT PRIMARY KEY,
    message_id     TEXT NOT NULL REFERENCES messages(id) ON DELETE CASCADE,
    prop_slug      TEXT NOT NULL,
    prop_name      TEXT NOT NULL,
    style_json     TEXT NOT NULL,
    arguments_json TEXT NOT NULL,
    result_json    TEXT NOT NULL,
    sequence       INTEGER NOT NULL DEFAULT 0,
    created_at     TEXT NOT NULL
);

CREATE INDEX idx_message_prop_calls_message_seq
    ON message_prop_calls(message_id, sequence ASC);

CREATE INDEX idx_chat_session_props_session
    ON chat_session_props(session_id);

-- Seed the 5 curated built-in Props with stable UUIDs.
INSERT OR IGNORE INTO props (id, slug, name, description, is_builtin, parameters_json, style_json, created_at, updated_at) VALUES
(
    '00000000-0000-4000-8000-000000000001',
    'set_scene',
    'Scene Banner',
    'Set or update the current roleplay scene when the location, time of day, weather, or atmosphere meaningfully shifts. Displays an atmospheric scene banner and updates the live scene bar.',
    1,
    '[{"name":"location","label":"Location","description":"Name of the current place or setting","kind":"text","required":true,"options":[]},{"name":"time_of_day","label":"Time","description":"Time of day (e.g. Dawn, Midnight, Late Afternoon)","kind":"text","required":false,"options":[]},{"name":"weather","label":"Weather","description":"Weather or environmental cue (e.g. Heavy Rain, Neon Fog, Candlelit)","kind":"text","required":false,"options":[]},{"name":"mood","label":"Mood","description":"Overall emotional atmosphere of the scene","kind":"enum","required":false,"options":["calm","warm","mysterious","tense","eerie","combat","triumphant"]},{"name":"summary","label":"Atmosphere","description":"One short evocative sentence describing the scene","kind":"text","required":false,"options":[]}]',
    '{"template":"scene","accent":"cyan","icon":"map"}',
    '2026-01-01T00:00:00Z',
    '2026-01-01T00:00:00Z'
),
(
    '00000000-0000-4000-8000-000000000002',
    'roll_dice',
    'Dice Roll',
    'Roll real server-side dice for uncertain actions, skill checks, combat, or chance events. Use standard dice notation like 1d20+3 or 2d6. Always narrate the story based on the actual roll result returned.',
    1,
    '[{"name":"expression","label":"Dice","description":"Dice notation such as 1d20, 1d20+4, 2d6+1, or 1d100","kind":"text","required":true,"options":[]},{"name":"reason","label":"Check","description":"Short label for what is being attempted (e.g. Stealth check, Lockpicking)","kind":"text","required":true,"options":[]},{"name":"dc","label":"Difficulty (DC)","description":"Optional target number to meet or beat for success","kind":"number","required":false,"options":[]}]',
    '{"template":"dice","accent":"amber","icon":"dice"}',
    '2026-01-01T00:00:00Z',
    '2026-01-01T00:00:00Z'
),
(
    '00000000-0000-4000-8000-000000000003',
    'update_status',
    'Status & HUD',
    'Update visible character or story status meters (health, relationship affinity, mood, current objective, or notable items) when something changes meaningfully. Renders an inline status card and updates the live HUD.',
    1,
    '[{"name":"subject","label":"Subject","description":"Character or party name this status belongs to","kind":"text","required":true,"options":[]},{"name":"mood","label":"Mood","description":"Current emotional state or condition","kind":"text","required":false,"options":[]},{"name":"health","label":"Health","description":"Optional health percentage from 0 to 100","kind":"number","required":false,"options":[]},{"name":"affinity","label":"Affinity","description":"Optional trust or relationship score from 0 to 100","kind":"number","required":false,"options":[]},{"name":"objective","label":"Objective","description":"Current active goal or quest","kind":"text","required":false,"options":[]},{"name":"items","label":"Items","description":"Notable carried items or clues","kind":"list","required":false,"options":[]}]',
    '{"template":"status","accent":"emerald","icon":"heart"}',
    '2026-01-01T00:00:00Z',
    '2026-01-01T00:00:00Z'
),
(
    '00000000-0000-4000-8000-000000000004',
    'offer_choices',
    'Story Choices',
    'Present 2 to 4 distinct, clickable action choices at a key branching moment so the player can click one to continue the story.',
    1,
    '[{"name":"prompt","label":"Prompt","description":"Optional short question above the choices (e.g. What do you do?)","kind":"text","required":false,"options":[]},{"name":"choices","label":"Choices","description":"2 to 4 concise player action choices","kind":"list","required":true,"options":[]}]',
    '{"template":"choices","accent":"violet","icon":"compass"}',
    '2026-01-01T00:00:00Z',
    '2026-01-01T00:00:00Z'
),
(
    '00000000-0000-4000-8000-000000000005',
    'show_artifact',
    'In-World Artifact',
    'Reveal an in-world document, parchment letter, terminal readout, classified dossier, book excerpt, or key item as a richly styled card inside the chat.',
    1,
    '[{"name":"title","label":"Title","description":"Title or heading of the document or item","kind":"text","required":true,"options":[]},{"name":"kind","label":"Style","description":"Visual presentation style for this artifact","kind":"enum","required":false,"options":["letter","note","terminal","dossier","item","book"]},{"name":"body","label":"Content","description":"The text or description shown inside the artifact","kind":"text","required":true,"options":[]},{"name":"author","label":"Attribution","description":"Optional sender, author, source system, or subtitle","kind":"text","required":false,"options":[]}]',
    '{"template":"artifact","accent":"rose","icon":"scroll"}',
    '2026-01-01T00:00:00Z',
    '2026-01-01T00:00:00Z'
);
