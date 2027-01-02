//! Keys, mouse buttons and controller buttons a player may bind, with their saved and shown names.

use serde::{Deserialize, Serialize};

/// First code of a key this client knows by name but USB keyboards have no usage for.
pub const NAMED_KEYS: u32 = 0x1000;
/// First code of a key only the operating system can name.
pub const NATIVE_KEYS: u32 = 0x1_0000;
/// First code of the remaining rare keys, hashed from their names.
pub const RARE_KEYS: u32 = 0x8000_0000;
/// First controller code past the named buttons.
pub const OTHER_PAD_BUTTONS: u16 = 0x20;

/// Shown names of [`NAMED_KEYS`], in code order.
pub const NAMED_KEY_LABELS: [&str; 30] = [
    "メディア再生/停止",
    "メディア停止",
    "次の曲",
    "前の曲",
    "メディア選択",
    "ブラウザ戻る",
    "ブラウザ進む",
    "ブラウザ更新",
    "ブラウザ中止",
    "ブラウザ検索",
    "ブラウザお気に入り",
    "ブラウザホーム",
    "メール",
    "電卓",
    "マイコンピューター",
    "電源",
    "スリープ",
    "復帰",
    "Fn",
    "Fn Lock",
    "取り出し",
    "ヘルプ",
    "コピー",
    "切り取り",
    "貼り付け",
    "元に戻す",
    "やり直し",
    "検索",
    "開く",
    "選択",
];

/// A bound key or mouse button.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(from = "String", into = "String")]
pub enum KeyBind {
    /// A USB keyboard usage, or a code from [`NAMED_KEYS`] or [`NATIVE_KEYS`] on.
    Key(u32),
    /// 1 is left, 2 right, 3 the wheel, and the side buttons follow.
    Mouse(u16),
}

impl KeyBind {
    pub const C: Self = Self::Key(0x06);

    /// The name shown in the settings.
    pub fn label(self) -> String {
        let code = match self {
            Self::Mouse(1) => return "左クリック".into(),
            Self::Mouse(2) => return "右クリック".into(),
            Self::Mouse(3) => return "ホイールクリック".into(),
            Self::Mouse(button) => return format!("マウス{button}"),
            Self::Key(code) => code,
        };
        let name = match code {
            0x04..=0x1d => return char::from(b'A' + (code - 0x04) as u8).to_string(),
            0x1e..=0x26 => return (code - 0x1d).to_string(),
            0x3a..=0x45 => return format!("F{}", code - 0x39),
            0x59..=0x61 => return format!("テンキー{}", code - 0x58),
            0x68..=0x73 => return format!("F{}", code - 0x5b),
            0x27 => "0",
            0x28 => "Enter",
            0x29 => "Esc",
            0x2a => "BackSpace",
            0x2b => "Tab",
            0x2c => "スペース",
            0x2d => "-",
            // The Japanese layout's name first, then the US one.
            0x2e => "^ / =",
            0x2f => "@ / [",
            0x30 => "[ / ]",
            0x31 | 0x32 => "] / \\",
            0x33 => ";",
            0x34 => ": / '",
            0x35 => "半角/全角",
            0x36 => ",",
            0x37 => ".",
            0x38 => "/",
            0x39 => "CapsLock",
            0x46 => "PrintScreen",
            0x47 => "ScrollLock",
            0x48 => "Pause",
            0x49 => "Insert",
            0x4a => "Home",
            0x4b => "PageUp",
            0x4c => "Delete",
            0x4d => "End",
            0x4e => "PageDown",
            0x4f => "→",
            0x50 => "←",
            0x51 => "↓",
            0x52 => "↑",
            0x53 => "NumLock",
            0x54 => "テンキー/",
            0x55 => "テンキー*",
            0x56 => "テンキー-",
            0x57 => "テンキー+",
            0x58 => "テンキーEnter",
            0x62 => "テンキー0",
            0x63 => "テンキー.",
            0x64 => "\\(左下)",
            0x65 => "メニューキー",
            0x67 => "テンキー=",
            0x7f => "消音",
            0x80 => "音量+",
            0x81 => "音量-",
            0x85 => "テンキー,",
            0x87 => "\\(ろ)",
            0x88 => "カタカナ/ひらがな",
            0x89 => "￥",
            0x8a => "変換",
            0x8b => "無変換",
            0x90 => "かな",
            0x91 => "英数",
            0x92 => "カタカナ",
            0x93 => "ひらがな",
            0x94 => "全角/半角",
            0xe0 => "左Ctrl",
            0xe1 => "左Shift",
            0xe2 => "左Alt",
            0xe3 => "左Windows",
            0xe4 => "右Ctrl",
            0xe5 => "右Shift",
            0xe6 => "右Alt",
            0xe7 => "右Windows",
            _ => {
                let named = code
                    .checked_sub(NAMED_KEYS)
                    .and_then(|index| NAMED_KEY_LABELS.get(index as usize));
                return named.map_or_else(|| format!("キー{code:X}"), |name| (*name).into());
            }
        };
        name.into()
    }
}

impl From<KeyBind> for String {
    fn from(bind: KeyBind) -> Self {
        match bind {
            KeyBind::Key(code) => format!("key_{code:x}"),
            KeyBind::Mouse(button) => format!("mouse_{button}"),
        }
    }
}

impl From<String> for KeyBind {
    /// Reads a saved name; an unreadable one is the default key, so the rest of the file survives.
    fn from(name: String) -> Self {
        // Version 0.4.6 saved one of six letters.
        if let [letter @ b'a'..=b'z'] = name.as_bytes() {
            return Self::Key(u32::from(letter - b'a') + 0x04);
        }
        let key = name
            .strip_prefix("key_")
            .and_then(|code| u32::from_str_radix(code, 16).ok())
            .map(Self::Key);
        let mouse = || {
            let button = name.strip_prefix("mouse_")?.parse().ok()?;
            Some(Self::Mouse(button))
        };
        key.or_else(mouse).unwrap_or(Self::C)
    }
}

/// A bound controller button, by the code the client's controller layer uses.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct PadBind(pub u16);

impl PadBind {
    pub fn label(self) -> String {
        match self.0 {
            0 => "A / ×",
            1 => "B / ○",
            2 => "Y / △",
            3 => "X / □",
            4 => "LB / L1",
            5 => "RB / R1",
            6 => "ビュー / SELECT",
            7 => "メニュー / START",
            8 => "左スティック押し",
            9 => "右スティック押し",
            11 => "十字キー上",
            12 => "十字キー下",
            13 => "十字キー左",
            14 => "十字キー右",
            15 => "LT / L2",
            16 => "RT / R2",
            17 => "ホームボタン",
            18 => "Cボタン",
            19 => "Zボタン",
            code => return format!("ボタン{code}"),
        }
        .into()
    }
}

/// Which bind the settings panel is waiting for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BindSlot {
    Key,
    Pad,
}
