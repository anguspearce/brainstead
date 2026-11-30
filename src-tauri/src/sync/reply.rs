// Copyright © 2026 Wayne Davies. Free software under the GNU General Public License, version 3 or later.
// See LICENSE for the full text.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Draft reply's Put in Outlook and Put in Teams (D-20261120-05): the reply, unsent, where the user
//! sends it from. Never a send.
//!
//! - An email thread: a reply-all draft on the thread's latest message, made with Outlook REST and
//!   the mail sign-in, with the reply above the quoted history. Its web link opens it in Outlook.
//! - A Teams chat: the reply is left in the app data folder's `reply-drafts/` under a one-time key,
//!   and the chat's link is opened with that key on it. The Teams extension sees the link open,
//!   collects the reply through the native host ([`take_teams`]) and types it into the chat's
//!   message box, where it waits for the user to press Send.

use std::path::{Path, PathBuf};

use reqwest::blocking::Client;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use super::auth::Service;
use super::{api, fetch, state};

/// Where a reply went: `outlook` (a draft, `url` opens it, `addressed` says who it's to) or `teams`
/// (`url` opens the chat, and the extension fills its box). Or `choose`: the email's reply would
/// reach more than one person and nobody said whether to answer the sender only or everyone, so
/// nothing was made (D-20261130-02).
#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(tag = "to", rename_all = "camelCase")]
pub enum Placed {
    Outlook {
        url: String,
        addressed: String,
        /// It went to more than one person and looks confidential ([`looks_confidential`]).
        confidential: bool,
    },
    Teams {
        url: String,
    },
    #[serde(rename_all = "camelCase")]
    Choose {
        /// Who Reply would go to; none when the user sent the thread's latest message.
        sender: Option<Person>,
        /// Who Reply all would go to, the user left out.
        recipients: Vec<Person>,
        /// The reply mentions something usually kept to one person ([`looks_confidential`]).
        confidential: bool,
    },
}

/// Who an email reply is addressed to: Reply (the sender only) or Reply all.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Recipients {
    Sender,
    All,
}

impl Recipients {
    pub fn parse(s: &str) -> Result<Self, String> {
        match s {
            "sender" => Ok(Self::Sender),
            "all" => Ok(Self::All),
            _ => Err("recipients is sender (Reply, to the sender only) or all (Reply all).".into()),
        }
    }
}

/// Someone on an email, as Outlook names them.
#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Person {
    pub name: String,
    pub address: String,
}

fn person(v: &Value) -> Option<Person> {
    let e = &v["EmailAddress"];
    let address = e["Address"].as_str().unwrap_or("").trim().to_string();
    let name = e["Name"].as_str().map(str::trim).filter(|n| !n.is_empty()).unwrap_or(&address).to_string();
    (!address.is_empty()).then_some(Person { name, address })
}

/// Who a reply to `msg` goes to, `me` (the user's address, any case; empty when unknown) left out:
/// its sender (Reply's), unless that's the user, and everyone Reply all reaches (the sender, To and
/// Cc), each once.
pub fn reply_people(msg: &Value, me: &str) -> (Option<Person>, Vec<Person>) {
    let me = me.trim().to_lowercase();
    let mine = |p: &Person| !me.is_empty() && p.address.to_lowercase() == me;
    let sender = person(&msg["From"]).filter(|p| !mine(p));
    let mut all: Vec<Person> = Vec::new();
    let listed = msg["ToRecipients"].as_array().into_iter().chain(msg["CcRecipients"].as_array()).flatten();
    for p in sender.iter().cloned().chain(listed.filter_map(person)) {
        if !mine(&p) && !all.iter().any(|q| q.address.eq_ignore_ascii_case(&p.address)) {
            all.push(p);
        }
    }
    (sender, all)
}

/// Whether a reply mentions what's usually meant for one person only: performance, ratings,
/// feedback, a promotion, salary, a baseball card.
pub fn looks_confidential(text: &str) -> bool {
    let t = text.to_lowercase();
    let words: Vec<&str> = t.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).collect();
    let stems = ["performance", "rating", "rated", "feedback", "promotion", "promoted", "salary", "salaries"];
    words.iter().any(|w| stems.iter().any(|s| w.starts_with(s))) || words.windows(2).any(|p| p[0] == "baseball" && p[1].starts_with("card"))
}

/// Who a draft is to, as its result says: "Maya Patel only" or "10 people".
pub fn addressed(people: &[Person]) -> String {
    match people {
        [] => "nobody yet (add the recipients in Outlook)".into(),
        [p] => format!("{} only", p.name),
        ps => format!("{} people", ps.len()),
    }
}

/// The thread's kind from its path, as Draft reply's picker tells them apart.
fn kind_of(path: &str) -> Option<&'static str> {
    let name = path.rsplit('/').next().unwrap_or(path);
    if name.starts_with("Email. ") {
        Some("outlook")
    } else if name.starts_with("Teams. Chat. ") {
        Some("teams")
    } else {
        None
    }
}

/// The links on a capture's `**Source:**` lines, in order (a forked thread has one per branch).
pub fn source_links(content: &str) -> Vec<String> {
    content
        .lines()
        .filter_map(|l| l.trim().strip_prefix("**Source:** ["))
        .filter_map(|rest| rest.split_once("](").map(|(_, u)| u))
        .filter_map(|u| u.split_once(')').map(|(u, _)| u.trim().to_string()))
        .filter(|u| u.starts_with("https://"))
        .collect()
}

fn decode(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'%' && i + 2 < b.len() {
            if let Ok(n) = u8::from_str_radix(&s[i + 1..i + 3], 16) {
                out.push(n);
                i += 3;
                continue;
            }
        }
        out.push(b[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// The Outlook REST id of the message an Outlook link opens: its `ItemID=` (the sync's links) or its
/// `/id/` segment (a capture from the Outlook tab). Links carry the EWS form of the id; REST takes the
/// same id with `/` and `+` as `-` and `_`.
pub fn message_id(url: &str) -> Option<String> {
    let raw = if let Some((_, q)) = url.split_once("ItemID=") {
        q.split('&').next()?.to_string()
    } else {
        let (_, rest) = url.split_once("/id/")?;
        rest.split(['?', '#', '/']).next()?.to_string()
    };
    let id = decode(&raw).replace('/', "-").replace('+', "_");
    (!id.is_empty()).then_some(id)
}

/// The Teams conversation id a synced chat's link opens (`…/_#/conversations/<id>`).
pub fn conversation_id(url: &str) -> Option<String> {
    let (_, rest) = url.split_once("/conversations/")?;
    let id = decode(rest.split(['?', '&', '/']).next()?);
    id.contains(':').then_some(id)
}

/// The reply's text as light Markdown, for an email: paragraphs, line breaks, **bold**, *italic*,
/// bullet and numbered lists, links, and headings as bold paragraphs, inside a `<div>` with the
/// email's font as inline style (Outlook strips `<style>`). Raw HTML in the text shows as typed.
pub fn reply_html(text: &str) -> String {
    format!("<div style=\"font-family:Aptos,Calibri,Arial,sans-serif;font-size:11pt\">{}</div>", reply_body_html(text))
}

fn md_events(text: &str) -> impl Iterator<Item = pulldown_cmark::Event<'_>> {
    use pulldown_cmark::{Options, Parser};
    Parser::new_ext(text.trim(), Options::ENABLE_STRIKETHROUGH)
}

fn esc(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

/// A link's address when it's one an email may carry (web, mail, phone); others show as text.
fn safe_href(url: &str) -> Option<&str> {
    let l = url.trim().to_ascii_lowercase();
    ["https://", "http://", "mailto:", "tel:"].iter().any(|p| l.starts_with(p)).then_some(url.trim())
}

/// [`reply_html`] without the font: the paragraphs, lists and emphasis alone (the Teams box keeps
/// its own font).
pub fn reply_body_html(text: &str) -> String {
    use pulldown_cmark::{Event, Tag, TagEnd};
    let mut out = String::new();
    // Each open link: whether it was written as a link (a safe address) or as its text.
    let mut links: Vec<bool> = Vec::new();
    for ev in md_events(text) {
        match ev {
            Event::Start(t) => match t {
                Tag::Paragraph => out.push_str("<p>"),
                Tag::Heading { .. } => out.push_str("<p><strong>"),
                Tag::BlockQuote(_) => out.push_str("<blockquote>"),
                Tag::CodeBlock(_) => out.push_str("<p>"),
                Tag::List(Some(1)) => out.push_str("<ol>"),
                Tag::List(Some(n)) => out.push_str(&format!("<ol start=\"{n}\">")),
                Tag::List(None) => out.push_str("<ul>"),
                Tag::Item => out.push_str("<li>"),
                Tag::Emphasis => out.push_str("<em>"),
                Tag::Strong => out.push_str("<strong>"),
                Tag::Strikethrough => out.push_str("<s>"),
                Tag::Link { dest_url, .. } => {
                    let href = safe_href(&dest_url);
                    if let Some(h) = href {
                        out.push_str(&format!("<a href=\"{}\">", esc(h)));
                    }
                    links.push(href.is_some());
                }
                _ => {}
            },
            Event::End(t) => match t {
                TagEnd::Paragraph | TagEnd::CodeBlock => out.push_str("</p>"),
                TagEnd::Heading(_) => out.push_str("</strong></p>"),
                TagEnd::BlockQuote(_) => out.push_str("</blockquote>"),
                TagEnd::List(true) => out.push_str("</ol>"),
                TagEnd::List(false) => out.push_str("</ul>"),
                TagEnd::Item => out.push_str("</li>"),
                TagEnd::Emphasis => out.push_str("</em>"),
                TagEnd::Strong => out.push_str("</strong>"),
                TagEnd::Strikethrough => out.push_str("</s>"),
                TagEnd::Link => out.push_str(if links.pop() == Some(true) { "</a>" } else { "" }),
                _ => {}
            },
            // Raw HTML is text: "<b>" in a reply shows as typed.
            Event::Text(s) | Event::Code(s) | Event::Html(s) | Event::InlineHtml(s) | Event::InlineMath(s) | Event::DisplayMath(s) => {
                out.push_str(&esc(&s).replace('\n', "<br>"))
            }
            // A line break in the reply is one in the email, as when it was typed.
            Event::SoftBreak | Event::HardBreak => out.push_str("<br>"),
            Event::Rule => out.push_str("<hr>"),
            _ => {}
        }
    }
    // A code block's last line ends with a newline, now a stray break.
    out.replace("<br></p>", "</p>")
}

/// The reply as plain text with the Markdown's marks taken out (bullets kept as `- ` and `1. `),
/// for a box that takes only typing and a plain-text draft.
pub fn reply_plain(text: &str) -> String {
    use pulldown_cmark::{Event, Tag, TagEnd};
    let mut out = String::new();
    let mut lists: Vec<Option<u64>> = Vec::new();
    let mut links: Vec<String> = Vec::new();
    for ev in md_events(text) {
        match ev {
            Event::Start(Tag::List(n)) => {
                if lists.is_empty() && !out.is_empty() && !out.ends_with("\n\n") {
                    out.push('\n');
                }
                lists.push(n)
            }
            Event::Start(Tag::Item) => {
                if !out.is_empty() && !out.ends_with('\n') {
                    out.push('\n');
                }
                out.push_str(&"  ".repeat(lists.len().saturating_sub(1)));
                match lists.last_mut() {
                    Some(Some(n)) => {
                        out.push_str(&format!("{n}. "));
                        *n += 1;
                    }
                    _ => out.push_str("- "),
                }
            }
            Event::Start(Tag::Link { dest_url, .. }) => links.push(dest_url.to_string()),
            Event::End(TagEnd::Link) => {
                let url = links.pop().unwrap_or_default();
                if !url.is_empty() && !out.ends_with(url.as_str()) {
                    out.push_str(&format!(" ({url})"));
                }
            }
            Event::End(TagEnd::List(_)) => {
                lists.pop();
                if lists.is_empty() {
                    out.push_str("\n\n");
                }
            }
            Event::End(TagEnd::Paragraph | TagEnd::Heading(_) | TagEnd::CodeBlock | TagEnd::BlockQuote(_)) if lists.is_empty() => {
                out.push_str("\n\n")
            }
            Event::Text(s) | Event::Code(s) | Event::Html(s) | Event::InlineHtml(s) | Event::InlineMath(s) | Event::DisplayMath(s) => {
                out.push_str(&s)
            }
            Event::SoftBreak | Event::HardBreak => out.push('\n'),
            _ => {}
        }
    }
    let mut s = out.trim().to_string();
    while s.contains("\n\n\n") {
        s = s.replace("\n\n\n", "\n\n");
    }
    s
}

/// `body` (a reply draft's HTML, the quoted history in it) with the reply put first, inside `<body>`.
pub fn with_reply(body: &str, reply: &str) -> String {
    let lower = body.to_ascii_lowercase();
    match lower.find("<body").and_then(|at| lower[at..].find('>').map(|end| at + end + 1)) {
        Some(at) => format!("{}{reply}{}", &body[..at], &body[at..]),
        None => format!("{reply}{body}"),
    }
}

/// The latest message of an Outlook conversation that isn't a draft (the thread's own, in any folder).
fn latest_in(client: &Client, conv_id: &str) -> Result<Option<String>, String> {
    let filter = format!("ConversationId eq '{}'", conv_id.replace('\'', "''"));
    let url = format!(
        "https://outlook.office.com/api/v2.0/me/messages?$filter={}&$top=100&$select=Id,ReceivedDateTime,IsDraft",
        fetch::urlencode(&filter)
    );
    let body = api::get_json(client, Service::Outlook, &url)?;
    let mut msgs: Vec<(&str, &str)> = body["value"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|m| m["IsDraft"].as_bool() != Some(true))
        .filter_map(|m| Some((m["ReceivedDateTime"].as_str()?, m["Id"].as_str()?)))
        .collect();
    msgs.sort();
    Ok(msgs.last().map(|(_, id)| id.to_string()))
}

/// Makes the reply (to the sender only) or reply-all draft on `message` with `text` above the
/// history; its web link and who it's addressed to.
fn outlook_draft(
    client: &Client,
    message: &str,
    text: &str,
    to: Recipients,
    sender: Option<&Person>,
) -> Result<(String, Vec<Person>), String> {
    let base = "https://outlook.office.com/api/v2.0/me/messages";
    let how = if to == Recipients::Sender { "createreply" } else { "createreplyall" };
    let draft = api::write_json(
        client,
        Service::Outlook,
        reqwest::Method::POST,
        &format!("{base}/{}/{how}", fetch::urlencode(message)),
        &json!({}),
    )
    .map_err(|e| format!("Outlook didn't make the draft: {e}"))?;
    let id = draft["Id"].as_str().ok_or("Outlook made no draft.")?;
    let history = draft["Body"]["Content"].as_str().unwrap_or("");
    let html = draft["Body"]["ContentType"].as_str().is_none_or(|t| t.eq_ignore_ascii_case("html"));
    let content = if html { with_reply(history, &reply_html(text)) } else { format!("{}\n\n{history}", reply_plain(text)) };
    let kind = if html { "HTML" } else { "Text" };
    let mut patch = json!({"Body": {"ContentType": kind, "Content": content}});
    // To the sender only, said outright, so nobody else is on it whatever Outlook's Reply picked.
    if let (Recipients::Sender, Some(p)) = (to, sender) {
        patch["ToRecipients"] = json!([{"EmailAddress": {"Name": p.name, "Address": p.address}}]);
        patch["CcRecipients"] = json!([]);
        patch["BccRecipients"] = json!([]);
    }
    let saved = api::write_json(client, Service::Outlook, reqwest::Method::PATCH, &format!("{base}/{}", fetch::urlencode(id)), &patch)
        .map_err(|e| format!("Outlook made the draft but didn't take the reply: {e}. It's in Drafts, empty"))?;
    // Who it's to, as the saved draft says.
    let on = if saved["ToRecipients"].is_array() { &saved } else { &draft };
    let (_, people) = reply_people(&json!({"ToRecipients": on["ToRecipients"], "CcRecipients": on["CcRecipients"]}), "");
    let url = saved["WebLink"].as_str().or(draft["WebLink"].as_str()).unwrap_or("https://outlook.office.com/mail/drafts").to_string();
    Ok((url, people))
}

/// The people on `message`: its sender, To and Cc.
fn message_people(client: &Client, message: &str) -> Result<Value, String> {
    let url =
        format!("https://outlook.office.com/api/v2.0/me/messages/{}?$select=From,ToRecipients,CcRecipients", fetch::urlencode(message));
    api::get_json(client, Service::Outlook, &url).map_err(|e| format!("Outlook didn't say who the email went to: {e}"))
}

/// Whether to make the draft, and to whom: `Err(choice)` when the reply would reach more than one
/// person and `asked` doesn't say which (nothing is made then; never a reply-all by default).
pub fn decide(msg: &Value, me: &str, text: &str, asked: Option<Recipients>) -> Result<(Recipients, Option<Person>), Placed> {
    let (sender, recipients) = reply_people(msg, me);
    match asked {
        Some(r) => Ok((r, sender)),
        None if recipients.len() > 1 => Err(Placed::Choose { sender, recipients, confidential: looks_confidential(text) }),
        None => Ok((Recipients::All, sender)),
    }
}

/// One reply waiting for the Teams extension.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Waiting {
    pub conversation: String,
    pub text: String,
    pub html: String,
    /// Seconds since 1970 it was left; the extension can collect it for [`KEEP_SECS`].
    pub at: i64,
}

/// How long a reply waits for the Teams extension to collect it.
pub const KEEP_SECS: i64 = 10 * 60;

fn waiting_dir(data: &Path) -> PathBuf {
    data.join("reply-drafts")
}

/// The one-time key a waiting reply is kept under: letters and digits only, so it's safe as a file
/// name and in a link.
fn fresh_key() -> String {
    use std::time::{SystemTime, UNIX_EPOCH};
    let n = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0);
    format!("{n:x}{:x}", std::process::id())
}

fn valid_key(k: &str) -> bool {
    !k.is_empty() && k.len() <= 64 && k.bytes().all(|b| b.is_ascii_alphanumeric())
}

/// Leaves `text` for the Teams extension and gives the link that opens the chat with its key.
pub fn leave_for_teams(data: &Path, url: &str, conversation: &str, text: &str, now: i64) -> Result<String, String> {
    let dir = waiting_dir(data);
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    // Old ones nobody collected go.
    for e in std::fs::read_dir(&dir).into_iter().flatten().flatten() {
        let old =
            std::fs::read(e.path()).ok().and_then(|b| serde_json::from_slice::<Waiting>(&b).ok()).is_none_or(|w| now - w.at > KEEP_SECS);
        if old {
            let _ = std::fs::remove_file(e.path());
        }
    }
    let key = fresh_key();
    let w = Waiting { conversation: conversation.to_string(), text: reply_plain(text), html: reply_body_html(text), at: now };
    std::fs::write(dir.join(format!("{key}.json")), serde_json::to_vec(&w).map_err(|e| e.to_string())?).map_err(|e| e.to_string())?;
    Ok(teams_link(url, &key))
}

/// The chat's link with the key on it, before the `#` route so Teams' routing keeps the chat.
pub fn teams_link(url: &str, key: &str) -> String {
    let (before, route) = url.split_once('#').map(|(a, b)| (a, Some(b))).unwrap_or((url, None));
    let sep = if before.contains('?') { '&' } else { '?' };
    match route {
        Some(r) => format!("{before}{sep}brainstead-reply={key}#{r}"),
        None => format!("{before}{sep}brainstead-reply={key}"),
    }
}

/// The native host's `reply-draft` (from the Teams extension only): the reply left under `key`,
/// taken so it's typed in once.
pub fn take_teams(data: &Path, key: &str, now: i64) -> Value {
    if !valid_key(key) {
        return json!({"ok": false, "message": "That isn't a reply Brainstead left."});
    }
    let file = waiting_dir(data).join(format!("{key}.json"));
    let w = std::fs::read(&file).ok().and_then(|b| serde_json::from_slice::<Waiting>(&b).ok());
    let _ = std::fs::remove_file(&file);
    match w {
        Some(w) if now - w.at <= KEEP_SECS => json!({"ok": true, "conversation": w.conversation, "text": w.text, "html": w.html}),
        Some(_) => json!({"ok": false, "message": "That reply waited too long: put it in Teams again from Draft reply."}),
        None => json!({"ok": false, "message": "Brainstead has no reply waiting for this link (it was typed in already)."}),
    }
}

/// Puts `text` where the thread at `path` (in `vault`) is answered from, unsent.
pub fn place(data: &Path, vault: &Path, path: &str, text: &str, recipients: Option<Recipients>, now: i64) -> Result<Placed, String> {
    if text.trim().is_empty() {
        return Err("There's no reply to put there.".into());
    }
    if !path.starts_with("sources/") || path.split('/').any(|p| p == "..") {
        return Err("Only a captured thread in sources/ can be answered there.".into());
    }
    let kind = kind_of(path).ok_or("This isn't an email or a Teams chat: copy the reply instead.")?;
    let content = std::fs::read_to_string(vault.join(path)).map_err(|_| format!("{path} isn't there any more."))?;
    let links = source_links(&content);
    if kind == "teams" {
        let url = links.last().ok_or("This chat has no link to Teams: copy the reply instead.")?;
        let conv = conversation_id(url)
            .ok_or("Brainstead can't tell which Teams chat this was (it was captured by hand): copy the reply instead.")?;
        let link = leave_for_teams(data, url, &conv, text, now)?;
        return Ok(Placed::Teams { url: link });
    }
    let client = super::client();
    // A synced thread: its conversation, from what the sync wrote, so the reply goes on its latest message.
    let st = state::load(data);
    let conv = st.thread_paths.iter().find(|(_, p)| p.as_str() == path).map(|(c, _)| c.clone());
    let message = match conv {
        Some(c) => latest_in(&client, &c)?,
        None => None,
    }
    .or_else(|| links.iter().rev().find_map(|u| message_id(u)))
    .ok_or("Brainstead can't tell which Outlook message this was: copy the reply instead.")?;
    let me = super::auth::load().map(|s| fetch::my_address(&s)).unwrap_or_default();
    let (to, sender) = match decide(&message_people(&client, &message)?, &me, text, recipients) {
        Ok(d) => d,
        Err(choice) => return Ok(choice),
    };
    if to == Recipients::Sender && sender.is_none() {
        return Err("You sent the thread's latest email, so there's no sender to answer alone: reply to all, or copy the reply.".into());
    }
    let (url, people) = outlook_draft(&client, &message, text, to, sender.as_ref())?;
    let confidential = people.len() > 1 && looks_confidential(text);
    Ok(Placed::Outlook { url, addressed: addressed(&people), confidential })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_the_links_and_ids() {
        let c = "# Re launch\n\n**Source:** [Open in Outlook](https://outlook.office365.com/owa/?ItemID=AAMk%2Ba%2Fb%3D&exvsurl=1)\n\nbody";
        let l = source_links(c);
        assert_eq!(l, vec!["https://outlook.office365.com/owa/?ItemID=AAMk%2Ba%2Fb%3D&exvsurl=1"]);
        assert_eq!(message_id(&l[0]).as_deref(), Some("AAMk_a-b="));
        assert_eq!(message_id("https://outlook.office.com/mail/inbox/id/AAQk%2Fx%3D").as_deref(), Some("AAQk-x="));
        assert_eq!(message_id("https://outlook.office.com/mail/"), None);
        let t = "https://teams.microsoft.com/_#/conversations/19%3Aabc%40thread.v2";
        assert_eq!(conversation_id(t).as_deref(), Some("19:abc@thread.v2"));
        assert_eq!(conversation_id("https://teams.microsoft.com/v2/"), None);
        assert_eq!(teams_link(t, "k1"), "https://teams.microsoft.com/_?brainstead-reply=k1#/conversations/19%3Aabc%40thread.v2");
    }

    #[test]
    fn puts_the_reply_above_the_history() {
        // Raw HTML shows as typed.
        assert_eq!(reply_body_html("Hi Maya,\n\nYes <b> & done.\nLena"), "<p>Hi Maya,</p><p>Yes &lt;b&gt; &amp; done.<br>Lena</p>");
        assert_eq!(reply_body_html("<div onclick=x>hi</div>"), "&lt;div onclick=x&gt;hi&lt;/div&gt;");
        assert_eq!(reply_html("Hi"), "<div style=\"font-family:Aptos,Calibri,Arial,sans-serif;font-size:11pt\"><p>Hi</p></div>");
        let placed = with_reply("<html><body><div>old</div></body></html>", &reply_html("**Next steps**\n\n- Ship it"));
        assert_eq!(
            placed,
            "<html><body><div style=\"font-family:Aptos,Calibri,Arial,sans-serif;font-size:11pt\"><p><strong>Next steps</strong></p><ul><li>Ship it</li></ul></div><div>old</div></body></html>"
        );
        assert_eq!(
            with_reply("<html><BODY dir=\"ltr\"><div>old</div></body></html>", "<p>new</p>"),
            "<html><BODY dir=\"ltr\"><p>new</p><div>old</div></body></html>"
        );
        assert_eq!(with_reply("<div>old</div>", "<p>new</p>"), "<p>new</p><div>old</div>");
    }

    #[test]
    fn the_reply_is_light_markdown() {
        assert_eq!(
            reply_body_html("Yes, **Friday** works and *maybe* Monday."),
            "<p>Yes, <strong>Friday</strong> works and <em>maybe</em> Monday.</p>"
        );
        assert_eq!(
            reply_body_html("Two things:\n\n- the date\n- the budget"),
            "<p>Two things:</p><ul><li>the date</li><li>the budget</li></ul>"
        );
        assert_eq!(reply_body_html("1. first\n2. second"), "<ol><li>first</li><li>second</li></ol>");
        assert_eq!(reply_body_html("3. third\n4. fourth"), "<ol start=\"3\"><li>third</li><li>fourth</li></ol>");
        assert_eq!(
            reply_body_html("See [the plan](https://example.com/a?b=1&c=2)."),
            "<p>See <a href=\"https://example.com/a?b=1&amp;c=2\">the plan</a>.</p>"
        );
        // A link that isn't web, mail or phone is its text only.
        assert_eq!(reply_body_html("[click](javascript:alert(1))"), "<p>click</p>");
        // Headings are bold paragraphs, never big ones.
        assert_eq!(reply_body_html("# Update\n\n## Risks\nNone"), "<p><strong>Update</strong></p><p><strong>Risks</strong></p><p>None</p>");
    }

    #[test]
    fn the_plain_reply_has_no_marks() {
        assert_eq!(reply_plain("Hi Maya,\n\nYes <b> & done.\nLena"), "Hi Maya,\n\nYes <b> & done.\nLena");
        assert_eq!(
            reply_plain("**Next steps**\n\n- the *date*\n- [the plan](https://example.com)\n\n1. one\n2. two\n\nThanks"),
            "Next steps\n\n- the date\n- the plan (https://example.com)\n\n1. one\n2. two\n\nThanks"
        );
    }

    #[test]
    fn a_teams_reply_is_collected_once() {
        let d = tempfile::tempdir().unwrap();
        let link =
            leave_for_teams(d.path(), "https://teams.microsoft.com/_#/conversations/19%3Aa", "19:a", "Thanks\n\nLena", 1000).unwrap();
        let key = link.split("brainstead-reply=").nth(1).unwrap().split('#').next().unwrap().to_string();
        let got = take_teams(d.path(), &key, 1010);
        assert_eq!(got["ok"], true);
        assert_eq!(got["conversation"], "19:a");
        assert_eq!(got["html"], "<p>Thanks</p><p>Lena</p>");
        assert_eq!(take_teams(d.path(), &key, 1011)["ok"], false);
        assert_eq!(take_teams(d.path(), "../x", 1011)["ok"], false);
        // One left too long isn't typed in.
        let link = leave_for_teams(d.path(), "https://teams.microsoft.com/_#/conversations/19%3Aa", "19:a", "Late", 2000).unwrap();
        let key = link.split("brainstead-reply=").nth(1).unwrap().split('#').next().unwrap().to_string();
        assert_eq!(take_teams(d.path(), &key, 2000 + KEEP_SECS + 1)["ok"], false);
    }

    fn place_t(data: &Path, vault: &Path, path: &str, text: &str, now: i64) -> Result<Placed, String> {
        place(data, vault, path, text, None, now)
    }

    fn msg() -> Value {
        json!({
            "From": {"EmailAddress": {"Name": "Lena Park", "Address": "lena@acme.example"}},
            "ToRecipients": [
                {"EmailAddress": {"Name": "Me", "Address": "Me@Acme.example"}},
                {"EmailAddress": {"Name": "Maya Patel", "Address": "maya@acme.example"}},
                {"EmailAddress": {"Name": "Lena Park", "Address": "LENA@acme.example"}}
            ],
            "CcRecipients": [{"EmailAddress": {"Name": "", "Address": "omar@acme.example"}}, {"EmailAddress": {"Address": ""}}]
        })
    }

    #[test]
    fn works_out_who_a_reply_reaches() {
        let (sender, all) = reply_people(&msg(), "me@acme.example");
        assert_eq!(sender.unwrap().name, "Lena Park");
        // The sender first, the user left out, each once, Cc included (named by address when unnamed).
        let names: Vec<_> = all.iter().map(|p| p.name.as_str()).collect();
        assert_eq!(names, vec!["Lena Park", "Maya Patel", "omar@acme.example"]);
        // The user's own email: no sender to answer alone.
        let mine = json!({"From": {"EmailAddress": {"Name": "Me", "Address": "me@acme.example"}}, "ToRecipients": [{"EmailAddress": {"Name": "Lena", "Address": "lena@acme.example"}}]});
        let (sender, all) = reply_people(&mine, "ME@acme.example");
        assert!(sender.is_none());
        assert_eq!(all.len(), 1);
        assert_eq!(addressed(&all), "Lena only");
        assert_eq!(addressed(&reply_people(&msg(), "me@acme.example").1), "3 people");
    }

    #[test]
    fn asks_before_answering_more_than_one() {
        // Several people and no choice: nothing made, the choice asked for.
        match decide(&msg(), "me@acme.example", "Your performance rating is in", None) {
            Err(Placed::Choose { sender, recipients, confidential }) => {
                assert_eq!(sender.unwrap().address, "lena@acme.example");
                assert_eq!(recipients.len(), 3);
                assert!(confidential);
            }
            other => panic!("{other:?}"),
        }
        assert!(matches!(decide(&msg(), "me@acme.example", "Thursday works", None), Err(Placed::Choose { confidential: false, .. })));
        // A choice made goes as chosen.
        let (to, sender) = decide(&msg(), "me@acme.example", "Hi", Some(Recipients::Sender)).unwrap();
        assert_eq!((to, sender.unwrap().name.as_str()), (Recipients::Sender, "Lena Park"));
        assert_eq!(decide(&msg(), "me@acme.example", "Hi", Some(Recipients::All)).unwrap().0, Recipients::All);
        // One person: no question.
        let one = json!({"From": {"EmailAddress": {"Name": "Lena", "Address": "lena@acme.example"}}, "ToRecipients": [{"EmailAddress": {"Address": "me@acme.example"}}]});
        assert_eq!(decide(&one, "me@acme.example", "Hi", None).unwrap().0, Recipients::All);
        assert_eq!(Recipients::parse("sender"), Ok(Recipients::Sender));
        assert!(Recipients::parse("everyone").is_err());
        let j = serde_json::to_value(decide(&msg(), "me@acme.example", "Hi", None).unwrap_err()).unwrap();
        assert_eq!(j["to"], "choose");
        assert_eq!(j["recipients"][1]["name"], "Maya Patel");
    }

    #[test]
    fn spots_what_looks_confidential() {
        for t in ["Some feedback on Q3", "Your RATING", "the promotion case", "salary review", "update your baseball card", "performance"] {
            assert!(looks_confidential(t), "{t}");
        }
        for t in ["Thursday works", "baseball on Saturday", "the card reader"] {
            assert!(!looks_confidential(t), "{t}");
        }
    }

    #[test]
    fn refuses_what_it_cant_answer() {
        let d = tempfile::tempdir().unwrap();
        let v = d.path().join("vault");
        std::fs::create_dir_all(v.join("sources")).unwrap();
        std::fs::write(
            v.join("sources/Teams. Chat. Lena - 2026-11-20.md"),
            "# Lena\n\n**Source:** [Open in Teams](https://teams.microsoft.com/v2/)\n",
        )
        .unwrap();
        assert!(place_t(d.path(), &v, "sources/Teams. Chat. Lena - 2026-11-20.md", "Hi", 0).unwrap_err().contains("captured by hand"));
        assert!(place_t(d.path(), &v, "sources/Notes.md", "Hi", 0).is_err());
        assert!(place_t(d.path(), &v, "sources/../x.md", "Hi", 0).is_err());
        assert!(place_t(d.path(), &v, "sources/Email. Thread. X.md", " ", 0).is_err());
    }
}
