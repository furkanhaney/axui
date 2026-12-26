//! The words the KIT itself paints, in every language the fleet ships.
//!
//! The runner draws a title bar on every app — mark, name, version, File / View / Help —
//! and `menu::text_editing` draws the clipboard rows on every text surface. Those strings
//! are the kit's, not any app's, so an app that ships in Turkish would otherwise wear an
//! English menu bar above its translated body. Twenty words here dress sixteen apps.
//!
//! This is not a localization engine and does not want to be one. An engine belongs here
//! too — i18n is a fleet concern, not one application's — but an engine is a catalog
//! format, interpolation, plural categories and a completeness gate, and the kit takes
//! those only when a second consumer has said what it needs from them. What the kit can
//! own today is the copy it is already responsible for painting, which needs no
//! interpolation at all: a fixed table, no allocation, erased into the binary.
//!
//! The same division as [`crate::text::numerals`]: the kit owns the RULE (which language is in
//! force, and what the kit's own words are in it), the host owns its DATA (its own
//! strings, its own picker, its own persistence). Studio sets both from `atlas_l10n`;
//! anyone else takes the default, which reads the system locale and is usually right.
//!
//! Where Atlas already had a human-reviewed word for one of these — Dosya, Görünüm,
//! Yardım, Kes, Kopyala, Yapıştır, Geri al, Kapat — that word is the one used here, so
//! the fleet and its largest application never disagree about what a menu says.

#[cfg(not(test))]
use std::sync::atomic::{AtomicU8, Ordering};

/// A language the kit's own copy exists in. Deliberately the fleet's set rather than a
/// locale database: this is the list somebody has actually written words for, and it grows
/// by someone adding a column to the table below, not by negotiation against a tag.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Lang {
    /// The source language, and the fallback: every column below is a translation OF this.
    #[default]
    En,
    Tr,
    Es,
    Fr,
    /// Simplified Chinese only. Traditional is a different set of words, not a variant of
    /// this one, and claiming it here would paint Simplified at a Traditional reader.
    ZhHans,
}

impl Lang {
    /// The one of five things in this language: an app's table of words, its
    /// lessons. A new language changes this signature, so every app that lacks
    /// it stops compiling.
    ///
    /// ```
    /// use axui::text::strings::{Lang, lang};
    ///
    /// assert_eq!(Lang::Tr.pick("Deal", "Dağıt", "Repartir", "Distribuer", "发牌"), "Dağıt");
    /// // An app's `words()` is usually `lang().pick(&EN, &TR, &ES, &FR, &ZH)`.
    /// # let _ = lang();
    /// ```
    #[must_use]
    pub fn pick<T>(self, en: T, tr: T, es: T, fr: T, zh_hans: T) -> T {
        match self {
            Self::En => en,
            Self::Tr => tr,
            Self::Es => es,
            Self::Fr => fr,
            Self::ZhHans => zh_hans,
        }
    }

    pub const ALL: [Self; 5] = [Self::En, Self::Tr, Self::Es, Self::Fr, Self::ZhHans];

    /// The BCP-47 tag, as a settings file should persist it.
    #[must_use]
    pub const fn tag(self) -> &'static str {
        match self {
            Self::En => "en-US",
            Self::Tr => "tr",
            Self::Es => "es",
            Self::Fr => "fr",
            Self::ZhHans => "zh-Hans",
        }
    }

    /// The name of the language IN that language — the only form that helps a reader who
    /// cannot read the current one find their own row in a picker.
    #[must_use]
    pub const fn endonym(self) -> &'static str {
        match self {
            Self::En => "English",
            Self::Tr => "Türkçe",
            Self::Es => "Español",
            Self::Fr => "Français",
            Self::ZhHans => "简体中文",
        }
    }

    const fn column(self) -> usize {
        match self {
            Self::En => 0,
            Self::Tr => 1,
            Self::Es => 2,
            Self::Fr => 3,
            Self::ZhHans => 4,
        }
    }

    const fn from_column(column: u8) -> Self {
        match column {
            1 => Self::Tr,
            2 => Self::Es,
            3 => Self::Fr,
            4 => Self::ZhHans,
            _ => Self::En,
        }
    }

    /// A locale tag as an environment or a settings file writes it: `tr`, `tr_TR.UTF-8`,
    /// `es-419`, `zh-CN`. Region and encoding are dropped; an unknown language is `None`
    /// rather than English, so a caller can tell "asked for something we do not have" from
    /// "asked for English".
    ///
    /// `zh` alone is refused for the reason [`Lang::ZhHans`] gives: the script is the whole
    /// question, and a bare `zh` has not answered it.
    #[must_use]
    pub fn parse(tag: &str) -> Option<Self> {
        let cut = tag
            .find(['.', '@'])
            .map_or(tag, |at| &tag[..at])
            .replace('_', "-")
            .to_ascii_lowercase();
        let mut parts = cut.split('-');
        let language = parts.next()?;
        let rest: Vec<&str> = parts.collect();
        match language {
            "en" => Some(Self::En),
            "tr" => Some(Self::Tr),
            "es" => Some(Self::Es),
            "fr" => Some(Self::Fr),
            "zh" => {
                // Script wins when it is stated; otherwise the region says which script the
                // writer meant. CN/SG/MY write Simplified, TW/HK/MO write Traditional.
                if rest.contains(&"hans") {
                    Some(Self::ZhHans)
                } else if rest.contains(&"hant") {
                    None
                } else if rest.iter().any(|part| matches!(*part, "cn" | "sg" | "my")) {
                    Some(Self::ZhHans)
                } else {
                    None
                }
            }
            _ => None,
        }
    }

    /// What the operating system says the user reads, in the order POSIX gives it. English
    /// when nothing is set or nothing is recognised — a default, never a guess presented as
    /// a choice.
    #[must_use]
    pub fn from_environment() -> Self {
        ["LC_ALL", "LC_MESSAGES", "LANG"]
            .iter()
            .find_map(|name| std::env::var(name).ok())
            .and_then(|value| Self::parse(&value))
            .unwrap_or(Self::En)
    }
}

// One process paints one language. Thread-local under `cfg(test)` so parallel tests cannot
// re-language one another — the same shape, and for the same reason, as `numerals`.
#[cfg(not(test))]
static CURRENT: AtomicU8 = AtomicU8::new(0);
#[cfg(test)]
thread_local! {
    static CURRENT: std::cell::Cell<u8> = const { std::cell::Cell::new(0) };
}

/// Set the language the kit's own copy paints in. Call it once at startup — `app::run`
/// already does, from the environment — and again only when a user picks another.
pub fn set_lang(lang: Lang) {
    #[allow(clippy::cast_possible_truncation, reason = "five variants")]
    let column = lang.column() as u8;
    #[cfg(not(test))]
    CURRENT.store(column, Ordering::Relaxed);
    #[cfg(test)]
    CURRENT.with(|current| current.set(column));
}

/// The language the kit is painting in.
#[must_use]
pub fn lang() -> Lang {
    #[cfg(not(test))]
    {
        Lang::from_column(CURRENT.load(Ordering::Relaxed))
    }
    #[cfg(test)]
    {
        Lang::from_column(CURRENT.with(std::cell::Cell::get))
    }
}

/// One word the kit paints. Every variant is a string the kit itself puts on screen with no
/// application involved — a menu the runner draws, a row `text_editing` builds, a window
/// control's accessible name. An app's own copy never comes through here.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Word {
    // The forced menu bar.
    File,
    Quit,
    View,
    ZoomIn,
    ZoomOut,
    ActualSize,
    Help,
    About,
    // The About sheet's two rows.
    Version,
    Id,
    // `menu::text_editing`, in its Windows-3.1 order.
    Undo,
    Cut,
    Copy,
    Paste,
    Delete,
    SelectAll,
    /// The compact menu chip's name — the one chip three menus collapse into at phone
    /// width. Painted as an icon, announced as a word.
    More,
    /// The shell band's WELL — never painted (the well is empty on purpose, owner's bet),
    /// always announced. A field a person must type into is the least excusable control to
    /// leave anonymous, and this one is the kit's own, so the name is the kit's too.
    Search,
    /// The accessible name of the cross that empties a search.
    ClearSearch,
    // The window controls' accessible names — never painted, always announced.
    Minimize,
    Maximize,
    Restore,
    Close,
    Opening,
    Passphrase,
    Unlock,
    WrongPassphrase,
    VaultLocked,
    KeptUnsaved,
    NoVault,
    VaultUnreachable,
    PlainInTrash,
    PlainLeft,
    NotSaved,
    OnlyReadInUse,
    OnlyReadNewer,
    OnlyReadDamaged,
    WorkUnsaved,
    TryAgain,
    CloseUnsaved,
    KeepOpen,
    // The file dialog, where the system has none.
    OpenFile,
    ChooseFolder,
    SaveAs,
    Open,
    Save,
    Replace,
    Cancel,
    UseFolder,
    FileName,
    ParentFolder,
    NothingHere,
    ChooseFirst,
    NameFirst,
    NameTaken,
    /// Under the name of an app that failed.
    AppStopped,
    /// What an app says where the system it runs on has no way to do something.
    NotOnThisSystem,
}

impl Word {
    pub const ALL: [Self; 57] = [
        Self::File,
        Self::Quit,
        Self::View,
        Self::ZoomIn,
        Self::ZoomOut,
        Self::ActualSize,
        Self::Help,
        Self::About,
        Self::Version,
        Self::Id,
        Self::Undo,
        Self::Cut,
        Self::Copy,
        Self::Paste,
        Self::Delete,
        Self::SelectAll,
        Self::More,
        Self::Search,
        Self::ClearSearch,
        Self::Minimize,
        Self::Maximize,
        Self::Restore,
        Self::Close,
        Self::Opening,
        Self::Passphrase,
        Self::Unlock,
        Self::WrongPassphrase,
        Self::VaultLocked,
        Self::KeptUnsaved,
        Self::NoVault,
        Self::VaultUnreachable,
        Self::PlainInTrash,
        Self::PlainLeft,
        Self::NotSaved,
        Self::OnlyReadInUse,
        Self::OnlyReadNewer,
        Self::OnlyReadDamaged,
        Self::WorkUnsaved,
        Self::TryAgain,
        Self::CloseUnsaved,
        Self::KeepOpen,
        Self::OpenFile,
        Self::ChooseFolder,
        Self::SaveAs,
        Self::Open,
        Self::Save,
        Self::Replace,
        Self::Cancel,
        Self::UseFolder,
        Self::FileName,
        Self::ParentFolder,
        Self::NothingHere,
        Self::ChooseFirst,
        Self::NameFirst,
        Self::NameTaken,
        Self::AppStopped,
        Self::NotOnThisSystem,
    ];

    /// `[en, tr, es, fr, zh-Hans]`, in [`Lang::ALL`] order.
    ///
    /// Menu rows are IMPERATIVES in every column — the row is a thing you are telling the
    /// machine to do, not a description of a state. Turkish and Chinese make that explicit
    /// (Kes, not Kesme; 剪切, not 剪切的), and French keeps the infinitive its own menus use.
    const fn table(self) -> [&'static str; 5] {
        match self {
            Self::File => ["File", "Dosya", "Archivo", "Fichier", "文件"],
            Self::Quit => ["Quit", "Çık", "Salir", "Quitter", "退出"],
            Self::View => ["View", "Görünüm", "Ver", "Affichage", "视图"],
            Self::ZoomIn => ["Zoom in", "Yakınlaştır", "Acercar", "Zoom avant", "放大"],
            Self::ZoomOut => ["Zoom out", "Uzaklaştır", "Alejar", "Zoom arrière", "缩小"],
            Self::ActualSize => [
                "Actual size",
                "Gerçek boyut",
                "Tamaño real",
                "Taille réelle",
                "实际大小",
            ],
            Self::Help => ["Help", "Yardım", "Ayuda", "Aide", "帮助"],
            Self::About => ["About", "Hakkında", "Acerca de", "À propos", "关于"],
            Self::Version => ["Version", "Sürüm", "Versión", "Version", "版本"],
            Self::Id => ["Id", "Kimlik", "Id", "Id", "标识"],
            Self::Undo => ["Undo", "Geri al", "Deshacer", "Annuler", "撤销"],
            Self::Cut => ["Cut", "Kes", "Cortar", "Couper", "剪切"],
            Self::Copy => ["Copy", "Kopyala", "Copiar", "Copier", "复制"],
            Self::Paste => ["Paste", "Yapıştır", "Pegar", "Coller", "粘贴"],
            Self::Delete => ["Delete", "Sil", "Eliminar", "Supprimer", "删除"],
            Self::SelectAll => [
                "Select all",
                "Tümünü seç",
                "Seleccionar todo",
                "Tout sélectionner",
                "全选",
            ],
            Self::More => ["More", "Daha fazla", "Más", "Plus", "更多"],
            Self::Search => ["Search", "Ara", "Buscar", "Rechercher", "搜索"],
            Self::ClearSearch => [
                "Clear search",
                "Aramayı temizle",
                "Borrar la búsqueda",
                "Effacer la recherche",
                "清除搜索",
            ],
            Self::Minimize => ["Minimize", "Küçült", "Minimizar", "Réduire", "最小化"],
            Self::Maximize => ["Maximize", "Büyüt", "Maximizar", "Agrandir", "最大化"],
            Self::Restore => ["Restore", "Geri yükle", "Restaurar", "Restaurer", "还原"],
            Self::Close => ["Close", "Kapat", "Cerrar", "Fermer", "关闭"],
            Self::Opening => ["Opening…", "Açılıyor…", "Abriendo…", "Ouverture…", "正在打开…"],
            Self::Passphrase => ["Passphrase", "Parola", "Frase de contraseña", "Phrase secrète", "口令"],
            Self::Unlock => ["Unlock", "Kilidi aç", "Desbloquear", "Déverrouiller", "解锁"],
            Self::WrongPassphrase => ["That passphrase is not right.", "Bu parola doğru değil.", "Esa frase de contraseña no es correcta.", "Cette phrase secrète n’est pas la bonne.", "口令不正确。"],
            Self::VaultLocked => ["This is private. Unlock it with your vault’s passphrase.", "Bu özeldir. Kasanızın parolasıyla açın.", "Esto es privado. Desbloquéalo con la frase de contraseña de tu bóveda.", "Ceci est privé. Déverrouillez-le avec la phrase secrète de votre coffre.", "此内容为私密。请用保险库的口令解锁。"],
            Self::KeptUnsaved => ["Work that was not saved yet is still here. Unlock to go on.", "Henüz kaydedilmemiş çalışmanız burada. Devam etmek için kilidi açın.", "Aún hay trabajo sin guardar aquí. Desbloquea para continuar.", "Un travail non enregistré est encore ici. Déverrouillez pour continuer.", "尚未保存的内容仍在这里。解锁后可继续。"],
            Self::NoVault => ["This is private, and there is no vault to keep it in yet. Open Vault to make one, then come back.", "Bu özeldir ve onu saklayacak bir kasa henüz yok. Vault’u açıp bir kasa kurun, sonra geri gelin.", "Esto es privado y aún no hay una bóveda donde guardarlo. Abre Vault para crear una y vuelve.", "Ceci est privé et il n’y a pas encore de coffre pour le garder. Ouvrez Vault pour en créer un, puis revenez.", "此内容为私密，但还没有可存放的保险库。请打开 Vault 创建一个，然后回来。"],
            Self::VaultUnreachable => ["The vault does not answer. This page keeps trying.", "Kasa yanıt vermiyor. Bu sayfa denemeye devam ediyor.", "La bóveda no responde. Esta página sigue intentándolo.", "Le coffre ne répond pas. Cette page continue d’essayer.", "保险库没有响应。此页面会继续尝试。"],
            Self::PlainInTrash => ["This is sealed in your vault now. Its old file, which anyone could read, is in the Trash:", "Bu artık kasanızda mühürlü. Herkesin okuyabildiği eski dosyası Çöp’te:", "Esto ya está sellado en tu bóveda. Su archivo anterior, que cualquiera podía leer, está en la papelera:", "Ceci est désormais scellé dans votre coffre. Son ancien fichier, lisible par tous, est dans la corbeille :", "此内容现已封存在你的保险库中。任何人都能读取的旧文件已移到回收站："],
            Self::PlainLeft => ["A file of this from before it was private is still here, and anyone can read it:", "Bunun özel olmadan önceki bir dosyası hâlâ burada ve herkes okuyabilir:", "Aún queda aquí un archivo de antes de que esto fuera privado, y cualquiera puede leerlo:", "Un fichier d’avant que ceci soit privé est encore ici, et tout le monde peut le lire :", "此内容设为私密之前的一个文件仍在这里，任何人都能读取："],
            Self::NotSaved => ["Not saved yet, and tried again by itself:", "Henüz kaydedilmedi, kendiliğinden yeniden deneniyor:", "Aún no se ha guardado; se vuelve a intentar solo:", "Pas encore enregistré, un nouvel essai se fait tout seul :", "尚未保存，正在自动重试："],
            Self::OnlyReadInUse => ["This is open in another window, so changes here are not saved.", "Bu başka bir pencerede açık, bu yüzden buradaki değişiklikler kaydedilmez.", "Esto está abierto en otra ventana, así que los cambios de aquí no se guardan.", "Ceci est ouvert dans une autre fenêtre : les changements faits ici ne sont pas enregistrés.", "此内容已在另一个窗口中打开，因此这里的更改不会保存。"],
            Self::OnlyReadNewer => ["A newer version wrote what is kept here. It was left as it is, and changes are not saved.", "Buradaki kaydı daha yeni bir sürüm yazdı. Olduğu gibi bırakıldı ve değişiklikler kaydedilmez.", "Una versión más nueva escribió lo guardado aquí. Se dejó como está y los cambios no se guardan.", "Une version plus récente a écrit ce qui est gardé ici. C’est resté tel quel et les changements ne sont pas enregistrés.", "此处保存的内容由较新的版本写入，已保持原样，更改不会保存。"],
            Self::OnlyReadDamaged => ["What is kept here cannot be read. It was left as it is, and changes are not saved:", "Buradaki kayıt okunamıyor. Olduğu gibi bırakıldı ve değişiklikler kaydedilmez:", "No se puede leer lo guardado aquí. Se dejó como está y los cambios no se guardan:", "Ce qui est gardé ici est illisible. C’est resté tel quel et les changements ne sont pas enregistrés :", "无法读取此处保存的内容。已保持原样，更改不会保存："],
            Self::WorkUnsaved => ["Your last changes are not saved.", "Son değişiklikleriniz kaydedilmedi.", "Tus últimos cambios no se han guardado.", "Vos derniers changements ne sont pas enregistrés.", "你最近的更改尚未保存。"],
            Self::TryAgain => ["Try again", "Yeniden dene", "Reintentar", "Réessayer", "重试"],
            Self::CloseUnsaved => ["Close without saving", "Kaydetmeden kapat", "Cerrar sin guardar", "Fermer sans enregistrer", "不保存并关闭"],
            Self::KeepOpen => ["Keep open", "Açık tut", "Mantener abierto", "Garder ouvert", "保持打开"],
            Self::OpenFile => ["Open a file", "Dosya aç", "Abrir un archivo", "Ouvrir un fichier", "打开文件"],
            Self::ChooseFolder => ["Choose a folder", "Klasör seç", "Elegir una carpeta", "Choisir un dossier", "选择文件夹"],
            Self::SaveAs => ["Save as", "Farklı kaydet", "Guardar como", "Enregistrer sous", "另存为"],
            Self::Open => ["Open", "Aç", "Abrir", "Ouvrir", "打开"],
            Self::Save => ["Save", "Kaydet", "Guardar", "Enregistrer", "保存"],
            Self::Replace => ["Replace", "Değiştir", "Reemplazar", "Remplacer", "替换"],
            Self::Cancel => ["Cancel", "Vazgeç", "Cancelar", "Annuler", "取消"],
            Self::UseFolder => ["Use this folder", "Bu klasörü kullan", "Usar esta carpeta", "Utiliser ce dossier", "使用此文件夹"],
            Self::FileName => ["File name", "Dosya adı", "Nombre del archivo", "Nom du fichier", "文件名"],
            Self::ParentFolder => ["Parent folder", "Üst klasör", "Carpeta superior", "Dossier parent", "上级文件夹"],
            Self::NothingHere => ["Nothing to show here", "Burada gösterilecek bir şey yok", "No hay nada que mostrar aquí", "Rien à afficher ici", "此处没有可显示的内容"],
            Self::ChooseFirst => ["Choose a file first", "Önce bir dosya seçin", "Elige primero un archivo", "Choisissez d’abord un fichier", "请先选择文件"],
            Self::NameFirst => ["Type a name for the file, without slashes", "Dosya için eğik çizgi içermeyen bir ad yazın", "Escribe un nombre para el archivo, sin barras", "Saisissez un nom de fichier, sans barre oblique", "请输入文件名，不含斜杠"],
            Self::NameTaken => ["A file has this name already. Replace it?", "Bu adda bir dosya zaten var. Değiştirilsin mi?", "Ya hay un archivo con este nombre. ¿Reemplazarlo?", "Un fichier porte déjà ce nom. Le remplacer ?", "已有同名文件。要替换吗？"],
            Self::AppStopped => ["This app stopped because of an error. What it had not saved is lost.", "Bu uygulama bir hata yüzünden durdu. Kaydedilmemiş olanlar kayboldu.", "Esta aplicación se detuvo por un error. Lo que no se guardó se perdió.", "Cette application s’est arrêtée à cause d’une erreur. Ce qui n’était pas enregistré est perdu.", "此应用因错误而停止。未保存的内容已丢失。"],
            Self::NotOnThisSystem => ["This system cannot do that yet", "Bu sistem bunu henüz yapamıyor", "Este sistema aún no puede hacerlo", "Ce système ne peut pas encore le faire", "此系统尚不支持此操作"],
        }
    }

    /// This word in one language, whatever the process is painting.
    #[must_use]
    pub const fn in_lang(self, lang: Lang) -> &'static str {
        self.table()[lang.column()]
    }

    /// This word in the language the process is painting.
    #[must_use]
    pub fn text(self) -> &'static str {
        self.in_lang(lang())
    }
}

/// [`Word::text`], for call sites that read better as a function.
#[must_use]
pub fn word(word: Word) -> &'static str {
    word.text()
}

#[cfg(test)]
#[path = "tests.rs"]
mod text_tests;
