//! The buttons of notifications: which ones there are, and telling a program that one was pressed.
use crate::sqlite::Db;
use smooth_core::answers::{read, silent, Answers};
use std::collections::{HashMap, HashSet};
use std::ffi::CStr;
use windows::core::*;
use windows::Win32::System::Com::{CoAllowSetForegroundWindow, CoCreateInstance, CLSCTX_LOCAL_SERVER};
use windows::Win32::UI::Notifications::{INotificationActivationCallback, NOTIFICATION_USER_INPUT_DATA};

/// What is to know about notifications apart from what they say, by their number.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Known {
    pub answers: HashMap<u32, Answers>,
    /// Those whose programs want no sound.
    pub silent: HashSet<u32>,
}

/// What the notifications Windows lists now can be answered with, by their number. `heard` remembers which programs listen,
/// as finding out takes a while. `None` when the list cannot be read.
pub fn all(heard: &mut HashMap<String, bool>) -> Option<Known> {
    answers(&Db::open(&crate::notify::database()?)?, heard, |id| crate::apps::listener(id).is_some())
}
fn answers(db: &Db, heard: &mut HashMap<String, bool>, listens: impl Fn(&str) -> bool) -> Option<Known> {
    const ALL: &CStr = c"SELECT n.Id, n.Payload, h.PrimaryId FROM Notification n JOIN NotificationHandler h ON h.RecordId = n.HandlerId WHERE n.Type = 'toast'";
    let mut rows: Vec<[String; 3]> = db.rows(ALL, 0)?.into_iter().filter_map(|r| r.try_into().ok()).collect();
    let silent = rows.iter().filter(|r| silent(&r[1])).filter_map(|r| r[0].parse().ok()).collect();
    rows.retain(|r| r[1].contains("<action"));
    // A program that has gone from the list may be another version when it comes back.
    heard.retain(|app, _| rows.iter().any(|r| r[2] == *app));
    let mut out = HashMap::new();
    for [id, xml, sender] in rows {
        let heard = *heard.entry(sender).or_insert_with_key(|s| listens(s));
        if let (Ok(id), Some(a)) = (id.parse(), read(&xml, heard)) {
            out.insert(id, a);
        }
    }
    Some(Known { answers: out, silent })
}

/// Tell a program that a button of its notification was pressed, and what was written and chosen, as Windows does. It is
/// started if it does not run. `false` when nobody took it.
pub fn press(aumid: &str, words: &str, given: &[(String, String)]) -> bool {
    crate::apps::listener(aumid).is_some_and(|class| tell(&class, aumid, words, given).is_ok())
}
fn tell(class: &GUID, aumid: &str, words: &str, given: &[(String, String)]) -> Result<()> {
    let given: Vec<(HSTRING, HSTRING)> = given.iter().map(|(k, v)| (k.into(), v.into())).collect();
    let data: Vec<_> = given.iter().map(|(k, v)| NOTIFICATION_USER_INPUT_DATA { Key: PCWSTR(k.as_ptr()), Value: PCWSTR(v.as_ptr()) }).collect();
    unsafe {
        let who: INotificationActivationCallback = CoCreateInstance(class, None, CLSCTX_LOCAL_SERVER)?;
        // It may come to the front.
        let _ = CoAllowSetForegroundWindow(&who, None);
        who.Activate(&HSTRING::from(aumid), &HSTRING::from(words), &data)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::mpsc::{channel, Sender};
    use windows::Win32::System::Com::*;
    use windows::Win32::UI::Notifications::INotificationActivationCallback_Impl;

    type Heard = (String, String, Vec<(String, String)>);
    /// Stands for a program whose notifications have buttons.
    #[implement(INotificationActivationCallback)]
    struct Ear(Sender<Heard>);
    impl INotificationActivationCallback_Impl for Ear_Impl {
        fn Activate(&self, app: &PCWSTR, words: &PCWSTR, data: *const NOTIFICATION_USER_INPUT_DATA, n: u32) -> Result<()> {
            unsafe {
                let data = if n == 0 { &[] } else { std::slice::from_raw_parts(data, n as usize) };
                let data = data.iter().map(|d| Ok((d.Key.to_string()?, d.Value.to_string()?))).collect::<Result<_>>()?;
                let _ = self.0.send((app.to_string()?, words.to_string()?, data));
            }
            Ok(())
        }
    }
    #[implement(IClassFactory)]
    struct Door(INotificationActivationCallback);
    impl IClassFactory_Impl for Door_Impl {
        fn CreateInstance(&self, _: Ref<IUnknown>, iid: *const GUID, out: *mut *mut std::ffi::c_void) -> Result<()> {
            unsafe { self.0.query(iid, out).ok() }
        }
        fn LockServer(&self, _: BOOL) -> Result<()> {
            Ok(())
        }
    }
    #[test]
    fn the_program_gets_what_was_written() {
        let class = GUID::from_u128(0x6b1f7c02_31de_4f0a_8d3e_0a7c5be2f490 ^ std::process::id() as u128);
        let (tx, rx) = channel();
        let given = [("words", "Grüße, 8 Uhr 👋"), ("t", "15"), ("none", "")].map(|(k, v)| (k.to_string(), v.to_string()));
        unsafe {
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
            assert!(tell(&class, "Some.App", "a", &given).is_err(), "nobody listens yet");
            let door: IClassFactory = Door(Ear(tx).into()).into();
            let open = CoRegisterClassObject(&class, &door, CLSCTX_LOCAL_SERVER, REGCLS_MULTIPLEUSE).unwrap();
            tell(&class, "Some.App", "reply&chat=7", &given).unwrap();
            tell(&class, "Some.App", "read", &[]).unwrap();
            CoRevokeClassObject(open).unwrap();
        }
        assert_eq!(rx.try_recv().unwrap(), ("Some.App".into(), "reply&chat=7".into(), given.to_vec()));
        assert_eq!(rx.try_recv().unwrap(), ("Some.App".into(), "read".into(), vec![]));
    }
    #[test]
    fn only_what_somebody_hears_is_offered() {
        let db = Db::open(std::path::Path::new(":memory:")).unwrap();
        assert!(answers(&db, &mut HashMap::new(), |_| true).is_none(), "a list that looks different is not an empty one");
        for sql in [
            c"CREATE TEMP TABLE NotificationHandler (RecordId, PrimaryId)",
            c"CREATE TEMP TABLE Notification (Id, HandlerId, Type, Payload)",
            c"INSERT INTO NotificationHandler VALUES (1, 'Chat'), (2, 'Deaf')",
            c"INSERT INTO Notification SELECT column1, column2, column3, CAST(column4 AS BLOB) FROM (VALUES
              (1, 1, 'toast', '<toast><actions><action content=\"Reply\" arguments=\"r\"/></actions></toast>'), (2, 2, 'toast', '<toast><actions><action content=\"Reply\" arguments=\"r\"/></actions></toast>'),
              (3, 1, 'toast', '<toast><audio silent=\"true\"/></toast>'), (4, 1, 'tile', '<action content=\"a\" arguments=\"b\"/>'), (5, 1, 'toast', '<toast><action content=\"Read\" arguments=\"d\"/></toast>'))",
        ] {
            db.rows(sql, 0).unwrap();
        }
        let asked = std::cell::RefCell::new(vec![]);
        let mut heard = HashMap::from([("Gone".to_string(), true)]);
        let listens = |id: &str| {
            asked.borrow_mut().push(id.to_string());
            id == "Chat"
        };
        let known = answers(&db, &mut heard, listens).unwrap();
        let mut ids: Vec<u32> = known.answers.into_keys().collect();
        ids.sort();
        assert_eq!((ids, known.silent), (vec![1, 5], HashSet::from([3])));
        answers(&db, &mut heard, listens).unwrap();
        asked.borrow_mut().sort();
        assert_eq!(*asked.borrow(), ["Chat", "Deaf"], "each is looked up once");
        assert!(!heard.contains_key("Gone"));
    }
}
