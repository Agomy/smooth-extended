//! What a notification can be answered with: its buttons, a field for words and lists to choose from, taken from its original
//! text (XML). Also the reminders that were put off for a while.
use crate::toast::{attr, end_of_tag, is_link};
use serde::{Deserialize, Serialize};

/// Minutes that Windows waits when a notification names none.
const REST: i64 = 9;

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Answers {
    pub lists: Vec<List>,
    pub text: Option<Entry>,
    pub buttons: Vec<Button>,
    /// It stays until somebody does something about it.
    pub reminder: bool,
    /// There is more to it than we can do, so Windows had better show it when it matters.
    pub lacks: bool,
}
/// Something to choose from.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct List {
    pub id: String,
    pub title: String,
    /// What the program calls each choice, and what the user reads.
    pub choices: Vec<(String, String)>,
    pub first: usize,
}
/// A field to write in.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Entry {
    pub id: String,
    pub hint: String,
    /// What is in it already.
    pub words: String,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Button {
    /// Empty where Windows has words of its own, for `Later` and `Dismiss`.
    pub label: String,
    pub does: Does,
    /// The field or list it belongs to.
    pub of: Option<String>,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Does {
    /// The program gets these words, and all that was written and chosen.
    Tell(String),
    /// It opens an address.
    Open(String),
    /// Say it again in a while.
    Later,
    Dismiss,
}

/// What a notification with this text can be answered with; `None` if it cannot be answered at all. `heard`: somebody hears
/// the words of its buttons.
pub fn read(xml: &str, heard: bool) -> Option<Answers> {
    let mut a = Answers::default();
    let mut fields = 0;
    let mut list = false;
    for (name, tag) in tags(xml) {
        let of = |n| attr(tag, n).unwrap_or_default();
        match name {
            "toast" => a.reminder = of("scenario").eq_ignore_ascii_case("reminder"),
            "input" if of("type").eq_ignore_ascii_case("text") => {
                fields += 1;
                list = false;
                a.text = Some(Entry { id: of("id"), hint: of("placeHolderContent"), words: of("defaultInput") });
            }
            "input" => {
                list = true;
                a.lists.push(List { id: of("id"), title: of("title"), choices: vec![], first: 0 });
                // Until its choices are known, by its name.
                a.lists.last_mut().unwrap().choices.push((of("defaultInput"), String::new()));
            }
            "selection" if list => a.lists.last_mut().unwrap().choices.push((of("id"), of("content"))),
            // Those in the menu of the banner are about the program, not about what it says.
            "action" if of("placement").eq_ignore_ascii_case("contextMenu") => {}
            "action" => {
                let words = of("arguments");
                let label = Some(of("content")).filter(|l| !l.trim().is_empty()).unwrap_or_else(|| of("hint-toolTip")).trim().to_string();
                let does = match of("activationType").to_ascii_lowercase().as_str() {
                    "protocol" if is_link(&words) => Some(Does::Open(words)),
                    "" | "foreground" | "background" if heard => Some(Does::Tell(words)),
                    "system" if words.eq_ignore_ascii_case("snooze") => Some(Does::Later),
                    "system" if words.eq_ignore_ascii_case("dismiss") => Some(Does::Dismiss),
                    _ => None,
                };
                // Without a word on it nobody knows what it is for.
                match does.filter(|d| !label.is_empty() || matches!(d, Does::Later | Does::Dismiss)) {
                    Some(does) => a.buttons.push(Button { label, does, of: attr(tag, "hint-inputId").filter(|i| !i.is_empty()) }),
                    None => a.lacks = true,
                }
            }
            _ => {}
        }
    }
    for l in &mut a.lists {
        let (first, _) = l.choices.remove(0);
        l.first = l.choices.iter().position(|c| c.0 == first).unwrap_or(0);
    }
    a.lists.retain(|l| !l.choices.is_empty());
    // Several fields make a form, and that is for the banner of Windows.
    (!a.buttons.is_empty() && fields < 2).then_some(a)
}
/// Whether its program wants no sound with it.
pub fn silent(xml: &str) -> bool {
    tags(xml).any(|(name, tag)| name == "audio" && attr(tag, "silent").is_some_and(|s| s.eq_ignore_ascii_case("true") || s == "1"))
}
/// Every tag that begins something, with its name and what it says. Comments and the like are none.
fn tags(xml: &str) -> impl Iterator<Item = (&str, &str)> {
    let mut rest = xml;
    std::iter::from_fn(move || loop {
        rest = &rest[rest.find('<')? + 1..];
        if let Some((body, end)) = [("!--", "-->"), ("?", "?>"), ("![CDATA[", "]]>")].iter().find_map(|(start, end)| Some((rest.strip_prefix(start)?, end))) {
            rest = body.split_once(end)?.1;
            continue;
        }
        let tag = &rest[..end_of_tag(rest)?];
        rest = &rest[tag.len()..];
        if !tag.starts_with('/') {
            let name = tag.find(|c: char| c.is_whitespace() || c == '/').unwrap_or(tag.len());
            return Some((&tag[..name], &tag[name..]));
        }
    })
}

impl Answers {
    /// Which choice of each list is on before anybody has touched it.
    pub fn picks(&self) -> Vec<usize> {
        self.lists.iter().map(|l| l.first).collect()
    }
    /// The button that sends what is in the field: the one that says so, or the only one there is.
    pub fn sends(&self) -> Option<usize> {
        let id = &self.text.as_ref()?.id;
        let mut tell = self.buttons.iter().enumerate().filter(|(_, b)| matches!(b.does, Does::Tell(_)));
        let own = self.buttons.iter().position(|b| b.of.as_ref() == Some(id) && matches!(b.does, Does::Tell(_)));
        own.or_else(|| tell.next().map(|b| b.0).filter(|_| tell.next().is_none()))
    }
    /// All that was written and chosen, by the names the program knows.
    pub fn given(&self, picks: &[usize], words: &str) -> Vec<(String, String)> {
        let lists = self.lists.iter().zip(picks).filter_map(|(l, i)| Some((l.id.clone(), l.choices.get(*i)?.0.clone())));
        self.text.iter().map(|t| (t.id.clone(), words.to_string())).chain(lists).collect()
    }
    /// How many minutes that button puts it off.
    pub fn minutes(&self, button: usize, picks: &[usize]) -> i64 {
        let of = self.buttons.get(button).and_then(|b| b.of.as_ref());
        let list = self.lists.iter().zip(picks).find(|(l, _)| Some(&l.id) == of);
        list.and_then(|(l, i)| l.choices.get(*i)?.0.trim().parse().ok()).filter(|m| *m > 0).unwrap_or(REST)
    }
}

/// A reminder that was put off.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Late {
    /// When to say it again, in seconds since 1970.
    pub due: i64,
    pub app: String,
    pub aumid: String,
    pub title: String,
    pub body: String,
    pub answers: Answers,
}
/// Take out those whose time has come, the earliest first.
pub fn due(all: &mut Vec<Late>, now: i64) -> Vec<Late> {
    let (mut out, rest): (Vec<_>, Vec<_>) = std::mem::take(all).into_iter().partition(|l| l.due <= now);
    *all = rest;
    out.sort_by_key(|l| l.due);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    const CHAT: &str = r#"<toast launch="chat=7"><visual><binding><text>Mira</text><text>&lt;action content="no"/></text></binding></visual>
        <!-- <action content="Hidden" arguments="h"/> -->
        <actions><input id="words" type="text" placeHolderContent="Write a &quot;reply&quot;"/>
        <action content="Reply" arguments="reply&amp;chat=7" activationType="background" hint-inputId="words"/>
        <action content="Mark as read" arguments="read"/><action content="Mute" arguments="mute" placement="contextMenu"/></actions></toast>"#;
    const EVENT: &str = r#"<toast scenario="reminder"><actions><input id="t" type="selection" defaultInput="15"><selection id="5" content="5 minutes"/><selection id="15" content="15 minutes"/></input>
        <action activationType="system" arguments="snooze" hint-inputId="t" content=""/><action activationType="system" arguments="dismiss" content="Close"/></actions></toast>"#;

    #[test]
    fn some_want_no_sound() {
        let xml = |audio: &str| format!("<toast><visual><binding><text>&lt;audio silent='true'/&gt;</text></binding></visual>{audio}</toast>");
        assert!([r#"<audio silent="true"/>"#, "<audio src='ms-winsoundevent:Notification.IM' silent='True' />"].iter().all(|a| silent(&xml(a))));
        assert!(!["", r#"<audio silent="false"/>"#, r#"<audio src="ms-winsoundevent:Notification.IM"/>"#, "<!-- <audio silent='true'/> -->"].iter().any(|a| silent(&xml(a))));
    }
    #[test]
    fn a_message_with_a_reply() {
        let a = read(CHAT, true).unwrap();
        assert_eq!(a.text, Some(Entry { id: "words".into(), hint: "Write a \"reply\"".into(), words: String::new() }));
        assert_eq!(a.buttons.iter().map(|b| b.label.as_str()).collect::<Vec<_>>(), ["Reply", "Mark as read"]);
        assert_eq!(a.buttons[0].does, Does::Tell("reply&chat=7".into()));
        assert_eq!((a.sends(), a.reminder, a.lacks), (Some(0), false, false));
        assert_eq!(a.given(&[], "See you"), [("words".to_string(), "See you".to_string())]);
    }
    #[test]
    fn nobody_hears_it() {
        assert_eq!(read(CHAT, false), None);
        let mixed = r#"<toast><actions><action content="A" arguments="a"/><action content="B" activationType="protocol" arguments="https://example.com/"/></actions></toast>"#;
        let a = read(mixed, false).unwrap();
        assert!(a.lacks && a.buttons.len() == 1);
        assert_eq!(a.buttons[0].does, Does::Open("https://example.com/".into()));
    }
    #[test]
    fn a_reminder_is_put_off() {
        let a = read(EVENT, false).unwrap();
        assert!(a.reminder && !a.lacks);
        assert_eq!(a.picks(), [1]);
        assert_eq!(a.buttons.iter().map(|b| (b.label.as_str(), &b.does)).collect::<Vec<_>>(), [("", &Does::Later), ("Close", &Does::Dismiss)]);
        assert_eq!((a.minutes(0, &[1]), a.minutes(0, &[0]), a.minutes(0, &[7]), a.minutes(1, &[0])), (15, 5, REST, REST));
        assert_eq!(a.given(&[0], ""), [("t".to_string(), "5".to_string())]);
    }
    #[test]
    fn some_cannot_be_answered() {
        for x in ["", "<toast>", "<toast><actions/></toast>", "<toast><actions><input id='a' type='text'/></actions></toast>", "<toast><actions><action content='a", "<!-- <action"] {
            assert_eq!(read(x, true), None, "{x}");
        }
        // Nothing that starts a program, and nothing without a word on it.
        for (kind, words, label) in [("protocol", r"C:\a.exe", "Go"), ("protocol", "file:///C:/a.exe", "Go"), ("system", "video", "Go"), ("other", "a", "Go"), ("", "a", " ")] {
            assert_eq!(read(&format!("<toast><action content='{label}' activationType='{kind}' arguments='{words}'/></toast>"), true), None, "{kind} {words}");
        }
        let form = "<toast><input id='a' type='text'/><input id='b' type='text'/><action content='Send' arguments='s'/></toast>";
        assert_eq!(read(form, true), None);
        let picture = "<toast><action content='' hint-toolTip='Like' imageUri='l.png' arguments='l'/></toast>";
        assert_eq!(read(picture, true).unwrap().buttons[0].label, "Like");
    }
    #[test]
    fn which_button_sends() {
        let of = |buttons: &str| read(&format!("<toast><input id='a' type='text'/>{buttons}</toast>"), true).unwrap().sends();
        assert_eq!(of("<action content='Send' arguments='s'/>"), Some(0));
        assert_eq!(of("<action content='Yes' arguments='y'/><action content='No' arguments='n'/>"), None, "it could be the wrong one");
        assert_eq!(of("<action content='No' arguments='n'/><action content='Send' arguments='s' hint-inputId='a'/>"), Some(1));
    }
    #[test]
    fn comes_back_in_time() {
        let late = |due| Late { due, ..Default::default() };
        let mut all = vec![late(30), late(10), late(20)];
        assert!(due(&mut all, 5).is_empty());
        assert_eq!(due(&mut all, 20), [late(10), late(20)]);
        assert_eq!(all, [late(30)]);
    }
    #[test]
    fn survives_a_restart() {
        let l = Late { due: 7, answers: read(CHAT, true).unwrap(), ..Default::default() };
        assert_eq!(serde_json::from_str::<Late>(&serde_json::to_string(&l).unwrap()).unwrap(), l);
    }
}
