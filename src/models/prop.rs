//! Props — optional, model-callable visual tools that enrich the roleplay chat
//! window (scene banners, server-rolled dice, status HUDs, interactive story
//! choices, in-world artifacts, and user-defined visual cards).

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

/// A reusable Prop (built-in or user-created) that can be enabled per chat
/// session and exposed to the LLM as a native tool.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Prop {
    pub id: Uuid,
    /// Unique tool function name sent to the LLM (e.g. `set_scene`, `roll_dice`).
    pub slug: String,
    /// Human-friendly display title.
    pub name: String,
    /// Guidance shown to the model explaining when and how to invoke this prop.
    pub description: String,
    /// True for curated built-in props seeded by NanoRP.
    pub is_builtin: bool,
    /// Typed parameters converted into JSON Schema for OpenAI/Ollama tool defs.
    pub parameters: Vec<PropParam>,
    /// Safe visual presentation preset (no arbitrary HTML/JS).
    pub style: PropStyle,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

/// Input for creating a new custom Prop.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NewProp {
    pub slug: String,
    pub name: String,
    pub description: String,
    pub parameters: Vec<PropParam>,
    pub style: PropStyle,
}

/// Input for updating an existing Prop.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UpdateProp {
    pub id: Uuid,
    pub slug: Option<String>,
    pub name: Option<String>,
    pub description: Option<String>,
    pub parameters: Option<Vec<PropParam>>,
    pub style: Option<PropStyle>,
}

/// Portable JSON import/export payload for a custom Prop.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PropDraft {
    pub slug: String,
    pub name: String,
    pub description: String,
    #[serde(default)]
    pub parameters: Vec<PropParam>,
    #[serde(default)]
    pub style: PropStyle,
}

/// One typed parameter in a Prop's JSON Schema.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PropParam {
    pub name: String,
    #[serde(default)]
    pub label: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub kind: PropParamKind,
    #[serde(default)]
    pub required: bool,
    #[serde(default)]
    pub options: Vec<String>,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum PropParamKind {
    #[default]
    Text,
    Number,
    Boolean,
    Enum,
    List,
}

impl PropParamKind {
    pub fn label(self) -> &'static str {
        match self {
            Self::Text => "Text",
            Self::Number => "Number",
            Self::Boolean => "Yes / No",
            Self::Enum => "Choices (Enum)",
            Self::List => "List of items",
        }
    }

    pub fn parse(s: &str) -> Self {
        match s {
            "number" => Self::Number,
            "boolean" => Self::Boolean,
            "enum" => Self::Enum,
            "list" => Self::List,
            _ => Self::Text,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Text => "text",
            Self::Number => "number",
            Self::Boolean => "boolean",
            Self::Enum => "enum",
            Self::List => "list",
        }
    }
}

/// Safe visual preset controlling how a Prop invocation renders in chat.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PropStyle {
    #[serde(default)]
    pub template: PropTemplate,
    #[serde(default)]
    pub accent: PropAccent,
    #[serde(default = "default_icon")]
    pub icon: String,
}

fn default_icon() -> String {
    "sparkles".to_string()
}

impl Default for PropStyle {
    fn default() -> Self {
        Self {
            template: PropTemplate::Card,
            accent: PropAccent::Cyan,
            icon: default_icon(),
        }
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum PropTemplate {
    Scene,
    Dice,
    Status,
    Choices,
    Artifact,
    Effect,
    Canvas,
    #[default]
    Card,
    Banner,
    Terminal,
    Meters,
}

impl PropTemplate {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Scene => "scene",
            Self::Dice => "dice",
            Self::Status => "status",
            Self::Choices => "choices",
            Self::Artifact => "artifact",
            Self::Effect => "effect",
            Self::Canvas => "canvas",
            Self::Card => "card",
            Self::Banner => "banner",
            Self::Terminal => "terminal",
            Self::Meters => "meters",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Scene => "Scene Banner",
            Self::Dice => "Dice Roll",
            Self::Status => "Status & HUD",
            Self::Choices => "Interactive Choices",
            Self::Artifact => "In-World Artifact",
            Self::Effect => "Stage Effect (Visual + Haptic)",
            Self::Canvas => "SVG Canvas",
            Self::Card => "Rich Card",
            Self::Banner => "Event Banner",
            Self::Terminal => "Terminal Readout",
            Self::Meters => "Stat Meters",
        }
    }

    pub fn parse(s: &str) -> Self {
        match s {
            "scene" => Self::Scene,
            "dice" => Self::Dice,
            "status" => Self::Status,
            "choices" => Self::Choices,
            "artifact" => Self::Artifact,
            "effect" => Self::Effect,
            "canvas" => Self::Canvas,
            "banner" => Self::Banner,
            "terminal" => Self::Terminal,
            "meters" => Self::Meters,
            _ => Self::Card,
        }
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum PropAccent {
    #[default]
    Cyan,
    Amber,
    Emerald,
    Rose,
    Violet,
    Slate,
}

impl PropAccent {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Cyan => "cyan",
            Self::Amber => "amber",
            Self::Emerald => "emerald",
            Self::Rose => "rose",
            Self::Violet => "violet",
            Self::Slate => "slate",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Cyan => "Cyan",
            Self::Amber => "Amber",
            Self::Emerald => "Emerald",
            Self::Rose => "Rose",
            Self::Violet => "Violet",
            Self::Slate => "Slate",
        }
    }

    pub fn parse(s: &str) -> Self {
        match s {
            "amber" => Self::Amber,
            "emerald" => Self::Emerald,
            "rose" => Self::Rose,
            "violet" => Self::Violet,
            "slate" => Self::Slate,
            _ => Self::Cyan,
        }
    }
}

/// Curated icon keys available for Props.
pub const PROP_ICONS: &[(&str, &str)] = &[
    ("sparkles", "Sparkles"),
    ("zap", "Zap / Stage Effect"),
    ("palette", "Palette / Canvas"),
    ("map", "Map / Scene"),
    ("dice", "Dice"),
    ("heart", "Heart / Status"),
    ("compass", "Compass / Choices"),
    ("scroll", "Scroll / Document"),
    ("terminal", "Terminal"),
    ("shield", "Shield"),
    ("flame", "Flame"),
    ("star", "Star"),
    ("gem", "Gem / Loot"),
    ("eye", "Eye / Clue"),
];

/// A single executed Prop invocation attached to an assistant message (both
/// streamed live and persisted in `message_prop_calls`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PropCall {
    pub id: Uuid,
    pub message_id: Uuid,
    pub prop_slug: String,
    pub prop_name: String,
    pub style: PropStyle,
    pub arguments: serde_json::Value,
    pub result: serde_json::Value,
    pub created_at: DateTime<Utc>,
}

/// Native LLM tool schema passed to OpenAI-compatible and Ollama APIs.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LlmToolDef {
    pub name: String,
    pub description: String,
    pub parameters: serde_json::Value,
}

/// A native tool call emitted by an LLM provider during streaming.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LlmToolCall {
    pub id: String,
    pub name: String,
    pub arguments: serde_json::Value,
}

impl Prop {
    /// Compile this Prop into a standard JSON Schema tool definition suitable
    /// for OpenAI `/v1/chat/completions` and Ollama `/api/chat`.
    pub fn to_tool_def(&self) -> LlmToolDef {
        let mut properties = serde_json::Map::new();
        let mut required = Vec::new();

        for param in &self.parameters {
            let key = param.name.trim();
            if key.is_empty() {
                continue;
            }
            let mut schema = serde_json::Map::new();
            match param.kind {
                PropParamKind::Text => {
                    schema.insert("type".into(), serde_json::json!("string"));
                }
                PropParamKind::Number => {
                    schema.insert("type".into(), serde_json::json!("number"));
                }
                PropParamKind::Boolean => {
                    schema.insert("type".into(), serde_json::json!("boolean"));
                }
                PropParamKind::Enum => {
                    schema.insert("type".into(), serde_json::json!("string"));
                    let opts: Vec<String> = param
                        .options
                        .iter()
                        .map(|o| o.trim().to_string())
                        .filter(|o| !o.is_empty())
                        .collect();
                    if !opts.is_empty() {
                        schema.insert("enum".into(), serde_json::json!(opts));
                    }
                }
                PropParamKind::List => {
                    schema.insert("type".into(), serde_json::json!("array"));
                    schema.insert("items".into(), serde_json::json!({ "type": "string" }));
                }
            }
            if !param.description.trim().is_empty() {
                schema.insert(
                    "description".into(),
                    serde_json::json!(param.description.trim()),
                );
            }
            properties.insert(key.to_string(), serde_json::Value::Object(schema));
            if param.required {
                required.push(key.to_string());
            }
        }

        let mut root = serde_json::Map::new();
        root.insert("type".into(), serde_json::json!("object"));
        root.insert("properties".into(), serde_json::Value::Object(properties));
        if !required.is_empty() {
            root.insert("required".into(), serde_json::json!(required));
        }

        LlmToolDef {
            name: self.slug.clone(),
            description: self.description.clone(),
            parameters: serde_json::Value::Object(root),
        }
    }
}

/// Convert a free-form label into a valid tool function slug (`[a-z][a-z0-9_]*`).
pub fn slugify(input: &str) -> String {
    let mut out = String::new();
    let mut prev_sep = false;
    for ch in input.trim().chars() {
        if ch.is_ascii_alphanumeric() {
            if prev_sep && !out.is_empty() {
                out.push('_');
            }
            out.push(ch.to_ascii_lowercase());
            prev_sep = false;
        } else {
            prev_sep = true;
        }
    }
    if out.chars().next().is_some_and(|c| c.is_ascii_digit()) {
        out.insert_str(0, "prop_");
    }
    out.truncate(48);
    out.trim_end_matches('_').to_string()
}

/// Validate a tool slug matches OpenAI/Ollama function name rules.
pub fn validate_slug(slug: &str) -> Result<(), String> {
    if slug.len() < 2 || slug.len() > 48 {
        return Err("Tool slug must be between 2 and 48 characters".to_string());
    }
    let mut chars = slug.chars();
    let first = chars.next().unwrap();
    if !first.is_ascii_lowercase() {
        return Err("Tool slug must start with a lowercase letter (a-z)".to_string());
    }
    if !chars.all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_') {
        return Err("Tool slug may only contain lowercase letters, numbers, and '_'".to_string());
    }
    Ok(())
}

/// Detect provider errors indicating that the selected model or endpoint does
/// not support native tool calling (e.g. Ollama's "does not support tools" or
/// OpenAI-compatible servers rejecting the `tools` parameter).
pub fn looks_like_tools_unsupported(error: &str) -> bool {
    let lower = error.to_lowercase();
    let needles = [
        "does not support tools",
        "doesn't support tools",
        "tools are not supported",
        "tools is not supported",
        "tool calling is not supported",
        "tool use is not supported",
        "function calling is not supported",
        "unsupported parameter: 'tools'",
        "unrecognized request argument supplied: tools",
        "unknown field `tools`",
        "not support function calling",
        "does not support function calling",
    ];
    needles.iter().any(|needle| lower.contains(needle))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn slugify_produces_valid_tool_names() {
        assert_eq!(slugify("Cast Spell!"), "cast_spell");
        assert_eq!(slugify("123 Magic"), "prop_123_magic");
        assert!(validate_slug(&slugify("Tavern Bounty Board")).is_ok());
        assert!(validate_slug("Bad-Slug").is_err());
        assert!(validate_slug("a").is_err());
    }

    #[test]
    fn prop_compiles_valid_json_schema() {
        let prop = Prop {
            id: Uuid::new_v4(),
            slug: "cast_spell".into(),
            name: "Cast Spell".into(),
            description: "Cast a magical spell".into(),
            is_builtin: false,
            parameters: vec![
                PropParam {
                    name: "spell".into(),
                    label: "Spell".into(),
                    description: "Spell name".into(),
                    kind: PropParamKind::Text,
                    required: true,
                    options: vec![],
                },
                PropParam {
                    name: "element".into(),
                    label: "Element".into(),
                    description: "Magic school".into(),
                    kind: PropParamKind::Enum,
                    required: false,
                    options: vec!["fire".into(), "ice".into()],
                },
                PropParam {
                    name: "targets".into(),
                    label: "Targets".into(),
                    description: "Affected targets".into(),
                    kind: PropParamKind::List,
                    required: false,
                    options: vec![],
                },
            ],
            style: PropStyle::default(),
            created_at: Utc::now(),
            updated_at: Utc::now(),
        };

        let def = prop.to_tool_def();
        assert_eq!(def.name, "cast_spell");
        assert_eq!(def.parameters["type"], "object");
        assert_eq!(def.parameters["required"], serde_json::json!(["spell"]));
        assert_eq!(
            def.parameters["properties"]["element"]["enum"],
            serde_json::json!(["fire", "ice"])
        );
        assert_eq!(def.parameters["properties"]["targets"]["type"], "array");
    }

    #[test]
    fn detects_unsupported_tool_calling_errors() {
        assert!(looks_like_tools_unsupported(
            "Ollama chat failed (400 Bad Request): {\"error\":\"registry.ollama.ai/library/gemma2:latest does not support tools\"}"
        ));
        assert!(looks_like_tools_unsupported(
            "Chat request failed (400): Unsupported parameter: 'tools'"
        ));
        assert!(!looks_like_tools_unsupported(
            "Chat request failed (Invalid API key)"
        ));
    }
}
