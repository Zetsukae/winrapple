//! The XML of a message, as Windows documents it: only its actions, never its text.

use super::{Acts, Button, Kind, Reply, Stay};
use quick_xml::{Reader, XmlVersion, events::{BytesStart, Event}};
use std::collections::HashMap;

/// As many as Windows takes.
const MAX: usize = 5;

fn attributes(tag: &BytesStart) -> HashMap<String, String> {
    tag.attributes().flatten().filter_map(|a| {
        let name = std::str::from_utf8(a.key.local_name().into_inner()).ok()?.to_string();
        Some((name, a.normalized_value(XmlVersion::Implicit1_0).ok()?.into_owned()))
    }).collect()
}

/// A link that opens in the program for its scheme. Never a file or a program: a message must not start those.
pub(super) fn is_link(s: &str) -> bool {
    let Some((scheme, _)) = s.split_once(':') else { return false };
    scheme.len() > 1 && scheme.starts_with(|c: char| c.is_ascii_alphabetic())
        && scheme.chars().all(|c| c.is_ascii_alphanumeric() || "+-.".contains(c))
        && !["file", "shell", "search-ms", "javascript"].contains(&scheme.to_ascii_lowercase().as_str())
        && !s.chars().any(|c| c.is_control() || c == '"')
}

pub(super) fn parse(xml: &str) -> Option<Acts> {
    let mut reader = Reader::from_str(xml.trim_start_matches('\u{feff}'));
    reader.config_mut().expand_empty_elements = true;
    let mut out = Acts { snooze_min: 9, ..Acts::default() };
    let (mut text, mut field_of) = (None, Vec::new());
    let (mut select, mut snooze_by) = (None, None); // the list being read; the list that holds the snooze time
    loop {
        let tag = match reader.read_event() {
            Ok(Event::Start(tag)) => tag,
            Ok(Event::Eof) => break,
            Err(_) => return None,
            _ => continue,
        };
        let mut a = attributes(&tag);
        let mut take = |k: &str| a.remove(k).unwrap_or_default();
        match tag.local_name().as_ref() {
            b"toast" => {
                out.stay = match (take("scenario").to_ascii_lowercase().as_str(), take("duration").as_str()) {
                    ("incomingcall" | "alarm" | "reminder", _) => Stay::UntilAnswered,
                    (_, "long") => Stay::Long,
                    _ => Stay::Short,
                };
            }
            b"input" => {
                let id = take("id");
                if id.is_empty() {
                    continue;
                }
                let list = take("type") == "selection";
                out.inputs.push((id.clone(), take("defaultInput")));
                if list {
                    select = Some(out.inputs.len() - 1);
                } else if text.is_none() {
                    text = Some((id, take("placeHolderContent")));
                }
            }
            // a list without a chosen entry starts with its first one
            b"selection" => {
                if let Some(i) = select.filter(|&i: &usize| out.inputs[i].1.is_empty()) {
                    out.inputs[i].1 = take("id");
                }
            }
            b"action" if out.buttons.len() < MAX && take("placement") != "contextMenu" => {
                let (args, label, by) = (take("arguments"), take("content").split_whitespace().collect::<Vec<_>>().join(" "), take("hint-inputId"));
                let kind = match take("activationType").to_ascii_lowercase().as_str() {
                    "protocol" if is_link(&args) => Kind::Link,
                    "protocol" => continue,
                    "system" if args == "snooze" => Kind::Snooze,
                    "system" if args == "dismiss" => Kind::Dismiss,
                    "system" => continue,
                    _ => Kind::App,
                };
                if kind == Kind::Snooze {
                    snooze_by = Some(by.clone());
                } else if label.is_empty() && kind != Kind::Dismiss {
                    continue; // only a picture: we could not say what it does
                }
                field_of.push(by);
                out.buttons.push(Button { label, args, kind });
            }
            _ => {}
        }
    }
    if let Some((id, hint)) = text {
        let is_app = |i: &usize| out.buttons[*i].kind == Kind::App;
        // the button the app put beside the field, else its first one
        let button = field_of.iter().position(|f| *f == id).filter(is_app).or_else(|| (0..out.buttons.len()).find(is_app));
        out.reply = button.map(|button| Reply { id, hint, button });
    }
    if let Some(min) = snooze_by.and_then(|id| out.inputs.iter().find(|(i, _)| *i == id)).and_then(|(_, v)| v.parse().ok()) {
        out.snooze_min = std::cmp::Ord::clamp(min, 1, 24 * 60);
    }
    Some(out)
}

/// The class a Store app names for clicks on its messages, from its manifest.
pub(super) fn manifest_activator(xml: &str, app: &str) -> Option<String> {
    let mut reader = Reader::from_str(xml.trim_start_matches('\u{feff}'));
    reader.config_mut().expand_empty_elements = true;
    let mut ours = false;
    loop {
        match reader.read_event() {
            Ok(Event::Start(tag)) => match tag.local_name().as_ref() {
                b"Application" => ours = attributes(&tag).get("Id").is_some_and(|id| id == app),
                b"ToastNotificationActivation" if ours => return attributes(&tag).remove("ToastActivatorCLSID"),
                _ => {}
            },
            Ok(Event::Eof) | Err(_) => return None,
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_chat_message_has_a_reply_field_and_its_buttons() {
        let a = parse(r#"<toast launch="open"><visual><binding template="ToastGeneric"><text>Sam</text></binding></visual><actions>
            <input id="box" type="text" placeHolderContent="Reply to &amp; Sam"/>
            <action content="Like" arguments="like=1&amp;x=2"/><action content="Send" arguments="send" hint-inputId="box" activationType="background"/>
            <action content="Mute" arguments="m" placement="contextMenu"/></actions></toast>"#).unwrap();
        assert_eq!(a.buttons.iter().map(|b| (b.label.as_str(), b.args.as_str())).collect::<Vec<_>>(), [("Like", "like=1&x=2"), ("Send", "send")]);
        assert_eq!(a.reply, Some(Reply { id: "box".into(), hint: "Reply to & Sam".into(), button: 1 }));
        assert_eq!((a.inputs, a.stay), (vec![("box".into(), String::new())], Stay::Short));
    }

    #[test]
    fn a_reminder_waits_and_knows_its_snooze_time() {
        let a = parse(r#"<toast scenario="reminder"><actions><input id="t" type="selection" defaultInput="15"><selection id="5" content="5 min"/><selection id="15" content="15 min"/></input>
            <action activationType="system" arguments="snooze" hint-inputId="t" content=""/><action activationType="system" arguments="dismiss" content=""/></actions></toast>"#).unwrap();
        assert_eq!(a.buttons.iter().map(|b| b.kind).collect::<Vec<_>>(), [Kind::Snooze, Kind::Dismiss]);
        assert_eq!((a.snooze_min, a.stay, a.reply), (15, Stay::UntilAnswered, None));
        let first = parse(r#"<toast><actions><input id="t" type="selection"><selection id="5"/><selection id="9"/></input></actions></toast>"#).unwrap();
        assert_eq!(first.inputs, [("t".to_string(), "5".to_string())]);
    }

    #[test]
    fn only_real_links_are_opened_and_broken_messages_have_no_buttons() {
        for ok in ["https://example.com/a?b", "ms-settings:display", "slack://x"] {
            assert!(is_link(ok), "{ok}");
        }
        for bad in ["C:\\a.exe", "file:///c:/a.exe", "FILE:x", "calc.exe", "", "shell:startup", "https://a\" b", ":x"] {
            assert!(!is_link(bad), "{bad}");
        }
        let a = parse(r#"<toast><actions><action activationType="protocol" content="Run" arguments="c:\a.exe"/><action content="" arguments="x"/></actions></toast>"#).unwrap();
        assert!(a.buttons.is_empty());
        assert!(parse("<toast><actions></toast>").is_none());
    }

    #[test]
    fn a_store_app_names_its_class_per_application() {
        let xml = r#"<Package><Applications><Application Id="A"><Extensions/></Application><Application Id="B"><Extensions><desktop:Extension>
            <desktop:ToastNotificationActivation ToastActivatorCLSID="71E3DFFE-A4AD-4A16-A15B-7C85A2111AD8"/></desktop:Extension></Extensions></Application></Applications></Package>"#;
        assert_eq!(manifest_activator(xml, "A"), None);
        assert_eq!(manifest_activator(xml, "B").as_deref(), Some("71E3DFFE-A4AD-4A16-A15B-7C85A2111AD8"));
    }
}
