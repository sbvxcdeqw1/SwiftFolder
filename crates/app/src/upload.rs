use crate::{
    app_windows::{self, Asked},
    explorer::Services,
    settings::SettingsStore,
    workspace::Workspace,
};
use arke_platform::windows::upload::{Dialog, Hook};
use gpui::{App, Entity, WindowHandle};
use std::{
    path::Path,
    time::{Duration, Instant},
};

pub(crate) struct Picker {
    pub(crate) dialog: Dialog,
    window: WindowHandle<Workspace>,
}
impl Picker {
    pub(crate) fn submit(&self, path: &Path, cx: &mut App) {
        if self.dialog.choose(path) {
            let h = self.window;
            cx.defer(move |cx| {
                let _ = h.update(cx, |_, window, _| window.remove_window());
            });
        } else {
            self.dialog.focus();
        }
    }
}

pub(crate) fn follow(store: &Entity<SettingsStore>, services: &Services, cx: &mut App) {
    let (tx, rx) = flume::bounded(8);
    let mut hook = None;
    let mut sync = move |store: &SettingsStore| {
        let s = &store.settings;
        if s.pick_uploads && s.keep_running {
            if hook.is_none() {
                hook = Hook::start(tx.clone());
            }
        } else {
            hook = None;
        }
    };
    sync(store.read(cx));
    cx.observe(store, move |store, cx| sync(store.read(cx)))
        .detach();
    let services = services.clone();
    let store = store.clone();
    cx.spawn(async move |cx| {
        let mut handled = Vec::<Dialog>::new();
        while let Ok(raw) = rx.recv_async().await {
            cx.background_executor()
                .timer(Duration::from_millis(120))
                .await;
            let Some(dialog) = cx
                .background_executor()
                .spawn(async move { Dialog::inspect(raw) })
                .await
            else {
                continue;
            };
            handled.retain(Dialog::valid);
            if handled.iter().any(|d| d.same(&dialog)) {
                continue;
            }
            cx.update(|cx| {
                let s = &store.read(cx).settings;
                if !s.pick_uploads || !s.keep_running || !dialog.valid() {
                    return;
                }
                let Some(folder) = dialog
                    .folder
                    .clone()
                    .or_else(|| std::env::var_os("USERPROFILE").map(Into::into))
                else {
                    return;
                };
                let Some(handle) = app_windows::open_explorer_window(
                    cx,
                    &services,
                    Some(Asked::folder(folder)),
                    None,
                    Instant::now(),
                    None,
                ) else {
                    return;
                };
                if handle
                    .update(cx, |ws, window, cx| {
                        ws.active_view().update(cx, |v, cx| {
                            v.upload = Some(Picker {
                                dialog: dialog.clone(),
                                window: handle,
                            });
                            cx.notify();
                        });
                        app_windows::bring_to_front(window, None);
                    })
                    .is_ok()
                {
                    handled.push(dialog);
                    cx.activate(true);
                }
            });
        }
    })
    .detach();
}
