//! Talking to an agent: the OpenAI-compatible way.
//!
//! The service is asked with `POST {base_url}/chat/completions`, the way
//! OpenAI's own API is asked, and most services that call themselves
//! "compatible" answer that. The answer comes as a **stream** of small
//! pieces (`text/event-stream`), so a long answer appears as it is written.
//!
//! "Compatible" is not "the same": some services answer with a different
//! field, or no stream at all. So both are handled: a stream is read as it
//! comes, and an ordinary whole answer is read at once.

use crate::config::Agent;
use futures_util::StreamExt;
use serde_json::{json, Value};

/// One message of the conversation, as the service is given it.
#[derive(Clone, Debug)]
pub struct Message {
    /// `system`, `user` or `assistant`.
    pub role: &'static str,
    /// What was said.
    pub content: String,
}

impl Message {
    /// What the user said.
    pub fn user(content: &str) -> Self {
        Message { role: "user", content: content.to_string() }
    }

    /// What the agent said.
    pub fn assistant(content: &str) -> Self {
        Message { role: "assistant", content: content.to_string() }
    }
}

/// The address of the service's chat API.
///
/// The user's address may or may not have the `/v1` at the end, and may or
/// may not have a trailing slash: the path that is asked for is the same
/// either way.
pub fn chat_url(base_url: &str) -> String {
    let base = base_url.trim().trim_end_matches('/');
    if base.is_empty() {
        return String::new();
    }
    if base.ends_with("/chat/completions") {
        return base.to_string();
    }
    format!("{base}/chat/completions")
}

/// The body of the request.
fn body(agent: &Agent, messages: &[Message], stream: bool) -> Value {
    let mut list = Vec::new();
    if !agent.system_prompt.trim().is_empty() {
        list.push(json!({ "role": "system", "content": agent.system_prompt }));
    }
    for message in messages {
        list.push(json!({ "role": message.role, "content": message.content }));
    }
    let mut body = json!({ "model": agent.model, "messages": list });
    if stream {
        body["stream"] = json!(true);
    }
    body
}

/// Asks the agent, and gives each piece of the answer as it arrives.
///
/// Returns what was said. On an error, what the service said about it (the
/// reason is usually there).
pub async fn chat<F>(agent: &Agent, messages: &[Message], mut on_piece: F) -> Result<String, String>
where
    F: FnMut(&str),
{
    let url = chat_url(&agent.base_url);
    if url.is_empty() {
        return Err("the agent has no address".to_string());
    }
    if agent.model.trim().is_empty() {
        return Err("the agent has no model".to_string());
    }
    // The ordinary client, which goes through the proxy in effect.
    let client = discord::http::plain_client();
    let mut request = client.post(&url).header("Authorization", format!("Bearer {}", agent.api_key)).header("Accept", "text/event-stream");
    request = request.json(&body(agent, messages, true));
    let response = request.send().await.map_err(|e| plain(e))?;
    let status = response.status();
    if !status.is_success() {
        // The service says why; that is more useful than the status alone.
        let text = response.text().await.unwrap_or_default();
        return Err(format!("the service answered {}: {}", status.as_u16(), reason(&text)));
    }
    read_stream(response, &mut on_piece).await
}

/// Reads an answer that comes in pieces.
async fn read_stream<F>(response: reqwest::Response, on_piece: &mut F) -> Result<String, String>
where
    F: FnMut(&str),
{
    let mut stream = response.bytes_stream();
    let mut text = String::new();
    // What has come of the stream so far, waiting for its line's end.
    let mut pending = String::new();
    while let Some(chunk) = stream.next().await {
        let chunk = chunk.map_err(|e| plain(e))?;
        pending.push_str(&String::from_utf8_lossy(&chunk));
        // The lines of the stream end in a newline; what is left waits.
        while let Some(at) = pending.find('\n') {
            let line: String = pending.drain(..=at).collect();
            let line = line.trim_end_matches(['\r', '\n']).to_string();
            if line.is_empty() {
                continue;
            }
            if let Some(piece) = piece_of(&line) {
                match piece {
                    Piece::Text(t) => {
                        on_piece(&t);
                        text.push_str(&t);
                    }
                    Piece::End => return Ok(text),
                    Piece::Error(e) => return Err(e),
                }
            }
        }
    }
    // The last line may have come without its newline.
    let line = pending.trim();
    if let Some(Piece::Text(t)) = piece_of(line) {
        on_piece(&t);
        text.push_str(&t);
    }
    Ok(text)
}

/// What one line of the stream says.
enum Piece {
    /// A piece of the answer.
    Text(String),
    /// The answer is over.
    End,
    /// The service said what went wrong.
    Error(String),
}

/// Reads one line of the stream (`data: {...}`) and says what it means.
fn piece_of(line: &str) -> Option<Piece> {
    let data = line.strip_prefix("data:")?.trim();
    if data.is_empty() {
        return None;
    }
    if data == "[DONE]" {
        return Some(Piece::End);
    }
    let value: Value = match serde_json::from_str(data) {
        Ok(value) => value,
        Err(_) => return None,
    };
    // An error, if the service said one.
    if let Some(error) = value.get("error") {
        let message = error.get("message").and_then(|m| m.as_str()).unwrap_or("the service said no");
        return Some(Piece::Error(message.to_string()));
    }
    // The answer: the choices carry the text, piece by piece.
    let choice = value.get("choices").and_then(|c| c.get(0));
    let text = choice
        .and_then(|c| c.get("delta"))
        .and_then(|d| d.get("content"))
        .and_then(|c| c.as_str())
        .or_else(|| {
            // A service that answers whole (no stream) puts it in "message".
            choice.and_then(|c| c.get("message")).and_then(|m| m.get("content")).and_then(|c| c.as_str())
        });
    match text {
        Some(text) if !text.is_empty() => Some(Piece::Text(text.to_string())),
        _ => None,
    }
}

/// The reason out of what the service said, if it said one.
fn reason(text: &str) -> String {
    let Ok(value) = serde_json::from_str::<Value>(text) else {
        return text.chars().take(300).collect();
    };
    if let Some(message) = value.get("error").and_then(|e| e.get("message")).and_then(|m| m.as_str()) {
        return message.to_string();
    }
    text.chars().take(300).collect()
}

/// What went wrong, without the address asked (some services hold the text).
fn plain(e: reqwest::Error) -> String {
    e.without_url().to_string()
}

/// Asks the agent for one answer, all at once (no stream).
///
/// For a service that does not stream: the answer comes whole, and the
/// pieces are given one after another, so the caller cannot tell.
pub async fn chat_once(agent: &Agent, messages: &[Message]) -> Result<String, String> {
    let url = chat_url(&agent.base_url);
    if url.is_empty() {
        return Err("the agent has no address".to_string());
    }
    let client = discord::http::plain_client();
    let response = client
        .post(&url)
        .header("Authorization", format!("Bearer {}", agent.api_key))
        .json(&body(agent, messages, false))
        .send()
        .await
        .map_err(|e| plain(e))?;
    let status = response.status();
    let text = response.text().await.map_err(|e| plain(e))?;
    if !status.is_success() {
        return Err(format!("the service answered {}: {}", status.as_u16(), reason(&text)));
    }
    let Ok(value) = serde_json::from_str::<Value>(&text) else {
        return Err("the service's answer was not JSON".to_string());
    };
    let answer = value
        .get("choices")
        .and_then(|c| c.get(0))
        .and_then(|c| c.get("message"))
        .and_then(|m| m.get("content"))
        .and_then(|c| c.as_str())
        .unwrap_or_default();
    Ok(answer.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The address is asked for the same way, however it was written.
    #[test]
    fn the_address_of_the_service_is_the_same_whatever_it_was_written() {
        assert_eq!(chat_url("https://api.openai.com/v1"), "https://api.openai.com/v1/chat/completions");
        assert_eq!(chat_url("https://api.openai.com/v1/"), "https://api.openai.com/v1/chat/completions");
        assert_eq!(chat_url(" https://api.openai.com/v1 "), "https://api.openai.com/v1/chat/completions");
        assert_eq!(chat_url("https://api.openai.com/v1/chat/completions"), "https://api.openai.com/v1/chat/completions");
        assert_eq!(chat_url(""), "");
    }

    /// A piece of the answer is the text the service sent.
    #[test]
    fn a_piece_of_the_stream_is_read() {
        let line = r#"data: {"choices":[{"delta":{"content":"hello"}}]}"#;
        assert!(matches!(piece_of(line), Some(Piece::Text(t)) if t == "hello"));
    }

    /// The end of the stream says the answer is over.
    #[test]
    fn the_end_of_the_stream_is_noticed() {
        assert!(matches!(piece_of("data: [DONE]"), Some(Piece::End)));
        assert!(piece_of("data: ").is_none());
        assert!(piece_of(": a comment").is_none());
    }

    /// A service that says what went wrong is believed.
    #[test]
    fn what_the_service_said_is_taken_as_the_reason() {
        let line = r#"data: {"error":{"message":"no such model"}}"#;
        assert!(matches!(piece_of(line), Some(Piece::Error(e)) if e == "no such model"));
        assert_eq!(reason(r#"{"error":{"message":"bad key"}}"#), "bad key");
    }

    /// The request carries what the service is told.
    #[test]
    fn the_request_says_what_the_agent_was_told() {
        let mut agent = Agent::new("a");
        agent.model = "gpt".to_string();
        agent.system_prompt = "be brief".to_string();
        let body = body(&agent, &[Message::user("hi")], true);
        assert_eq!(body["model"], json!("gpt"));
        assert_eq!(body["stream"], json!(true));
        let messages = body["messages"].as_array().unwrap();
        assert_eq!(messages[0]["role"], json!("system"));
        assert_eq!(messages[0]["content"], json!("be brief"));
        assert_eq!(messages[1]["role"], json!("user"));
        assert_eq!(messages[1]["content"], json!("hi"));
    }
}
