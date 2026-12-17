//! Labs › Voice isolation's strings in the languages whose tables live
//! beside the main one: dictation through Apple's voice processing.
//!
//! Not yet reviewed by native speakers, like their neighbouring tables.

pub(super) const FRENCH: &[(&str, &str)] = &[
    ("SOOR Voice Enhancement", "SOOR Voice Enhancement"),
    (
        "Reduce steady background noise for local Khmer and English dictation.",
        "Réduire le bruit de fond constant pendant la dictée locale en khmer et en anglais.",
    ),
    ("Voice isolation", "Isolement de la voix"),
    (
        "Record dictation through Apple's voice processing so Mic Mode can turn on Voice Isolation and cut background noise.",
        "Dictez via le traitement vocal d’Apple pour que le mode Micro puisse activer l’isolement de la voix et réduire le bruit de fond.",
    ),
];

pub(super) const PORTUGUESE: &[(&str, &str)] = &[
    ("SOOR Voice Enhancement", "SOOR Voice Enhancement"),
    (
        "Reduce steady background noise for local Khmer and English dictation.",
        "Reduza o ruído de fundo constante ao ditar localmente em khmer e inglês.",
    ),
    ("Voice isolation", "Isolamento de voz"),
    (
        "Record dictation through Apple's voice processing so Mic Mode can turn on Voice Isolation and cut background noise.",
        "Grave o ditado pelo processamento de voz da Apple para que o Modo Microfone possa ativar o Isolamento de Voz e reduzir o ruído de fundo.",
    ),
];

pub(super) const RUSSIAN: &[(&str, &str)] = &[
    ("SOOR Voice Enhancement", "SOOR Voice Enhancement"),
    (
        "Reduce steady background noise for local Khmer and English dictation.",
        "Уменьшать постоянный фоновый шум при локальной диктовке на кхмерском и английском.",
    ),
    ("Voice isolation", "Изоляция голоса"),
    (
        "Record dictation through Apple's voice processing so Mic Mode can turn on Voice Isolation and cut background noise.",
        "Записывайте диктовку через обработку голоса Apple, чтобы режим микрофона мог включить «Изоляцию голоса» и уменьшить фоновый шум.",
    ),
];

/// Hungarian, for the strings above.
pub(super) const HUNGARIAN: &[(&str, &str)] = &[
    ("SOOR Voice Enhancement", "SOOR Voice Enhancement"),
    (
        "Reduce steady background noise for local Khmer and English dictation.",
        "Az állandó háttérzaj csökkentése helyi khmer és angol diktáláskor.",
    ),
    ("Voice isolation", "Hangizoláció"),
    (
        "Record dictation through Apple's voice processing so Mic Mode can turn on Voice Isolation and cut background noise.",
        "Rögzítse a diktálást az Apple hangfeldolgozásán keresztül, hogy a Mikrofon mód bekapcsolhassa a hangizolációt és csökkenthesse a háttérzajt.",
    ),
];

pub(super) const TURKISH: &[(&str, &str)] = &[
    ("SOOR Voice Enhancement", "SOOR Voice Enhancement"),
    (
        "Reduce steady background noise for local Khmer and English dictation.",
        "Yerel Kmerce ve İngilizce diktede sürekli arka plan gürültüsünü azaltın.",
    ),
    ("Voice isolation", "Ses yalıtımı"),
    (
        "Record dictation through Apple's voice processing so Mic Mode can turn on Voice Isolation and cut background noise.",
        "Mikrofon Modu'nun Ses Yalıtımı'nı açıp arka plan gürültüsünü kesebilmesi için dikteyi Apple'ın ses işleme özelliğiyle kaydedin.",
    ),
];
