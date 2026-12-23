//! Leptos server functions for Props (library CRUD, AI generation, and
//! per-chat session bindings).

use leptos::prelude::*;
use leptos::server_fn::codec::Json;
use uuid::Uuid;

use crate::models::prop::{NewProp, Prop, PropDraft, UpdateProp};

#[server(ListProps, "/api")]
pub async fn list_props() -> Result<Vec<Prop>, ServerFnError> {
    use crate::db::Db;
    use crate::services::prop_service::PropService;

    let db = use_context::<Db>().ok_or_else(|| ServerFnError::new("Database is not available"))?;
    tokio::task::spawn_blocking(move || PropService::new(db).list())
        .await
        .map_err(|e| ServerFnError::new(format!("Task failed: {e}")))?
        .map_err(|e| ServerFnError::new(e.to_string()))
}

#[server(CreateProp, "/api", input = Json)]
pub async fn create_prop(input: NewProp) -> Result<Prop, ServerFnError> {
    use crate::db::Db;
    use crate::services::prop_service::PropService;

    let db = use_context::<Db>().ok_or_else(|| ServerFnError::new("Database is not available"))?;
    tokio::task::spawn_blocking(move || PropService::new(db).create(&input))
        .await
        .map_err(|e| ServerFnError::new(format!("Task failed: {e}")))?
        .map_err(|e| ServerFnError::new(e.to_string()))
}

#[server(UpdatePropFn, "/api", input = Json)]
pub async fn update_prop(input: UpdateProp) -> Result<Prop, ServerFnError> {
    use crate::db::Db;
    use crate::services::prop_service::PropService;

    let db = use_context::<Db>().ok_or_else(|| ServerFnError::new("Database is not available"))?;
    tokio::task::spawn_blocking(move || PropService::new(db).update(&input))
        .await
        .map_err(|e| ServerFnError::new(format!("Task failed: {e}")))?
        .map_err(|e| ServerFnError::new(e.to_string()))
}

#[server(DeleteProp, "/api")]
pub async fn delete_prop(id: Uuid) -> Result<(), ServerFnError> {
    use crate::db::Db;
    use crate::services::prop_service::PropService;

    let db = use_context::<Db>().ok_or_else(|| ServerFnError::new("Database is not available"))?;
    tokio::task::spawn_blocking(move || PropService::new(db).delete(id))
        .await
        .map_err(|e| ServerFnError::new(format!("Task failed: {e}")))?
        .map_err(|e| ServerFnError::new(e.to_string()))
}

#[server(DuplicateProp, "/api")]
pub async fn duplicate_prop(id: Uuid) -> Result<Prop, ServerFnError> {
    use crate::db::Db;
    use crate::services::prop_service::PropService;

    let db = use_context::<Db>().ok_or_else(|| ServerFnError::new("Database is not available"))?;
    tokio::task::spawn_blocking(move || PropService::new(db).duplicate(id))
        .await
        .map_err(|e| ServerFnError::new(format!("Task failed: {e}")))?
        .map_err(|e| ServerFnError::new(e.to_string()))
}

#[server(GetSessionPropIds, "/api")]
pub async fn get_session_prop_ids(session_id: Uuid) -> Result<Vec<Uuid>, ServerFnError> {
    use crate::db::Db;
    use crate::services::prop_service::PropService;

    let db = use_context::<Db>().ok_or_else(|| ServerFnError::new("Database is not available"))?;
    tokio::task::spawn_blocking(move || PropService::new(db).list_session_prop_ids(session_id))
        .await
        .map_err(|e| ServerFnError::new(format!("Task failed: {e}")))?
        .map_err(|e| ServerFnError::new(e.to_string()))
}

#[server(SetSessionProps, "/api", input = Json)]
pub async fn set_session_props(
    session_id: Uuid,
    prop_ids: Vec<Uuid>,
) -> Result<Vec<Uuid>, ServerFnError> {
    use crate::db::Db;
    use crate::services::prop_service::PropService;

    let db = use_context::<Db>().ok_or_else(|| ServerFnError::new("Database is not available"))?;
    tokio::task::spawn_blocking(move || {
        PropService::new(db).set_session_props(session_id, &prop_ids)
    })
    .await
    .map_err(|e| ServerFnError::new(format!("Task failed: {e}")))?
    .map_err(|e| ServerFnError::new(e.to_string()))
}

/// Generate a custom Prop definition from a short natural-language idea using
/// any configured model, returning a draft for the user to review before saving.
#[server(GenerateProp, "/api", input = Json)]
pub async fn generate_prop(
    description: String,
    provider_id: Uuid,
    model: String,
) -> Result<PropDraft, ServerFnError> {
    use crate::db::Db;
    use crate::models::message::{LlmMessage, MessageRole};
    use crate::models::prop::slugify;
    use crate::providers::registry::build_provider;
    use crate::services::provider_service::ProviderService;
    use crate::services::settings_service::SettingsService;

    let idea = description.trim().to_string();
    if idea.is_empty() {
        return Err(ServerFnError::new("Describe the prop you want to create"));
    }

    let db = use_context::<Db>().ok_or_else(|| ServerFnError::new("Database is not available"))?;
    let (provider, mut sampling) = tokio::task::spawn_blocking(move || -> anyhow::Result<_> {
        let provider = ProviderService::new(db.clone())
            .get(provider_id)?
            .ok_or_else(|| anyhow::anyhow!("Provider not found"))?;
        let settings = SettingsService::new(db).get_all()?;
        Ok((provider, settings.sampling()))
    })
    .await
    .map_err(|e| ServerFnError::new(format!("Task failed: {e}")))?
    .map_err(|e| ServerFnError::new(e.to_string()))?;

    sampling.temperature = 0.6;
    let llm = build_provider(&provider);
    let system = r#"You design visual roleplay Props (LLM tool definitions that render immersive UI cards inside a roleplay chat window).
Respond with ONLY a single valid JSON object matching this exact schema:
{
  "name": "Short Display Name (2-4 words)",
  "slug": "snake_case_tool_name",
  "description": "Clear instruction telling the roleplay model WHEN and HOW to invoke this prop",
  "style": {
    "template": "card" | "banner" | "terminal" | "meters" | "artifact" | "scene" | "status" | "choices" | "effect" | "canvas",
    "accent": "cyan" | "amber" | "emerald" | "rose" | "violet" | "slate",
    "icon": "sparkles" | "zap" | "palette" | "map" | "dice" | "heart" | "compass" | "scroll" | "terminal" | "shield" | "flame" | "star" | "gem" | "eye"
  },
  "parameters": [
    {
      "name": "snake_case_field",
      "label": "Human Label",
      "description": "What the model should put in this field",
      "kind": "text" | "number" | "boolean" | "enum" | "list",
      "required": true | false,
      "options": ["only", "for", "enum"]
    }
  ]
}
Include 2 to 5 well-chosen parameters. Output JSON only, no markdown or commentary."#;

    let messages = vec![
        LlmMessage {
            role: MessageRole::System,
            content: system.to_string(),
            images: Vec::new(),
            tool_calls: Vec::new(),
            tool_call_id: None,
            tool_name: None,
        },
        LlmMessage {
            role: MessageRole::User,
            content: format!("Create a roleplay Prop for: {idea}"),
            images: Vec::new(),
            tool_calls: Vec::new(),
            tool_call_id: None,
            tool_name: None,
        },
    ];

    let raw = llm
        .chat_json(messages, &model, &sampling)
        .await
        .map_err(|e| ServerFnError::new(format!("Generation failed: {e}")))?;

    let mut draft: PropDraft = serde_json::from_str(&raw).map_err(|e| {
        ServerFnError::new(format!(
            "The model returned invalid JSON for this prop ({e}). Try again or pick another model."
        ))
    })?;

    if draft.name.trim().is_empty() {
        draft.name = "Custom Prop".to_string();
    }
    draft.slug = slugify(if draft.slug.trim().is_empty() {
        &draft.name
    } else {
        &draft.slug
    });
    if draft.slug.len() < 2 {
        draft.slug = "custom_prop".to_string();
    }
    Ok(draft)
}
