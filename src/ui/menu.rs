//! Menu bar NSStatusItem with breed-matched cat icon and quick actions menu.
use super::*;
use crate::render;

pub const TAG_TOGGLE_SHOW: isize = 1001;
pub const TAG_OPEN_SETTINGS: isize = 1002;
pub const TAG_TOGGLE_PAUSE: isize = 1003;
pub const TAG_TOGGLE_PRIVACY: isize = 1004;
pub const TAG_TOGGLE_SHOW_DESK: isize = 1010;
pub const TAG_TOGGLE_CLICK_THROUGH: isize = 1005;
pub const TAG_RECENTER: isize = 1006;
pub const TAG_COPY_DIAG: isize = 1007;
pub const TAG_QUIT: isize = 1008;
pub const TAG_OPEN_PERMISSIONS: isize = 1009;
pub const TAG_INSTALL_UPDATE: isize = 1011;
pub const TAG_BREED_BASE: isize = 2000;

pub struct TrayMenu {
    pub status_item: Retained<NSStatusItem>,
}

impl TrayMenu {
    pub unsafe fn new(mtm: MainThreadMarker, delegate: &AppDelegate) -> Self {
        let bar = NSStatusBar::systemStatusBar();
        let status_item = bar.statusItemWithLength(NSSquareStatusItemLength);
        let tray = Self { status_item };
        tray.rebuild(
            mtm,
            delegate,
            &Settings::default(),
            &Catalog::load(&app_support_dir()),
            false,
            None,
        );
        tray
    }

    pub unsafe fn rebuild(
        &self,
        mtm: MainThreadMarker,
        delegate: &AppDelegate,
        settings: &Settings,
        catalog: &Catalog,
        listener_connected: bool,
        update_available: Option<&crate::updater::ReleaseInfo>,
    ) {
        let cat = catalog.cat_by_id(&settings.breed);
        if let Some(button) = self.status_item.button(mtm) {
            let icon = render::build_tray_icon(cat, catalog);
            button.setImage(Some(&icon));
            button.setToolTip(Some(&NSString::from_str(if listener_connected {
                "OpenClack"
            } else if settings.use_english() {
                "OpenClack — Input Monitoring permission needed"
            } else {
                "OpenClack — 需要开启「输入监控」权限"
            })));
        }

        let menu = build_app_menu(
            mtm,
            delegate,
            settings,
            catalog,
            listener_connected,
            update_available,
        );
        self.status_item.setMenu(Some(&menu));
    }
}

/// Shared native macOS menu used by both the menu bar status item and right-clicking the desktop pet.
pub unsafe fn build_app_menu(
    mtm: MainThreadMarker,
    delegate: &AppDelegate,
    settings: &Settings,
    catalog: &Catalog,
    listener_connected: bool,
    update_available: Option<&crate::updater::ReleaseInfo>,
) -> Retained<NSMenu> {
    let en = settings.use_english();
    let menu = NSMenu::initWithTitle(NSMenu::alloc(mtm), ns_string!("OpenClack"));
    menu.setAutoenablesItems(false);

    if let Some(rel) = update_available {
        let title = if en {
            format!("✨ Update to v{} (Restart)", rel.version)
        } else {
            format!("✨ 发现新版本 v{} · 一键更新重启", rel.version)
        };
        add_item(mtm, &menu, delegate, &title, TAG_INSTALL_UPDATE, false);
        menu.addItem(&NSMenuItem::separatorItem(mtm));
    }

    if !listener_connected {
        add_item(
            mtm,
            &menu,
            delegate,
            if en {
                "⚠️ Grant Input Monitoring Permission…"
            } else {
                "⚠️ 未授权「输入监控」，点此开启…"
            },
            TAG_OPEN_PERMISSIONS,
            false,
        );
        menu.addItem(&NSMenuItem::separatorItem(mtm));
    }

    add_item(
        mtm,
        &menu,
        delegate,
        if en {
            if settings.show_pet {
                "Hide Pet"
            } else {
                "Show Pet"
            }
        } else {
            "显示 / 隐藏桌宠"
        },
        TAG_TOGGLE_SHOW,
        false,
    );
    add_item(
        mtm,
        &menu,
        delegate,
        if en { "Settings…" } else { "设置..." },
        TAG_OPEN_SETTINGS,
        false,
    );

    // Quick companion switch submenu
    let breed_root = NSMenuItem::initWithTitle_action_keyEquivalent(
        NSMenuItem::alloc(mtm),
        &NSString::from_str(if en {
            "Switch Companion"
        } else {
            "切换桌面伙伴"
        }),
        None,
        ns_string!(""),
    );
    let sub = NSMenu::initWithTitle(NSMenu::alloc(mtm), ns_string!("Cats"));
    for (idx, item_cat) in catalog.cats.iter().enumerate() {
        add_item(
            mtm,
            &sub,
            delegate,
            item_cat.display_name(en),
            TAG_BREED_BASE + idx as isize,
            item_cat.id == settings.breed,
        );
    }
    breed_root.setSubmenu(Some(&sub));
    menu.addItem(&breed_root);

    add_item(
        mtm,
        &menu,
        delegate,
        if en {
            "Toggle Pause / Resume"
        } else {
            "切换暂停 / 恢复"
        },
        TAG_TOGGLE_PAUSE,
        settings.paused,
    );
    add_item(
        mtm,
        &menu,
        delegate,
        if en {
            "Pure Pet Mode (Hide Keyboard & Mouse)"
        } else {
            "纯桌宠模式（隐藏键鼠）"
        },
        TAG_TOGGLE_SHOW_DESK,
        !settings.show_desk,
    );
    add_item(
        mtm,
        &menu,
        delegate,
        if en {
            "Toggle Privacy Mode"
        } else {
            "切换隐私模式"
        },
        TAG_TOGGLE_PRIVACY,
        settings.privacy_mode,
    );
    add_item(
        mtm,
        &menu,
        delegate,
        if en {
            "Toggle Click-Through"
        } else {
            "切换完全穿透"
        },
        TAG_TOGGLE_CLICK_THROUGH,
        settings.click_through,
    );
    add_item(
        mtm,
        &menu,
        delegate,
        if en {
            "Reset Pet Position"
        } else {
            "重置桌宠位置"
        },
        TAG_RECENTER,
        false,
    );
    add_item(
        mtm,
        &menu,
        delegate,
        if en {
            "Copy Diagnostics"
        } else {
            "复制诊断信息"
        },
        TAG_COPY_DIAG,
        false,
    );

    menu.addItem(&NSMenuItem::separatorItem(mtm));

    add_item(
        mtm,
        &menu,
        delegate,
        if en {
            "Quit OpenClack"
        } else {
            "退出 OpenClack"
        },
        TAG_QUIT,
        false,
    );

    menu
}

unsafe fn add_item(
    mtm: MainThreadMarker,
    menu: &NSMenu,
    delegate: &AppDelegate,
    title: &str,
    tag: isize,
    checked: bool,
) {
    let item = NSMenuItem::initWithTitle_action_keyEquivalent(
        NSMenuItem::alloc(mtm),
        &NSString::from_str(title),
        Some(sel!(menuAction:)),
        ns_string!(""),
    );
    item.setTarget(Some(delegate));
    item.setTag(tag);
    item.setState(if checked {
        NSControlStateValueOn
    } else {
        NSControlStateValueOff
    });
    menu.addItem(&item);
}
