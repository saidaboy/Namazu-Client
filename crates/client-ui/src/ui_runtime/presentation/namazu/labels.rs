//! Words the Namazu screens show: Japanese, or English while the font cannot draw it.

use super::config::{ArmorSlots, DurabilityDisplay, Element, Feature};

/// One language's words.
#[derive(Debug, PartialEq, Eq)]
pub struct Labels {
    pub on: &'static str,
    pub off: &'static str,
    pub edit_hud: &'static str,
    pub reset_all: &'static str,
    pub close: &'static str,
    pub direction: &'static str,
    pub directions: [&'static str; 2],
    pub durability: &'static str,
    durabilities: [&'static str; 4],
    pub slots: &'static str,
    slot_choices: [&'static str; 3],
    pub order: &'static str,
    pub orders: [&'static str; 2],
    pub warning: &'static str,
    pub factor: &'static str,
    pub mode: &'static str,
    pub modes: [&'static str; 2],
    pub key: &'static str,
    pub zoom_button: &'static str,
    pub editor_hint: &'static str,
    pub undo: &'static str,
    pub reset_layout: &'static str,
    pub save: &'static str,
    features: [&'static str; 7],
    descriptions: [[&'static str; 2]; 7],
    elements: [&'static str; 5],
}

pub static JAPANESE: Labels = Labels {
    on: "オン",
    off: "オフ",
    edit_hud: "位置と大きさを変える",
    reset_all: "すべて初期設定に戻す",
    close: "閉じる",
    direction: "向き",
    directions: ["横", "縦"],
    durability: "耐久値",
    durabilities: ["バー", "数字", "%", "なし"],
    slots: "表示する枠",
    slot_choices: ["装備中だけ", "装備時に全部", "いつも全部"],
    order: "並び順",
    orders: ["頭から足", "足から頭"],
    warning: "壊れそうな時の警告",
    factor: "倍率",
    mode: "使い方",
    modes: ["押している間", "押すたび切替"],
    key: "キー",
    zoom_button: "ズーム",
    editor_hint: "動かす: ドラッグ   大きさ: 右下の角",
    undo: "元に戻す",
    reset_layout: "初期位置",
    save: "保存",
    features: [
        "アーマーHUD",
        "シュルカープレビュー",
        "ズーム",
        "FPS",
        "Ping",
        "ネームタグ",
        "トーテムカウンター",
    ],
    descriptions: [
        ["装備中の防具と耐久値を", "表示します"],
        ["持ち物でシュルカーボックスを選ぶと", "中身を全部表示します"],
        ["景色を拡大します", ""],
        ["1秒間の描画回数を", "表示します"],
        ["サーバーとの通信の遅れを", "表示します"],
        ["三人称視点で自分のネームタグを", "表示します"],
        ["持っている不死のトーテムの数を", "表示します"],
    ],
    elements: ["アーマー", "FPS", "Ping", "トーテム", "ズームボタン"],
};

pub static ENGLISH: Labels = Labels {
    on: "On",
    off: "Off",
    edit_hud: "Move and resize",
    reset_all: "Reset everything",
    close: "Close",
    direction: "Direction",
    directions: ["Across", "Down"],
    durability: "Durability",
    durabilities: ["Bar", "Number", "%", "None"],
    slots: "Slots shown",
    slot_choices: ["Worn only", "All when worn", "Always all"],
    order: "Order",
    orders: ["Head first", "Feet first"],
    warning: "Low durability warning",
    factor: "Zoom",
    mode: "Use",
    modes: ["Hold", "Toggle"],
    key: "Key",
    zoom_button: "Zoom",
    editor_hint: "Drag to move, drag the corner to resize",
    undo: "Undo",
    reset_layout: "Defaults",
    save: "Save",
    features: [
        "Armor HUD",
        "Shulker preview",
        "Zoom",
        "FPS",
        "Ping",
        "Nametag",
        "Totem counter",
    ],
    descriptions: [
        ["Shows worn armor and", "its durability"],
        ["Point at a shulker box to", "see everything inside"],
        ["Magnifies the view", ""],
        ["Shows frames drawn", "each second"],
        ["Shows the delay to", "the server"],
        ["Shows your own nametag", "in third person"],
        ["Shows how many totems", "of undying you hold"],
    ],
    elements: ["Armor", "FPS", "Ping", "Totem", "Zoom button"],
};

impl Labels {
    /// Japanese when `draws` accepts every character it uses.
    pub fn for_font(draws: impl Fn(char) -> bool) -> &'static Self {
        if JAPANESE.words().flat_map(str::chars).all(draws) {
            &JAPANESE
        } else {
            &ENGLISH
        }
    }

    fn words(&self) -> impl Iterator<Item = &'static str> {
        [
            self.on,
            self.off,
            self.edit_hud,
            self.reset_all,
            self.close,
            self.direction,
            self.durability,
            self.slots,
            self.order,
            self.warning,
            self.factor,
            self.mode,
            self.key,
            self.zoom_button,
            self.editor_hint,
            self.undo,
            self.reset_layout,
            self.save,
        ]
        .into_iter()
        .chain(self.directions)
        .chain(self.durabilities)
        .chain(self.slot_choices)
        .chain(self.orders)
        .chain(self.modes)
        .chain(self.features)
        .chain(self.descriptions.into_iter().flatten())
        .chain(self.elements)
    }

    pub const fn feature(&self, feature: Feature) -> &'static str {
        self.features[feature as usize]
    }

    pub const fn description(&self, feature: Feature) -> [&'static str; 2] {
        self.descriptions[feature as usize]
    }

    pub const fn element(&self, element: Element) -> &'static str {
        self.elements[element as usize]
    }

    pub const fn durability_name(&self, display: DurabilityDisplay) -> &'static str {
        self.durabilities[display as usize]
    }

    pub const fn slots_name(&self, slots: ArmorSlots) -> &'static str {
        self.slot_choices[slots as usize]
    }

    pub const fn switch(&self, on: bool) -> &'static str {
        if on { self.on } else { self.off }
    }
}
