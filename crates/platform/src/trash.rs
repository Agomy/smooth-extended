//! Puts a file or a folder into the recycle bin, and never anywhere else: what does not fit in there stays where it is. What Windows and
//! the programs need is not touched at all.
use std::path::{Component, Path, Prefix};
use std::sync::mpsc::channel;
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::Storage::FileSystem::GetVolumeNameForVolumeMountPointW;
use windows::Win32::System::Com::*;
use windows::Win32::System::Registry::HKEY_CURRENT_USER;
use windows::Win32::UI::Shell::*;

/// Folders at the top of any drive with nothing in them for people to clear away, with all that is in them.
const SYSTEM: [&str; 14] = [
    "windows",
    "program files",
    "program files (x86)",
    "programdata",
    "$recycle.bin",
    "system volume information",
    "recovery",
    "boot",
    "efi",
    "msocache",
    "perflogs",
    "windows.old",
    "documents and settings",
    "$winreagent",
];
/// Files there which Windows works with.
const FILES: [&str; 8] = ["pagefile.sys", "hiberfil.sys", "swapfile.sys", "bootmgr", "bootnxt", "ntldr", "dumpstack.log", "dumpstack.log.tmp"];
/// In the folder of a user: only these themselves, not what is in them.
const OWN: [&[&str]; 14] = [
    &["appdata"],
    &["appdata", "local"],
    &["appdata", "locallow"],
    &["appdata", "roaming"],
    &["appdata", "local", "packages"],
    &["appdata", "local", "programs"],
    &["desktop"],
    &["documents"],
    &["downloads"],
    &["music"],
    &["pictures"],
    &["videos"],
    &["onedrive"],
    &["favorites"],
];

/// Whether somebody may want this to go. `homes`: folders that must stay, wherever they are, and with them all they lie in.
pub fn may_go(path: &str, homes: &[String]) -> bool {
    let p = Path::new(path);
    let mut parts = p.components();
    let (Some(Component::Prefix(p)), Some(Component::RootDir)) = (parts.next(), parts.next()) else { return false };
    // The network has no bin.
    if !matches!(p.kind(), Prefix::Disk(_)) {
        return false;
    }
    let mut names = vec![];
    for c in parts {
        // Two dots, or a name that cannot be read, may lead anywhere.
        let Component::Normal(n) = c else { return false };
        let Some(n) = n.to_str() else { return false };
        names.push(n.to_lowercase());
    }
    let names: Vec<&str> = names.iter().map(|n| n.as_str()).collect();
    match names[..] {
        [] => return false,
        [top, ..] if SYSTEM.contains(&top) => return false,
        [file] if FILES.contains(&file) || file == "users" => return false,
        // Whose folder it is, and what Windows expects in it.
        ["users", _] | ["users", _, "appdata", "local" | "locallow" | "roaming", "microsoft", ..] => return false,
        ["users", _, ref own @ ..] if OWN.contains(&own) || own.len() == 1 && own[0].starts_with("ntuser") => return false,
        _ => {}
    }
    let lower = |s: &str| format!("{}\\", s.trim_end_matches('\\').to_lowercase());
    let me = lower(path);
    !homes.iter().any(|h| lower(h).starts_with(&me))
}
/// Where Windows, the programs, the user and this program are on this computer.
pub fn homes() -> Vec<String> {
    let mut all: Vec<String> = ["SystemRoot", "ProgramFiles", "ProgramFiles(x86)", "ProgramData", "PUBLIC", "USERPROFILE", "APPDATA", "LOCALAPPDATA", "OneDrive", "TEMP"]
        .into_iter()
        .filter_map(|n| std::env::var(n).ok())
        .filter(|v| !v.is_empty())
        .collect();
    unsafe {
        // People move these to other drives.
        for id in [FOLDERID_Desktop, FOLDERID_Documents, FOLDERID_Downloads, FOLDERID_Music, FOLDERID_Pictures, FOLDERID_Videos] {
            if let Ok(p) = SHGetKnownFolderPath(&id, KF_FLAG_DEFAULT, None) {
                all.extend(p.to_string());
                CoTaskMemFree(Some(p.0 as _));
            }
        }
    }
    all.extend(std::env::current_exe().ok().and_then(|p| Some(p.to_str()?.to_string())));
    all.push(crate::util::data_dir().to_string_lossy().into_owned());
    all
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refused {
    /// Windows or a program needs it.
    Needed,
    /// It is in use, too large for the recycle bin, or belongs to somebody else.
    Stays,
}

/// How many bytes the bin of a drive takes, if that is set. None at all where things are deleted at once.
fn room(letter: char) -> Option<u64> {
    let mut name = [0u16; 64];
    unsafe { GetVolumeNameForVolumeMountPointW(&HSTRING::from(format!("{letter}:\\")), &mut name).ok()? };
    let name = String::from_utf16_lossy(&name);
    let id = &name[name.find('{')?..=name.find('}')?];
    let key = format!(r"Software\Microsoft\Windows\CurrentVersion\Explorer\BitBucket\Volume\{id}");
    let read = |v| crate::util::reg_u32(HKEY_CURRENT_USER, &key, v);
    if read("NukeOnDelete") == Some(1) {
        return Some(0);
    }
    read("MaxCapacity").map(|mb| (mb as u64) << 20)
}

/// Move it there. Where it is then, if it went. `bytes`: how large it is. Must not run on the thread of the interface: a large folder takes its time.
pub fn throw(path: &str, bytes: u64) -> std::result::Result<String, Refused> {
    if !may_go(path, &homes()) {
        return Err(Refused::Needed);
    }
    if path.chars().next().and_then(room).is_some_and(|most| bytes > most) {
        return Err(Refused::Stays);
    }
    let path = path.to_string();
    // Windows does this only on a thread of the old kind, and nobody knows what this one is.
    let done = std::thread::spawn(move || unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let done = recycle(&path).ok();
        CoUninitialize();
        done
    });
    done.join().ok().flatten().ok_or(Refused::Stays)
}
unsafe fn recycle(path: &str) -> Result<String> {
    let item: IShellItem = SHCreateItemFromParsingName(&HSTRING::from(path), None)?;
    let op: IFileOperation = CoCreateInstance(&FileOperation, None, CLSCTX_ALL)?;
    // It says nothing itself, except if it was about to delete something for good. That the watcher stops before.
    op.SetOperationFlags(FOF_SILENT | FOF_NOCONFIRMATION | FOF_NOERRORUI | FOF_NOCONFIRMMKDIR | FOF_WANTNUKEWARNING | FOFX_RECYCLEONDELETE | FOFX_ADDUNDORECORD | FOFX_EARLYFAILURE)?;
    let (tx, rx) = channel();
    let watcher: IFileOperationProgressSink = Watcher(tx).into();
    op.DeleteItem(&item, &watcher)?;
    op.PerformOperations()?;
    if op.GetAnyOperationsAborted()?.as_bool() {
        return Err(E_ABORT.into());
    }
    rx.try_recv().map_err(|_| E_FAIL.into())
}

/// Lets nothing be deleted that would not come to lie in the recycle bin, and tells where it is there.
#[implement(IFileOperationProgressSink)]
struct Watcher(std::sync::mpsc::Sender<String>);
impl IFileOperationProgressSink_Impl for Watcher_Impl {
    fn PreDeleteItem(&self, flags: u32, _: Ref<IShellItem>) -> Result<()> {
        if flags & TSF_DELETE_RECYCLE_IF_POSSIBLE.0 as u32 == 0 {
            return Err(E_ABORT.into());
        }
        Ok(())
    }
    fn PostDeleteItem(&self, _: u32, _: Ref<IShellItem>, done: HRESULT, there: Ref<IShellItem>) -> Result<()> {
        if done.is_ok() {
            // Without a new place it is not in the bin.
            if let Some(i) = there.as_ref() {
                unsafe {
                    if let Ok(p) = i.GetDisplayName(SIGDN_FILESYSPATH) {
                        let _ = self.0.send(p.to_string().unwrap_or_default());
                        CoTaskMemFree(Some(p.0 as _));
                    }
                }
            }
        }
        Ok(())
    }
    fn StartOperations(&self) -> Result<()> {
        Ok(())
    }
    fn FinishOperations(&self, _: HRESULT) -> Result<()> {
        Ok(())
    }
    fn PreRenameItem(&self, _: u32, _: Ref<IShellItem>, _: &PCWSTR) -> Result<()> {
        Ok(())
    }
    fn PostRenameItem(&self, _: u32, _: Ref<IShellItem>, _: &PCWSTR, _: HRESULT, _: Ref<IShellItem>) -> Result<()> {
        Ok(())
    }
    fn PreMoveItem(&self, _: u32, _: Ref<IShellItem>, _: Ref<IShellItem>, _: &PCWSTR) -> Result<()> {
        Ok(())
    }
    fn PostMoveItem(&self, _: u32, _: Ref<IShellItem>, _: Ref<IShellItem>, _: &PCWSTR, _: HRESULT, _: Ref<IShellItem>) -> Result<()> {
        Ok(())
    }
    fn PreCopyItem(&self, _: u32, _: Ref<IShellItem>, _: Ref<IShellItem>, _: &PCWSTR) -> Result<()> {
        Ok(())
    }
    fn PostCopyItem(&self, _: u32, _: Ref<IShellItem>, _: Ref<IShellItem>, _: &PCWSTR, _: HRESULT, _: Ref<IShellItem>) -> Result<()> {
        Ok(())
    }
    fn PreNewItem(&self, _: u32, _: Ref<IShellItem>, _: &PCWSTR) -> Result<()> {
        Ok(())
    }
    fn PostNewItem(&self, _: u32, _: Ref<IShellItem>, _: &PCWSTR, _: &PCWSTR, _: u32, _: HRESULT, _: Ref<IShellItem>) -> Result<()> {
        Ok(())
    }
    fn UpdateProgress(&self, _: u32, _: u32) -> Result<()> {
        Ok(())
    }
    fn ResetTimer(&self) -> Result<()> {
        Ok(())
    }
    fn PauseTimer(&self) -> Result<()> {
        Ok(())
    }
    fn ResumeTimer(&self) -> Result<()> {
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn what_windows_and_the_programs_need_stays() {
        let homes = [r"D:\Mine\Documents".to_string(), r"C:\Users\Alex\AppData\Local\Temp".into(), r"E:\Tools\smooth.exe".into()];
        for p in [
            r"C:\",
            "C:",
            "",
            r"Users\Alex\x",
            r"\\server\share\x",
            r"C:\Windows",
            r"c:\WINDOWS\System32\x.dll",
            r"D:\Program Files\App",
            r"C:\Program Files (x86)\App\x",
            r"C:\ProgramData\x",
            r"C:\$Recycle.Bin\S-1\$R1",
            r"C:\pagefile.sys",
            r"C:\Users",
            r"C:\Users\Alex",
            r"C:\Users\Alex\",
            r"C:\Users\Alex\Downloads\..\..\..\Windows",
            r"C:\Users\Alex\AppData",
            r"C:\Users\Alex\AppData\Local",
            r"C:\Users\Alex\AppData\Roaming\Microsoft\Windows",
            r"C:\Users\Alex\NTUSER.DAT",
            r"C:\Users\Alex\Desktop",
            r"D:\Mine",
            r"D:\mine\documents",
            r"C:\Users\Alex\AppData\Local\Temp",
            r"E:\Tools",
        ] {
            assert!(!may_go(p, &homes), "{p}");
        }
        for p in [
            r"C:\Users\Alex\Downloads\old.zip",
            r"C:\Users\Alex\AppData\Local\Studio\cache",
            r"D:\Mine\Documents\x",
            r"D:\Mine\Doc",
            r"D:\Games\Quest",
            r"C:\Users\Alex\AppData\Local\Temp\x",
            r"C:\Old\Windows",
        ] {
            assert!(may_go(p, &homes), "{p}");
        }
    }
    #[test]
    fn this_computer_has_its_homes() {
        let all = homes();
        assert!(all.len() > 10 && all.iter().all(|h| !may_go(h, &all)), "{all:?}");
    }
    #[test]
    #[ignore = "puts a file and a folder of its own into the recycle bin, and clears them out of there"]
    fn it_can_be_brought_back() {
        let dir = std::env::temp_dir().join(format!("smooth-throw-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("folder").join("deep")).unwrap();
        std::fs::write(dir.join("folder").join("deep").join("a.txt"), "within").unwrap();
        std::fs::write(dir.join("b.txt"), "alone").unwrap();
        for (name, inner, says) in [("folder", r"deep\a.txt", "within"), ("b.txt", "", "alone")] {
            let was = dir.join(name);
            let now = std::thread::spawn(move || throw(was.to_str().unwrap(), 11)).join().unwrap().unwrap();
            println!("{now}");
            assert!(!dir.join(name).exists() && now.to_lowercase().contains("$recycle.bin"));
            let now = Path::new(&now);
            assert_eq!(std::fs::read_to_string(if inner.is_empty() { now.into() } else { now.join(inner) }).unwrap(), says);
            // Only what this test has made: the file, and what Windows wrote down about it.
            let about = now.with_file_name(now.file_name().unwrap().to_str().unwrap().replacen("$R", "$I", 1));
            assert!(about.exists());
            std::fs::remove_file(about).unwrap();
            if now.is_dir() { std::fs::remove_dir_all(now) } else { std::fs::remove_file(now) }.unwrap();
        }
        // One that is open stays, and one there is no room for.
        std::fs::write(dir.join("c.txt"), "open").unwrap();
        let open = {
            use std::os::windows::fs::OpenOptionsExt;
            std::fs::OpenOptions::new().read(true).share_mode(0).open(dir.join("c.txt")).unwrap()
        };
        let path = dir.join("c.txt").to_str().unwrap().to_string();
        assert_eq!(std::thread::spawn(move || throw(&path, 4)).join().unwrap(), Err(Refused::Stays));
        assert_eq!(throw(dir.join("none").to_str().unwrap(), 0), Err(Refused::Stays));
        drop(open);
        let most = room(dir.to_str().unwrap().chars().next().unwrap());
        println!("the bin takes {most:?}");
        if let Some(most) = most {
            assert_eq!(throw(dir.join("c.txt").to_str().unwrap(), most + 1), Err(Refused::Stays));
        }
        assert!(dir.join("c.txt").exists());
        std::fs::remove_dir_all(dir).unwrap();
    }
}
