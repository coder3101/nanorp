//! Chat server functions: session CRUD, message loading, and streaming
//! replies. Streams use Leptos `StreamingText`: deltas are forwarded as text
//! chunks while the full reply is accumulated and persisted on completion.

use leptos::prelude::*;
use leptos::server_fn::codec::{Json, StreamingText, TextStream};
use uuid::Uuid;

use crate::models::chat::{ChatExportFile, ChatExportFormat, ChatSession, ChatSummary};
use crate::models::message::{ImageUpload, Message};

#[server(CreateChatSession, "/api")]
pub async fn create_chat_session(character_id: Uuid) -> Result<ChatSession, ServerFnError> {
    use crate::db::Db;
    use crate::models::chat::NewChatSession;
    use crate::services::character_service::CharacterService;
    use crate::services::chat_service::ChatService;

    let db = use_context::<Db>().ok_or_else(|| ServerFnError::new("Database is not available"))?;

    tokio::task::spawn_blocking(move || {
        let character = CharacterService::new(db.clone())
            .get(character_id)?
            .ok_or_else(|| anyhow::anyhow!("Character not found"))?;
        ChatService::new(db).create_session(
            &NewChatSession {
                character_id,
                title: None,
            },
            character.greeting.clone(),
        )
    })
    .await
    .map_err(|e| ServerFnError::new(format!("Task failed: {e}")))?
    .map_err(|e| ServerFnError::new(format!("Failed to create session: {e}")))
}

#[server(GetChatSession, "/api")]
pub async fn get_chat_session(id: Uuid) -> Result<Option<ChatSession>, ServerFnError> {
    use crate::db::Db;
    use crate::services::chat_service::ChatService;

    let db = use_context::<Db>().ok_or_else(|| ServerFnError::new("Database is not available"))?;

    tokio::task::spawn_blocking(move || ChatService::new(db).get_session(id))
        .await
        .map_err(|e| ServerFnError::new(format!("Task failed: {e}")))?
        .map_err(|e| ServerFnError::new(format!("Failed to load session: {e}")))
}

/// Rename a conversation. The service trims whitespace, rejects blank or
/// overlong titles, and confirms the session exists before returning it.
#[server(RenameChatSession, "/api")]
pub async fn rename_chat_session(
    session_id: Uuid,
    title: String,
) -> Result<ChatSession, ServerFnError> {
    use crate::db::Db;
    use crate::services::chat_service::ChatService;

    let db = use_context::<Db>().ok_or_else(|| ServerFnError::new("Database is not available"))?;
    tokio::task::spawn_blocking(move || ChatService::new(db).rename_session(session_id, &title))
        .await
        .map_err(|e| ServerFnError::new(format!("Task failed: {e}")))?
        .map_err(|e| ServerFnError::new(format!("Failed to rename session: {e}")))
}

/// Produce a text-only download. Image attachments are represented by their
/// metadata in both JSON and Markdown; image files are never read or encoded.
#[server(ExportChatSession, "/api", input = Json)]
pub async fn export_chat_session(
    session_id: Uuid,
    format: ChatExportFormat,
) -> Result<ChatExportFile, ServerFnError> {
    use crate::db::Db;
    use crate::services::character_service::CharacterService;
    use crate::services::chat_service::ChatService;

    let db = use_context::<Db>().ok_or_else(|| ServerFnError::new("Database is not available"))?;
    tokio::task::spawn_blocking(move || -> anyhow::Result<_> {
        let chat = ChatService::new(db.clone());
        let session = chat
            .get_session(session_id)?
            .ok_or_else(|| anyhow::anyhow!("Chat session not found"))?;
        let character = CharacterService::new(db)
            .get(session.character_id)?
            .ok_or_else(|| anyhow::anyhow!("Character not found"))?;
        chat.export_session(session_id, &character, format)
    })
    .await
    .map_err(|e| ServerFnError::new(format!("Task failed: {e}")))?
    .map_err(|e| ServerFnError::new(format!("Failed to export session: {e}")))
}

/// One newest-first page of conversations. `query` searches character names,
/// session titles, and message previews across *all* sessions, not just the
/// page the client currently holds.
#[server(ListChatSessions, "/api")]
pub async fn list_chat_sessions(
    character_id: Option<Uuid>,
    query: Option<String>,
    limit: u32,
    offset: u32,
) -> Result<Vec<ChatSummary>, ServerFnError> {
    use crate::db::Db;
    use crate::services::chat_service::ChatService;

    let db = use_context::<Db>().ok_or_else(|| ServerFnError::new("Database is not available"))?;

    tokio::task::spawn_blocking(move || {
        ChatService::new(db).list_sessions(character_id, query.as_deref(), limit, offset)
    })
    .await
    .map_err(|e| ServerFnError::new(format!("Task failed: {e}")))?
    .map_err(|e| ServerFnError::new(format!("Failed to list sessions: {e}")))
}

#[server(GetChatMessages, "/api")]
pub async fn get_chat_messages(session_id: Uuid) -> Result<Vec<Message>, ServerFnError> {
    use crate::db::Db;
    use crate::services::chat_service::ChatService;

    let db = use_context::<Db>().ok_or_else(|| ServerFnError::new("Database is not available"))?;

    tokio::task::spawn_blocking(move || ChatService::new(db).list_messages(session_id))
        .await
        .map_err(|e| ServerFnError::new(format!("Task failed: {e}")))?
        .map_err(|e| ServerFnError::new(format!("Failed to load messages: {e}")))
}

#[server(DeleteChatSession, "/api")]
pub async fn delete_chat_session(id: Uuid) -> Result<(), ServerFnError> {
    use crate::db::Db;
    use crate::services::chat_service::ChatService;

    let db = use_context::<Db>().ok_or_else(|| ServerFnError::new("Database is not available"))?;

    tokio::task::spawn_blocking(move || ChatService::new(db).delete_session(id))
        .await
        .map_err(|e| ServerFnError::new(format!("Task failed: {e}")))?
        .map_err(|e| ServerFnError::new(format!("Failed to delete session: {e}")))
}

/// Stream an assistant reply to a newly sent user message.
///
/// Persists the user message (with any images), builds the prompt from history,
/// streams tokens from the selected provider, and saves the assistant message
/// on completion.
#[server(StreamChatReply, "/api", input = Json, output = StreamingText)]
pub async fn stream_chat_reply(
    session_id: Uuid,
    content: String,
    images: Vec<ImageUpload>,
    provider_id: Uuid,
    model: String,
) -> Result<TextStream, ServerFnError> {
    use crate::db::Db;
    use crate::models::message::{MessageRole, NewMessage};
    use crate::services::chat_service::ChatService;

    let db = use_context::<Db>().ok_or_else(|| ServerFnError::new("Database is not available"))?;

    // Persist the user's message first.
    {
        let db = db.clone();
        let content = content.clone();
        tokio::task::spawn_blocking(move || {
            ChatService::new(db).add_message(&NewMessage {
                session_id,
                role: MessageRole::User,
                content,
                image_attachments: images,
                model_used: None,
                provider_id: None,
            })
        })
        .await
        .map_err(|e| ServerFnError::new(format!("Task failed: {e}")))?
        .map_err(|e| ServerFnError::new(format!("Failed to save message: {e}")))?;
    }

    stream_reply(db, session_id, provider_id, model).await
}

/// Regenerate only the latest assistant response immediately after a user
/// message, or start from an edited user turn. Greetings, older responses, and
/// consecutive assistant messages cannot be used as regeneration targets.
#[server(StreamRegenerate, "/api", input = Json, output = StreamingText)]
pub async fn stream_regenerate(
    session_id: Uuid,
    provider_id: Uuid,
    model: String,
) -> Result<TextStream, ServerFnError> {
    use crate::db::Db;
    use crate::services::chat_service::ChatService;

    let db = use_context::<Db>().ok_or_else(|| ServerFnError::new("Database is not available"))?;

    // Atomically validate the latest turn and remove at most its response.
    {
        let db = db.clone();
        tokio::task::spawn_blocking(move || -> anyhow::Result<()> {
            ChatService::new(db).prepare_regenerate(session_id)
        })
        .await
        .map_err(|e| ServerFnError::new(format!("Task failed: {e}")))?
        .map_err(|e| ServerFnError::new(format!("Failed to prepare regenerate: {e}")))?;
    }

    stream_reply(db, session_id, provider_id, model).await
}

/// Edit a user message: update its content and delete everything after it
/// (so a fresh reply can be generated). Returns nothing; the client then calls
/// `stream_regenerate` to produce the new reply.
#[server(EditUserMessage, "/api", input = Json)]
pub async fn edit_user_message(
    message_id: Uuid,
    content: String,
    /// Ids of existing attachments to keep. Any current attachment not in this
    /// list is removed.
    keep_attachment_ids: Vec<Uuid>,
    /// New images (base64) to add to the message.
    new_images: Vec<ImageUpload>,
) -> Result<(), ServerFnError> {
    use crate::db::Db;
    use crate::services::chat_service::ChatService;

    // Allow empty text only if there are (kept or new) images.
    if content.trim().is_empty() && keep_attachment_ids.is_empty() && new_images.is_empty() {
        return Err(ServerFnError::new("Message cannot be empty"));
    }

    let db = use_context::<Db>().ok_or_else(|| ServerFnError::new("Database is not available"))?;

    tokio::task::spawn_blocking(move || -> anyhow::Result<()> {
        let chat = ChatService::new(db);
        chat.edit_user_message(message_id, &content, &keep_attachment_ids, &new_images)?;
        Ok(())
    })
    .await
    .map_err(|e| ServerFnError::new(format!("Task failed: {e}")))?
    .map_err(|e| ServerFnError::new(format!("Failed to edit message: {e}")))
}

/// Check whether a generation is currently running on the server for this
/// session. Used after a page refresh or when opening a chat in a second tab.
#[server(GetActiveGeneration, "/api")]
pub async fn get_active_generation(
    session_id: Uuid,
) -> Result<Option<crate::models::message::ActiveGenerationInfo>, ServerFnError> {
    use crate::services::generation;
    Ok(generation::active_info(session_id))
}

/// Re-attach to an in-flight generation for `session_id`, streaming any tokens
/// already generated followed by live tokens until completion. If the
/// generation already finished before this request arrived, returns an empty
/// stream so the client immediately reconciles against persisted history.
#[server(ResumeChatStream, "/api", input = Json, output = StreamingText)]
pub async fn resume_chat_stream(session_id: Uuid) -> Result<TextStream, ServerFnError> {
    use crate::models::message::GENERATION_TERMINAL_PREFIX;
    use crate::services::generation;

    let subscription = generation::subscribe(session_id);
    let text_stream = async_stream::stream! {
        let Some(mut sub) = subscription else {
            return;
        };
        if !sub.snapshot.is_empty() {
            yield Ok(sub.snapshot);
        }
        if let Some(terminal) = sub.terminal_frame {
            yield Ok(terminal);
            return;
        }
        loop {
            match sub.rx.recv().await {
                Ok(chunk) => {
                    let is_terminal = chunk.starts_with(GENERATION_TERMINAL_PREFIX);
                    yield Ok(chunk);
                    if is_terminal {
                        break;
                    }
                }
                Err(tokio::sync::broadcast::error::RecvError::Closed) => break,
                Err(tokio::sync::broadcast::error::RecvError::Lagged(_)) => {
                    // Client fell behind; continue receiving and let the final
                    // DB reconciliation on finish settle the exact history.
                    continue;
                }
            }
        }
    };

    Ok(TextStream::new(text_stream))
}

/// Cancel the in-flight generation for a session, if any. The server aborts
/// the provider request and persists whatever partial reply was streamed so
/// far; the client's stream then ends with a `stopped` terminal receipt.
/// Returns whether a generation was active.
#[server(StopGeneration, "/api")]
pub async fn stop_generation(session_id: Uuid) -> Result<bool, ServerFnError> {
    use crate::services::generation;
    Ok(generation::cancel(session_id))
}

/// Shared streaming implementation: build the prompt from the current session
/// history, stream from the provider, and persist the assistant reply.
#[cfg(feature = "ssr")]
async fn stream_reply(
    db: crate::db::Db,
    session_id: Uuid,
    provider_id: Uuid,
    model: String,
) -> Result<TextStream, ServerFnError> {
    use crate::models::message::{MessageRole, NewMessage};
    use crate::providers::registry::build_provider;
    use crate::providers::traits::StreamEvent;
    use crate::services::character_service::CharacterService;
    use crate::services::chat_service::ChatService;
    use crate::services::provider_service::ProviderService;
    use crate::services::settings_service::SettingsService;
    use futures::StreamExt;

    // Gather prompt + provider config + sampling params on the blocking pool.
    let (prompt, provider, sampling) = {
        let db = db.clone();
        tokio::task::spawn_blocking(move || -> anyhow::Result<_> {
            let chat = ChatService::new(db.clone());
            let session = chat
                .get_session(session_id)?
                .ok_or_else(|| anyhow::anyhow!("Session not found"))?;
            let character = CharacterService::new(db.clone())
                .get(session.character_id)?
                .ok_or_else(|| anyhow::anyhow!("Character not found"))?;
            let settings = SettingsService::new(db.clone()).get_all()?;
            let prompt = chat.build_prompt(
                session_id,
                &character,
                &settings.user_name,
                &settings.default_system_prompt,
            )?;
            let provider = ProviderService::new(db)
                .get(provider_id)?
                .ok_or_else(|| anyhow::anyhow!("Provider not found"))?;
            Ok((prompt, provider, settings.sampling()))
        })
        .await
        .map_err(|e| ServerFnError::new(format!("Task failed: {e}")))?
        .map_err(|e| ServerFnError::new(format!("Failed to prepare chat: {e}")))?
    };

    let llm = build_provider(&provider);

    // Register before awaiting the provider. Cancellation also races the
    // initial connection / response-headers / first-byte wait below.
    let (generation_id, mut cancel_rx, publisher) =
        crate::services::generation::begin(session_id, provider_id, model.clone());

    // Channel that forwards streamed chunks from the background generation to
    // the connected client. The buffer lets the background task keep running
    // even if the client briefly stalls; if the client disconnects the receiver
    // is dropped and sends fail fast (ignored below) without blocking the task.
    let (chunk_tx, mut chunk_rx) = tokio::sync::mpsc::channel::<String>(64);

    // The generation runs to completion in its own task, fully decoupled from
    // the client connection. When the client navigates away (or the tab is
    // refreshed/closed) the response stream below is dropped, but this task
    // keeps accumulating, broadcasts to any re-attached client, and persists
    // the reply so it is never lost from history.
    tokio::spawn(async move {
        use crate::models::message::{
            GenerationOutcome, GenerationReceipt, GENERATION_TERMINAL_PREFIX,
        };

        // Deregisters this generation when the task ends, whether it completes
        // naturally, is cancelled, or is replaced by a newer generation.
        let _finish_guard =
            crate::services::generation::FinishGuard::new(session_id, generation_id);
        let mut accumulated = String::new();
        let mut outcome = GenerationOutcome::Completed;
        let mut error: Option<String> = None;
        let mut in_reasoning = false;

        // Only legitimate assistant text is forwarded and accumulated here.
        macro_rules! forward {
            ($text:expr) => {{
                let t = $text;
                accumulated.push_str(&t);
                publisher.push_chunk(&t);
                let _ = chunk_tx.send(t).await;
            }};
        }

        let connected = tokio::select! {
            biased;
            _ = cancel_rx.changed() => {
                outcome = GenerationOutcome::Stopped;
                None
            },
            result = llm.stream_chat(prompt, &model, &sampling) => Some(result),
        };
        let token_stream = match connected {
            None => None,
            Some(Ok(stream)) => Some(stream),
            Some(Err(e)) => {
                tracing::error!("provider connection error (session {session_id}): {e}");
                outcome = GenerationOutcome::Failed;
                error = Some(format!("Could not connect to the provider: {e}"));
                None
            }
        };

        if let Some(mut token_stream) = token_stream {
            loop {
                let next = tokio::select! {
                    biased;
                    _ = cancel_rx.changed() => None,
                    ev = token_stream.next() => Some(ev),
                };

                let Some(ev) = next else {
                    tracing::info!("generation cancelled (session {session_id})");
                    outcome = GenerationOutcome::Stopped;
                    break;
                };
                let Some(ev) = ev else { break };

                match ev {
                    Ok(StreamEvent::Reasoning(chunk)) => {
                        if !in_reasoning {
                            in_reasoning = true;
                            // Wrap reasoning in `<think>` tags, which the UI
                            // parses into the collapsible "Reasoning" panel.
                            forward!("<think>".to_string());
                        }
                        forward!(chunk);
                    }
                    Ok(StreamEvent::Delta(chunk)) => {
                        if in_reasoning {
                            in_reasoning = false;
                            forward!("</think>".to_string());
                        }
                        forward!(chunk);
                    }
                    Ok(StreamEvent::Done) => break,
                    Ok(StreamEvent::Error(e)) => {
                        tracing::error!("provider stream error (session {session_id}): {e}");
                        outcome = GenerationOutcome::Failed;
                        error = Some(format!("The provider stopped the response: {e}"));
                        break;
                    }
                    Err(e) => {
                        tracing::error!("provider stream error (session {session_id}): {e}");
                        outcome = GenerationOutcome::Failed;
                        error = Some(format!("The provider connection failed: {e}"));
                        break;
                    }
                }
            }
            drop(token_stream);
        }

        if in_reasoning {
            forward!("</think>".to_string());
        }

        let mut persisted = false;
        if !accumulated.trim().is_empty() {
            let db = db.clone();
            let content = accumulated.clone();
            let model = model.clone();
            let save_result = tokio::task::spawn_blocking(move || {
                ChatService::new(db).add_message(&NewMessage {
                    session_id,
                    role: MessageRole::Assistant,
                    content,
                    image_attachments: Vec::new(),
                    model_used: Some(model),
                    provider_id: Some(provider_id),
                })
            })
            .await;
            match save_result {
                Ok(Ok(_)) => persisted = true,
                Ok(Err(e)) => {
                    tracing::error!("failed to save assistant message (session {session_id}): {e}");
                    outcome = GenerationOutcome::Failed;
                    error = Some("The response could not be saved. Please try again.".to_string());
                }
                Err(e) => {
                    tracing::error!(
                        "assistant message save task panicked (session {session_id}): {e}"
                    );
                    outcome = GenerationOutcome::Failed;
                    error = Some("The response could not be saved. Please try again.".to_string());
                }
            }
        }

        // The final stream item is a control frame, never assistant content.
        // All ordinary content chunks precede it and persistence has settled.
        let receipt = GenerationReceipt {
            outcome,
            persisted,
            error,
        };
        let json =
            serde_json::to_string(&receipt).expect("generation receipt serialization cannot fail");
        let terminal_frame = format!("{GENERATION_TERMINAL_PREFIX}{json}");
        publisher.push_terminal(&terminal_frame);
        let _ = chunk_tx.send(terminal_frame).await;
    });

    // The response stream only forwards chunks from the background generation
    // to the client. It closes when the generation finishes (sender dropped).
    // Dropping it (client disconnect) does NOT stop the generation: the task
    // above continues and persists the reply.
    let text_stream = async_stream::stream! {
        while let Some(chunk) = chunk_rx.recv().await {
            yield Ok(chunk);
        }
    };

    Ok(TextStream::new(text_stream))
}
