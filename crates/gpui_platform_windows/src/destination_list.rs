use std::{ffi::OsString, mem, path::PathBuf, sync::Arc};

use itertools::Itertools;
use parking_lot::Mutex;
use smallvec::SmallVec;
use windows::{
    Win32::{
        Foundation::{E_ACCESSDENIED, PROPERTYKEY},
        System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance, StructuredStorage::PROPVARIANT},
        UI::{
            Controls::INFOTIPSIZE,
            Shell::{
                Common::{IObjectArray, IObjectCollection},
                DestinationList, EnumerableObjectCollection, ICustomDestinationList, IShellLinkW,
                PropertiesSystem::IPropertyStore,
                ShellLink,
            },
        },
    },
    core::{GUID, HSTRING, Interface},
};

use gpui::{Action, BackgroundExecutor, MenuItem, SharedString, Task};
use gpui_util::ResultExt;

use crate::platform::encode_arguments;

#[derive(Default)]
pub(crate) struct JumpList {
    actions: Vec<Box<dyn Action>>,
    recent_folders: Arc<Mutex<RecentFolders>>,
}

#[derive(Default)]
struct RecentFolders {
    folders: Vec<SmallVec<[PathBuf; 2]>>,
    /// What the user removed that `update_jump_list` hasn't returned yet. Windows only
    /// reports it until the next jump list is committed.
    removed: Vec<SmallVec<[PathBuf; 2]>>,
}

impl RecentFolders {
    fn drop_removed(&mut self) {
        self.folders.retain(|folder| !self.removed.contains(folder));
    }
}

/// Commits the jump list without the folders the user removed from it. Returns those folders
/// only if `returns_removed`, so that a dock menu change doesn't lose them.
fn publish(
    recent_folders: &Mutex<RecentFolders>,
    returns_removed: bool,
    commit: impl FnOnce(&[SmallVec<[PathBuf; 2]>]) -> anyhow::Result<Vec<SmallVec<[PathBuf; 2]>>>,
) -> Vec<SmallVec<[PathBuf; 2]>> {
    let folders = {
        let mut recent_folders = recent_folders.lock();
        recent_folders.drop_removed();
        recent_folders.folders.clone()
    };
    let removed = commit(&folders).log_err().unwrap_or_default();
    let mut recent_folders = recent_folders.lock();
    recent_folders.removed.extend(removed);
    recent_folders.drop_removed();
    if returns_removed {
        mem::take(&mut recent_folders.removed)
    } else {
        Vec::new()
    }
}

impl JumpList {
    pub(crate) fn action(&self, index: usize) -> Option<Box<dyn Action>> {
        self.actions.get(index).map(|action| action.boxed_clone())
    }

    pub(crate) fn update(
        &mut self,
        executor: BackgroundExecutor,
        menus: Vec<MenuItem>,
        entries: Option<Vec<SmallVec<[PathBuf; 2]>>>,
    ) -> Task<Vec<SmallVec<[PathBuf; 2]>>> {
        let returns_removed = entries.is_some();
        if let Some(entries) = entries {
            self.recent_folders.lock().folders = entries;
        }
        let (names, actions): (Vec<_>, _) = menus
            .into_iter()
            .filter_map(|item| match item {
                MenuItem::Action { name, action, .. } => Some((name, action)),
                MenuItem::Separator | MenuItem::Submenu(_) | MenuItem::SystemMenu(_) => {
                    log::error!("Only `MenuItem::Action` is supported for dock menu on Windows.");
                    None
                }
            })
            .unzip();
        self.actions = actions;
        let recent_folders = self.recent_folders.clone();
        executor.spawn(async move {
            publish(&recent_folders, returns_removed, |folders| {
                update_jump_list(folders, &names)
            })
        })
    }
}

// This code is based on the example from Microsoft:
// https://github.com/microsoft/Windows-classic-samples/blob/main/Samples/Win7Samples/winui/shell/appshellintegration/RecipePropertyHandler/RecipePropertyHandler.cpp
fn update_jump_list(
    recent_workspaces: &[SmallVec<[PathBuf; 2]>],
    dock_menus: &[SharedString],
) -> anyhow::Result<Vec<SmallVec<[PathBuf; 2]>>> {
    let (list, removed) = create_destination_list()?;
    add_recent_folders(&list, recent_workspaces, removed.as_ref())?;
    add_dock_menu(&list, dock_menus)?;
    unsafe { list.CommitList() }?;
    Ok(removed)
}

// Copied from:
// https://github.com/microsoft/windows-rs/blob/0fc3c2e5a13d4316d242bdeb0a52af611eba8bd4/crates/libs/windows/src/Windows/Win32/Storage/EnhancedStorage/mod.rs#L1881
const PKEY_TITLE: PROPERTYKEY = PROPERTYKEY {
    fmtid: GUID::from_u128(0xf29f85e0_4ff9_1068_ab91_08002b27b3d9),
    pid: 2,
};

fn create_destination_list() -> anyhow::Result<(ICustomDestinationList, Vec<SmallVec<[PathBuf; 2]>>)>
{
    let list: ICustomDestinationList =
        unsafe { CoCreateInstance(&DestinationList, None, CLSCTX_INPROC_SERVER) }?;

    let mut slots = 0;
    let user_removed: IObjectArray = unsafe { list.BeginList(&mut slots) }?;

    let count = unsafe { user_removed.GetCount() }?;
    if count == 0 {
        return Ok((list, Vec::new()));
    }

    let mut removed = Vec::with_capacity(count as usize);
    for i in 0..count {
        let shell_link: IShellLinkW = unsafe { user_removed.GetAt(i)? };
        let description = {
            // INFOTIPSIZE is the maximum size of the buffer
            // see https://learn.microsoft.com/en-us/windows/win32/api/shobjidl_core/nf-shobjidl_core-ishelllinkw-getdescription
            let mut buffer = [0u16; INFOTIPSIZE as usize];
            unsafe { shell_link.GetDescription(&mut buffer)? };
            // Counted here rather than with ICU's `u_strlen`, which would make every app need
            // `icuuc.dll` to start, only for this.
            let len = buffer
                .iter()
                .position(|&unit| unit == 0)
                .unwrap_or(buffer.len());
            String::from_utf16_lossy(&buffer[..len])
        };
        let args = description.split('\n').map(PathBuf::from).collect();

        removed.push(args);
    }

    Ok((list, removed))
}

fn add_dock_menu(list: &ICustomDestinationList, dock_menus: &[SharedString]) -> anyhow::Result<()> {
    // `AddUserTasks` rejects an empty collection.
    if dock_menus.is_empty() {
        return Ok(());
    }
    unsafe {
        let tasks: IObjectCollection =
            CoCreateInstance(&EnumerableObjectCollection, None, CLSCTX_INPROC_SERVER)?;
        for (idx, name) in dock_menus.iter().enumerate() {
            let argument = HSTRING::from(format!("--dock-action {idx}"));
            let display = name.as_str();
            let description = HSTRING::from(match display {
                "New Window" => "Opens a new window",
                name => name,
            });
            let task = create_shell_link(argument, description, None, display)?;
            tasks.AddObject(&task)?;
        }
        list.AddUserTasks(&tasks)?;
        Ok(())
    }
}

fn add_recent_folders(
    list: &ICustomDestinationList,
    entries: &[SmallVec<[PathBuf; 2]>],
    removed: &Vec<SmallVec<[PathBuf; 2]>>,
) -> anyhow::Result<()> {
    unsafe {
        let tasks: IObjectCollection =
            CoCreateInstance(&EnumerableObjectCollection, None, CLSCTX_INPROC_SERVER)?;

        for folder_path in entries.iter().filter(|path| !removed.contains(path)) {
            let argument = recent_folder_arguments(folder_path);

            let description = HSTRING::from(
                folder_path
                    .iter()
                    .map(|path| path.to_string_lossy())
                    .collect::<Vec<_>>()
                    .join("\n"),
            );
            // simulate folder icon
            // https://github.com/microsoft/vscode/blob/7a5dc239516a8953105da34f84bae152421a8886/src/vs/platform/workspaces/electron-main/workspacesHistoryMainService.ts#L380
            let icon = HSTRING::from("explorer.exe");

            let display = folder_path
                .iter()
                .map(|p| {
                    p.file_name()
                        .map(|name| name.to_string_lossy())
                        .unwrap_or_else(|| p.to_string_lossy())
                })
                .join(", ");

            tasks.AddObject(&create_shell_link(
                argument,
                description,
                Some(icon),
                &display,
            )?)?;
        }

        if tasks.GetCount().unwrap_or(0) > 0 {
            match list.AppendCategory(&HSTRING::from("Recent Folders"), &tasks) {
                // Windows refuses categories while the user has recently opened items turned off,
                // but still accepts the dock menu.
                Err(error) if error.code() == E_ACCESSDENIED => {
                    log::info!("Windows refused the recent folders in the jump list: {error}");
                }
                result => result?,
            }
        }
        Ok(())
    }
}

fn recent_folder_arguments(folder_path: &[PathBuf]) -> HSTRING {
    let arguments: Vec<OsString> = folder_path
        .iter()
        .map(|path| path.as_os_str().to_owned())
        .collect();
    HSTRING::from(encode_arguments(&arguments).as_os_str())
}

fn create_shell_link(
    argument: HSTRING,
    description: HSTRING,
    icon: Option<HSTRING>,
    display: &str,
) -> anyhow::Result<IShellLinkW> {
    unsafe {
        let link: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER)?;
        let exe_path = HSTRING::from(std::env::current_exe()?.as_os_str());
        link.SetPath(&exe_path)?;
        link.SetArguments(&argument)?;
        link.SetDescription(&description)?;
        if let Some(icon) = icon {
            link.SetIconLocation(&icon, 0)?;
        }
        let store: IPropertyStore = link.cast()?;
        let title = PROPVARIANT::from(display);
        store.SetValue(&PKEY_TITLE, &title)?;
        store.Commit()?;

        Ok(link)
    }
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use gpui::SharedString;
    use parking_lot::Mutex;
    use smallvec::{SmallVec, smallvec};
    use windows::Win32::System::{
        Com::COINIT_APARTMENTTHREADED,
        Registry::{HKEY, HKEY_CURRENT_USER, KEY_ALL_ACCESS, RegLoadAppKeyW, RegOverridePredefKey},
    };
    use windows::core::HSTRING;

    use super::{RecentFolders, publish, recent_folder_arguments, update_jump_list};
    use crate::util::ComApartment;

    #[test]
    fn folders_the_user_removed_reach_the_app_after_a_dock_menu_change() {
        let folder = |path: &str| -> SmallVec<[PathBuf; 2]> { smallvec![PathBuf::from(path)] };
        let (kept, removed) = (folder(r"C:\kept"), folder(r"C:\removed"));
        let recent_folders = Mutex::new(RecentFolders::default());

        // The app only changes its dock menu after the user removed a folder. Windows reports
        // the removal here and forgets it once this list is committed.
        let returned = publish(&recent_folders, false, |_| Ok(vec![removed.clone()]));
        assert!(returned.is_empty());

        recent_folders.lock().folders = vec![removed.clone(), kept.clone()];
        let returned = publish(&recent_folders, true, |folders| {
            assert_eq!(folders, std::slice::from_ref(&kept));
            Ok(Vec::new())
        });
        assert_eq!(returned, [removed]);

        publish(&recent_folders, false, |folders| {
            assert_eq!(folders, std::slice::from_ref(&kept));
            Ok(Vec::new())
        });
    }

    #[test]
    fn jump_list_without_dock_menu_is_committed() -> anyhow::Result<()> {
        let _com = ComApartment::new(COINIT_APARTMENTTHREADED)?;
        update_jump_list(&[], &[])?;
        Ok(())
    }

    #[test]
    #[allow(clippy::disallowed_methods)]
    fn jump_list_is_committed_while_recent_items_are_off() -> anyhow::Result<()> {
        const HIVE_ENV: &str = "GPUI_JUMP_LIST_HIVE";
        const COMPLETED: &str = "The jump list was committed";

        if let Some(hive) = std::env::var_os(HIVE_ENV) {
            // Give this process its own `HKEY_CURRENT_USER`, so the user's setting isn't touched.
            let mut key = HKEY::default();
            unsafe {
                RegLoadAppKeyW(&HSTRING::from(hive), &mut key, KEY_ALL_ACCESS.0, 0, None).ok()?;
                RegOverridePredefKey(HKEY_CURRENT_USER, Some(key)).ok()?;
            }
            windows_registry::CURRENT_USER
                .create(r"Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced")?
                .set_u32("Start_TrackDocs", 0)?;

            let _com = ComApartment::new(COINIT_APARTMENTTHREADED)?;
            update_jump_list(
                &[smallvec![PathBuf::from(r"C:\App Data")]],
                &[SharedString::from("New Window")],
            )?;
            println!("{COMPLETED}");
            return Ok(());
        }

        let directory = std::env::temp_dir().join(format!("gpui-jump-list-{}", std::process::id()));
        std::fs::create_dir_all(&directory)?;
        let output = gpui_util::new_std_command(std::env::current_exe()?)
            .args([
                "--exact",
                "destination_list::tests::jump_list_is_committed_while_recent_items_are_off",
                "--nocapture",
            ])
            .env(HIVE_ENV, directory.join("user.dat"))
            .output();
        std::fs::remove_dir_all(&directory)?;
        let output = output?;

        // libtest also exits successfully when the exact filter matches no tests.
        let stdout = String::from_utf8_lossy(&output.stdout);
        assert!(
            output.status.success() && stdout.contains(COMPLETED),
            "child test did not complete (status {:?})\nstdout:\n{stdout}\nstderr:\n{}",
            output.status,
            String::from_utf8_lossy(&output.stderr),
        );
        Ok(())
    }

    #[test]
    fn recent_folder_arguments_keep_a_drive_root_intact() {
        let arguments =
            recent_folder_arguments(&[PathBuf::from(r"D:\"), PathBuf::from(r"C:\App Data")]);
        assert_eq!(arguments, HSTRING::from(r#""D:\\" "C:\App Data""#));
    }
}
