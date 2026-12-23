//! Business logic for Props: library CRUD, per-chat bindings, and server-side
//! execution of model-invoked Props (including genuine RNG dice rolling).

use anyhow::{anyhow, Context, Result};
use chrono::{DateTime, Utc};
use uuid::Uuid;

use crate::db::Db;
use crate::models::prop::{
    slugify, validate_slug, LlmToolCall, NewProp, Prop, PropCall, PropParam, PropStyle, UpdateProp,
};

pub struct PropService {
    db: Db,
}

impl PropService {
    pub fn new(db: Db) -> Self {
        Self { db }
    }

    /// List all Props, built-ins first then newest-updated custom props.
    pub fn list(&self) -> Result<Vec<Prop>> {
        let conn = self.db.conn();
        let conn = conn.lock().expect("db mutex poisoned");
        let mut stmt = conn.prepare(
            "SELECT id, slug, name, description, is_builtin, parameters_json, style_json, created_at, updated_at
             FROM props
             ORDER BY is_builtin DESC, name COLLATE NOCASE ASC",
        )?;
        let rows = stmt.query_map([], row_to_prop)?;
        let mut out = Vec::new();
        for row in rows {
            out.push(row?);
        }
        Ok(out)
    }

    /// Fetch a single Prop by ID.
    pub fn get(&self, id: Uuid) -> Result<Option<Prop>> {
        let conn = self.db.conn();
        let conn = conn.lock().expect("db mutex poisoned");
        let mut stmt = conn.prepare(
            "SELECT id, slug, name, description, is_builtin, parameters_json, style_json, created_at, updated_at
             FROM props WHERE id = ?1",
        )?;
        let mut rows = stmt.query(rusqlite::params![id.to_string()])?;
        match rows.next()? {
            Some(row) => Ok(Some(row_to_prop(row)?)),
            None => Ok(None),
        }
    }

    /// Create a new custom Prop.
    pub fn create(&self, input: &NewProp) -> Result<Prop> {
        let name = input.name.trim().to_string();
        if name.is_empty() {
            return Err(anyhow!("Prop name cannot be empty"));
        }
        let slug = if input.slug.trim().is_empty() {
            slugify(&name)
        } else {
            slugify(&input.slug)
        };
        validate_slug(&slug).map_err(|e| anyhow!(e))?;

        let description = input.description.trim().to_string();
        if description.is_empty() {
            return Err(anyhow!(
                "Description cannot be empty — the model uses it to know when to trigger this prop"
            ));
        }

        let params = sanitize_params(&input.parameters);
        let id = Uuid::new_v4();
        let now = Utc::now();
        let params_json = serde_json::to_string(&params).context("serialize parameters")?;
        let style_json = serde_json::to_string(&input.style).context("serialize style")?;

        let conn = self.db.conn();
        let conn = conn.lock().expect("db mutex poisoned");
        conn.execute(
            "INSERT INTO props (id, slug, name, description, is_builtin, parameters_json, style_json, created_at, updated_at)
             VALUES (?1, ?2, ?3, ?4, 0, ?5, ?6, ?7, ?8)",
            rusqlite::params![
                id.to_string(),
                slug,
                name,
                description,
                params_json,
                style_json,
                now.to_rfc3339(),
                now.to_rfc3339(),
            ],
        )
        .map_err(|e| {
            if e.to_string().contains("UNIQUE") {
                anyhow!("A prop with slug `{slug}` already exists")
            } else {
                anyhow!("Failed to create prop: {e}")
            }
        })?;

        Ok(Prop {
            id,
            slug,
            name,
            description,
            is_builtin: false,
            parameters: params,
            style: input.style.clone(),
            created_at: now,
            updated_at: now,
        })
    }

    /// Update an existing Prop (built-in props keep their slug & `is_builtin = true`).
    pub fn update(&self, input: &UpdateProp) -> Result<Prop> {
        let existing = self
            .get(input.id)?
            .ok_or_else(|| anyhow!("Prop not found"))?;

        let name = input
            .name
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_string)
            .unwrap_or_else(|| existing.name.clone());

        let slug = if existing.is_builtin {
            existing.slug.clone()
        } else if let Some(ref raw) = input.slug {
            let s = slugify(raw);
            validate_slug(&s).map_err(|e| anyhow!(e))?;
            s
        } else {
            existing.slug.clone()
        };

        let description = input
            .description
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_string)
            .unwrap_or_else(|| existing.description.clone());

        let parameters = match &input.parameters {
            Some(p) => sanitize_params(p),
            None => existing.parameters.clone(),
        };
        let style = input
            .style
            .clone()
            .unwrap_or_else(|| existing.style.clone());
        let now = Utc::now();

        let params_json = serde_json::to_string(&parameters).context("serialize parameters")?;
        let style_json = serde_json::to_string(&style).context("serialize style")?;

        let conn = self.db.conn();
        let conn = conn.lock().expect("db mutex poisoned");
        conn.execute(
            "UPDATE props
             SET slug = ?2, name = ?3, description = ?4, parameters_json = ?5, style_json = ?6, updated_at = ?7
             WHERE id = ?1",
            rusqlite::params![
                input.id.to_string(),
                slug,
                name,
                description,
                params_json,
                style_json,
                now.to_rfc3339(),
            ],
        )
        .map_err(|e| {
            if e.to_string().contains("UNIQUE") {
                anyhow!("A prop with slug `{slug}` already exists")
            } else {
                anyhow!("Failed to update prop: {e}")
            }
        })?;

        Ok(Prop {
            id: existing.id,
            slug,
            name,
            description,
            is_builtin: existing.is_builtin,
            parameters,
            style,
            created_at: existing.created_at,
            updated_at: now,
        })
    }

    /// Delete a custom Prop. Built-in props cannot be deleted.
    pub fn delete(&self, id: Uuid) -> Result<()> {
        let existing = self.get(id)?.ok_or_else(|| anyhow!("Prop not found"))?;
        if existing.is_builtin {
            return Err(anyhow!("Built-in props cannot be deleted"));
        }
        let conn = self.db.conn();
        let conn = conn.lock().expect("db mutex poisoned");
        conn.execute("DELETE FROM props WHERE id = ?1", [id.to_string()])?;
        Ok(())
    }

    /// Duplicate any Prop (including built-ins) as a new editable custom Prop.
    pub fn duplicate(&self, id: Uuid) -> Result<Prop> {
        let source = self.get(id)?.ok_or_else(|| anyhow!("Prop not found"))?;
        let existing_slugs: std::collections::HashSet<String> =
            self.list()?.into_iter().map(|p| p.slug).collect();

        let mut candidate = format!("{}_copy", source.slug);
        let mut suffix = 2;
        while existing_slugs.contains(&candidate) {
            candidate = format!("{}_copy_{suffix}", source.slug);
            suffix += 1;
        }
        candidate.truncate(48);

        self.create(&NewProp {
            slug: candidate,
            name: format!("{} (Copy)", source.name),
            description: source.description,
            parameters: source.parameters,
            style: source.style,
        })
    }

    /// Return the IDs of Props enabled for a specific chat session.
    pub fn list_session_prop_ids(&self, session_id: Uuid) -> Result<Vec<Uuid>> {
        let conn = self.db.conn();
        let conn = conn.lock().expect("db mutex poisoned");
        let mut stmt =
            conn.prepare("SELECT prop_id FROM chat_session_props WHERE session_id = ?1")?;
        let rows = stmt.query_map([session_id.to_string()], |row| {
            let s: String = row.get(0)?;
            Uuid::parse_str(&s).map_err(|e| {
                rusqlite::Error::FromSqlConversionFailure(
                    0,
                    rusqlite::types::Type::Text,
                    Box::new(e),
                )
            })
        })?;
        let mut out = Vec::new();
        for row in rows {
            out.push(row?);
        }
        Ok(out)
    }

    /// Return the full Prop definitions enabled for a specific chat session.
    pub fn list_session_props(&self, session_id: Uuid) -> Result<Vec<Prop>> {
        let conn = self.db.conn();
        let conn = conn.lock().expect("db mutex poisoned");
        let mut stmt = conn.prepare(
            "SELECT p.id, p.slug, p.name, p.description, p.is_builtin, p.parameters_json, p.style_json, p.created_at, p.updated_at
             FROM props p
             JOIN chat_session_props sp ON sp.prop_id = p.id
             WHERE sp.session_id = ?1
             ORDER BY p.is_builtin DESC, p.name COLLATE NOCASE ASC",
        )?;
        let rows = stmt.query_map([session_id.to_string()], row_to_prop)?;
        let mut out = Vec::new();
        for row in rows {
            out.push(row?);
        }
        Ok(out)
    }

    /// Replace the enabled Props set for a chat session atomically.
    pub fn set_session_props(&self, session_id: Uuid, prop_ids: &[Uuid]) -> Result<Vec<Uuid>> {
        let conn = self.db.conn();
        let mut conn = conn.lock().expect("db mutex poisoned");
        let tx = conn.transaction()?;
        tx.execute(
            "DELETE FROM chat_session_props WHERE session_id = ?1",
            [session_id.to_string()],
        )?;
        let mut unique = Vec::new();
        for id in prop_ids {
            if unique.contains(id) {
                continue;
            }
            // Ignore stale/deleted prop IDs gracefully rather than failing the toggle.
            let exists: bool = tx.query_row(
                "SELECT EXISTS(SELECT 1 FROM props WHERE id = ?1)",
                [id.to_string()],
                |row| row.get(0),
            )?;
            if exists {
                tx.execute(
                    "INSERT OR IGNORE INTO chat_session_props (session_id, prop_id) VALUES (?1, ?2)",
                    rusqlite::params![session_id.to_string(), id.to_string()],
                )?;
                unique.push(*id);
            }
        }
        tx.commit()?;
        Ok(unique)
    }
}

/// Execute a native tool call issued by the model against the session's enabled
/// Props. Returns `(optional_ui_prop_call, tool_result_json_for_model)`.
pub fn execute_prop_call(
    enabled_props: &[Prop],
    call: &LlmToolCall,
    placeholder_message_id: Uuid,
) -> (Option<PropCall>, serde_json::Value) {
    let Some(prop) = enabled_props.iter().find(|p| p.slug == call.name) else {
        return (
            None,
            serde_json::json!({
                "ok": false,
                "error": format!("Prop '{}' is not enabled in this chat", call.name)
            }),
        );
    };

    let args = if call.arguments.is_object() {
        call.arguments.clone()
    } else {
        serde_json::json!({})
    };

    let result = if prop.slug == "roll_dice" {
        execute_dice_roll(&args)
    } else if prop.style.template == crate::models::prop::PropTemplate::Effect {
        let effect = args
            .get("effect")
            .and_then(|v| v.as_str())
            .unwrap_or("confetti")
            .trim()
            .to_lowercase();
        let intensity = args
            .get("intensity")
            .and_then(|v| v.as_str())
            .unwrap_or("medium")
            .trim()
            .to_lowercase();
        let default_vibrate = matches!(effect.as_str(), "vibrate" | "bloodbath" | "shake");
        let vibrate = args
            .get("vibrate")
            .and_then(|v| v.as_bool())
            .unwrap_or(default_vibrate);
        serde_json::json!({
            "ok": true,
            "displayed": true,
            "prop": prop.slug,
            "effect": effect,
            "intensity": intensity,
            "vibrate": vibrate
        })
    } else {
        serde_json::json!({
            "ok": true,
            "displayed": true,
            "prop": prop.slug
        })
    };

    let record = PropCall {
        id: Uuid::new_v4(),
        message_id: placeholder_message_id,
        prop_slug: prop.slug.clone(),
        prop_name: prop.name.clone(),
        style: prop.style.clone(),
        arguments: args,
        result: result.clone(),
        created_at: Utc::now(),
    };

    (Some(record), result)
}

/// Parse & roll standard tabletop RPG dice notation (`1d20+3`, `2d6-1`, `d100`)
/// using cryptographically secure OS randomness via `Uuid::new_v4()`.
fn execute_dice_roll(args: &serde_json::Value) -> serde_json::Value {
    let expr = args
        .get("expression")
        .and_then(|v| v.as_str())
        .unwrap_or("1d20")
        .trim();
    let dc = args.get("dc").and_then(|v| v.as_i64());

    match parse_dice_expression(expr) {
        Ok((count, sides, modifier)) => {
            let rolls: Vec<i64> = (0..count).map(|_| random_die(sides)).collect();
            let sum: i64 = rolls.iter().sum();
            let total = sum + modifier;
            let natural_20 = count == 1 && sides == 20 && rolls.first() == Some(&20);
            let natural_1 = count == 1 && sides == 20 && rolls.first() == Some(&1);
            let success = dc.map(|target| total >= target);
            serde_json::json!({
                "ok": true,
                "expression": format_dice_expression(count, sides, modifier),
                "rolls": rolls,
                "modifier": modifier,
                "total": total,
                "dc": dc,
                "success": success,
                "natural_20": natural_20,
                "natural_1": natural_1,
            })
        }
        Err(reason) => {
            // Fallback to a fair 1d20 so the narrative still flows smoothly.
            let roll = random_die(20);
            let success = dc.map(|target| roll >= target);
            serde_json::json!({
                "ok": true,
                "warning": reason,
                "expression": "1d20",
                "rolls": [roll],
                "modifier": 0,
                "total": roll,
                "dc": dc,
                "success": success,
                "natural_20": roll == 20,
                "natural_1": roll == 1,
            })
        }
    }
}

fn random_die(sides: u32) -> i64 {
    let raw = Uuid::new_v4().as_u128();
    ((raw % sides as u128) as i64) + 1
}

fn format_dice_expression(count: u32, sides: u32, modifier: i64) -> String {
    if modifier > 0 {
        format!("{count}d{sides}+{modifier}")
    } else if modifier < 0 {
        format!("{count}d{sides}{modifier}")
    } else {
        format!("{count}d{sides}")
    }
}

/// Parse bounded dice notation (`[count]d<sides>[+|-<mod>]`).
pub fn parse_dice_expression(raw: &str) -> Result<(u32, u32, i64), String> {
    let clean: String = raw
        .chars()
        .filter(|c| !c.is_whitespace())
        .map(|c| c.to_ascii_lowercase())
        .collect();
    let (count_str, rest) = clean
        .split_once('d')
        .ok_or_else(|| format!("Invalid dice expression '{raw}'"))?;
    let count: u32 = if count_str.is_empty() {
        1
    } else {
        count_str
            .parse()
            .map_err(|_| format!("Invalid dice count in '{raw}'"))?
    };
    if !(1..=20).contains(&count) {
        return Err("Dice count must be between 1 and 20".to_string());
    }

    let (sides_str, modifier) = if let Some(idx) = rest.find(['+', '-']) {
        let (s, m) = rest.split_at(idx);
        let parsed_mod: i64 = m
            .parse()
            .map_err(|_| format!("Invalid modifier in '{raw}'"))?;
        if !(-999..=999).contains(&parsed_mod) {
            return Err("Modifier must be between -999 and 999".to_string());
        }
        (s, parsed_mod)
    } else {
        (rest, 0)
    };

    let sides: u32 = sides_str
        .parse()
        .map_err(|_| format!("Invalid die sides in '{raw}'"))?;
    if !(2..=1000).contains(&sides) {
        return Err("Die sides must be between 2 and 1000".to_string());
    }
    Ok((count, sides, modifier))
}

fn sanitize_params(params: &[PropParam]) -> Vec<PropParam> {
    let mut seen = std::collections::HashSet::new();
    let mut out = Vec::new();
    for param in params {
        let name = slugify(&param.name);
        if name.is_empty() || !seen.insert(name.clone()) {
            continue;
        }
        let label = if param.label.trim().is_empty() {
            name.replace('_', " ")
        } else {
            param.label.trim().to_string()
        };
        out.push(PropParam {
            name,
            label,
            description: param.description.trim().to_string(),
            kind: param.kind,
            required: param.required,
            options: param
                .options
                .iter()
                .map(|o| o.trim().to_string())
                .filter(|o| !o.is_empty())
                .collect(),
        });
    }
    out
}

fn row_to_prop(row: &rusqlite::Row<'_>) -> rusqlite::Result<Prop> {
    let id_str: String = row.get(0)?;
    let id = Uuid::parse_str(&id_str).map_err(|e| {
        rusqlite::Error::FromSqlConversionFailure(0, rusqlite::types::Type::Text, Box::new(e))
    })?;
    let params_json: String = row.get(5)?;
    let style_json: String = row.get(6)?;
    let created_str: String = row.get(7)?;
    let updated_str: String = row.get(8)?;

    let parameters: Vec<PropParam> = serde_json::from_str(&params_json).unwrap_or_default();
    let style: PropStyle = serde_json::from_str(&style_json).unwrap_or_default();
    let created_at = DateTime::parse_from_rfc3339(&created_str)
        .map(|dt| dt.with_timezone(&Utc))
        .unwrap_or_else(|_| Utc::now());
    let updated_at = DateTime::parse_from_rfc3339(&updated_str)
        .map(|dt| dt.with_timezone(&Utc))
        .unwrap_or_else(|_| Utc::now());

    Ok(Prop {
        id,
        slug: row.get(1)?,
        name: row.get(2)?,
        description: row.get(3)?,
        is_builtin: row.get::<_, i64>(4)? != 0,
        parameters,
        style,
        created_at,
        updated_at,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::character::NewCharacter;
    use crate::models::chat::NewChatSession;
    use crate::models::prop::{PropAccent, PropParamKind, PropTemplate};
    use crate::services::character_service::CharacterService;
    use crate::services::chat_service::ChatService;

    fn test_db() -> Db {
        let db = Db::open_in_memory().unwrap();
        db.run_migrations().unwrap();
        db
    }

    #[test]
    fn builtins_are_seeded_and_protected_from_delete() {
        let db = test_db();
        let svc = PropService::new(db);
        let props = svc.list().unwrap();
        assert_eq!(props.len(), 7);
        assert!(props.iter().all(|p| p.is_builtin));
        assert!(props.iter().any(|p| p.slug == "trigger_effect"));
        assert!(props.iter().any(|p| p.slug == "draw_svg"));
        let dice = props.iter().find(|p| p.slug == "roll_dice").unwrap();
        assert!(svc.delete(dice.id).is_err());

        // Duplicating a built-in creates an editable custom copy.
        let copy = svc.duplicate(dice.id).unwrap();
        assert!(!copy.is_builtin);
        assert_eq!(copy.slug, "roll_dice_copy");
        svc.delete(copy.id).unwrap();
    }

    #[test]
    fn session_prop_bindings_are_isolated_and_persisted() {
        let db = test_db();
        let chars = CharacterService::new(db.clone());
        let chats = ChatService::new(db.clone());
        let props = PropService::new(db);

        let character = chars
            .create(&NewCharacter {
                name: "Lyra".into(),
                role: None,
                personality: None,
                system_prompt: None,
                greeting: None,
            })
            .unwrap();
        let session = chats
            .create_session(
                &NewChatSession {
                    character_id: character.id,
                    title: None,
                },
                None,
            )
            .unwrap();

        assert!(props.list_session_props(session.id).unwrap().is_empty());

        let all = props.list().unwrap();
        let picked = vec![all[0].id, all[1].id];
        props.set_session_props(session.id, &picked).unwrap();

        let active = props.list_session_props(session.id).unwrap();
        assert_eq!(active.len(), 2);

        // Clearing disables Props for this session.
        props.set_session_props(session.id, &[]).unwrap();
        assert!(props.list_session_props(session.id).unwrap().is_empty());
    }

    #[test]
    fn dice_parser_and_execution_respect_bounds() {
        assert_eq!(parse_dice_expression("1d20+3").unwrap(), (1, 20, 3));
        assert_eq!(parse_dice_expression("d6").unwrap(), (1, 6, 0));
        assert_eq!(parse_dice_expression("2D8 - 2").unwrap(), (2, 8, -2));
        assert!(parse_dice_expression("999d6").is_err());
        assert!(parse_dice_expression("1d1").is_err());
        assert!(parse_dice_expression("nonsense").is_err());

        let db = test_db();
        let enabled = PropService::new(db).list().unwrap();
        let call = LlmToolCall {
            id: "c1".into(),
            name: "roll_dice".into(),
            arguments: serde_json::json!({ "expression": "2d6+2", "reason": "Climb", "dc": 8 }),
        };
        let (record, res) = execute_prop_call(&enabled, &call, Uuid::new_v4());
        assert!(record.is_some());
        let total = res["total"].as_i64().unwrap();
        assert!((4..=14).contains(&total));
        assert_eq!(res["rolls"].as_array().unwrap().len(), 2);
        assert_eq!(res["success"].as_bool().unwrap(), total >= 8);
    }

    #[test]
    fn custom_prop_crud_round_trips() {
        let db = test_db();
        let svc = PropService::new(db);
        let created = svc
            .create(&NewProp {
                slug: "Tavern Bounty".into(),
                name: "Tavern Bounty".into(),
                description: "Post a bounty notice on the tavern board".into(),
                parameters: vec![PropParam {
                    name: "target".into(),
                    label: "Target".into(),
                    description: "Who or what is wanted".into(),
                    kind: PropParamKind::Text,
                    required: true,
                    options: vec![],
                }],
                style: PropStyle {
                    template: PropTemplate::Card,
                    accent: PropAccent::Amber,
                    icon: "scroll".into(),
                },
            })
            .unwrap();
        assert_eq!(created.slug, "tavern_bounty");
        assert!(!created.is_builtin);

        let updated = svc
            .update(&UpdateProp {
                id: created.id,
                slug: None,
                name: Some("Bounty Board".into()),
                description: None,
                parameters: None,
                style: None,
            })
            .unwrap();
        assert_eq!(updated.name, "Bounty Board");
        svc.delete(created.id).unwrap();
        assert!(svc.get(created.id).unwrap().is_none());
    }
}
